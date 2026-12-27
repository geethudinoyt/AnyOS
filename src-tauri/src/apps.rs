//! A small, curated app catalog that installs software **inside** a machine
//! through its own package manager. Beginners get a category list instead of
//! a terminal command they found on the internet.

use crate::{store, vm};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use tauri::ipc::Channel;

#[derive(Serialize, Deserialize, Clone)]
pub struct AppEntry {
    pub id: String,
    pub name: String,
    pub category: String,
    pub description: String,
    /// Debian/Ubuntu package names. The primary list for apt-family machines.
    pub packages: Vec<String>,
    /// Optional explicit package names for other package managers.
    #[serde(default)]
    pub managers: HashMap<String, Vec<String>>,
    #[serde(default)]
    pub website: String,
}

const APPS: &str = include_str!("../apps.json");

fn catalog() -> Vec<AppEntry> {
    serde_json::from_str(APPS).unwrap_or_default()
}

#[tauri::command]
pub fn list_apps() -> Vec<AppEntry> {
    catalog()
}

#[derive(Serialize, Clone)]
pub struct AppEvent {
    pub line: String,
    pub done: bool,
    pub ok: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Manager {
    Apt,
    Dnf,
    Pacman,
    Zypper,
    Apk,
    Xbps,
    Unsupported,
}

impl Manager {
    fn id(self) -> &'static str {
        match self {
            Manager::Apt => "apt",
            Manager::Dnf => "dnf",
            Manager::Pacman => "pacman",
            Manager::Zypper => "zypper",
            Manager::Apk => "apk",
            Manager::Xbps => "xbps",
            Manager::Unsupported => "unknown",
        }
    }
}

fn detect_manager(port: u16, user: &str) -> Manager {
    let mut found = Manager::Unsupported;
    let script = r#"for c in apt-get dnf pacman zypper apk xbps-install; do
  if command -v "$c" >/dev/null 2>&1; then echo "ANYOS_PM:$c"; fi
done
true
"#;
    vm::ssh_script(port, user, script, |line| {
        let line = line.trim();
        if let Some(pm) = line.strip_prefix("ANYOS_PM:") {
            found = match pm.trim() {
                "apt-get" => Manager::Apt,
                "dnf" => Manager::Dnf,
                "pacman" => Manager::Pacman,
                "zypper" => Manager::Zypper,
                "apk" => Manager::Apk,
                "xbps-install" => Manager::Xbps,
                _ => Manager::Unsupported,
            };
        }
    });
    found
}

/// Best-effort translation of Debian package names for other package
/// managers. Curated entries can override any package list with an explicit
/// `managers` object in apps.json; this fallback keeps the common tools usable
/// on Fedora, Arch, openSUSE, Alpine and Void without a second catalog.
fn packages_for(entry: &AppEntry, manager: Manager) -> Option<Vec<String>> {
    if let Some(explicit) = entry.managers.get(manager.id()) {
        return Some(explicit.clone());
    }
    match manager {
        Manager::Apt => Some(entry.packages.clone()),
        Manager::Unsupported => None,
        _ => {
            let mut out: Vec<String> = Vec::new();
            for pkg in &entry.packages {
                let mapped: Vec<&str> = match (manager, pkg.as_str()) {
                    (_, "chromium-browser") => vec!["chromium"],
                    (_, "epiphany-browser") => vec!["epiphany"],
                    (Manager::Pacman, "build-essential") => vec!["base-devel"],
                    (Manager::Apk, "build-essential") => vec!["build-base"],
                    (Manager::Pacman, "python3-pip") => vec!["python-pip"],
                    (Manager::Pacman, "python3-venv") => vec![],
                    (Manager::Pacman, "python3") => vec!["python"],
                    (Manager::Pacman, "nodejs") => vec!["nodejs", "npm"],
                    (Manager::Pacman, "npm") => vec![],
                    (Manager::Apk, "python3-pip") => vec!["py3-pip"],
                    (Manager::Apk, "python3-venv") => vec![],
                    (Manager::Pacman, "docker.io") => vec!["docker"],
                    (Manager::Pacman, "ufw") => vec!["ufw"],
                    (Manager::Pacman, "gufw") => vec![],
                    (Manager::Dnf, "docker.io") => vec!["docker"],
                    (Manager::Dnf, "gufw") => vec!["firewall-config"],
                    (Manager::Zypper, "docker.io") => vec!["docker"],
                    (Manager::Pacman, "libreoffice") => vec!["libreoffice-fresh"],
                    (Manager::Pacman, "obs-studio") => vec!["obs-studio"],
                    (Manager::Apk, "gufw") => vec![],
                    (_, other) => vec![other],
                };
                for item in mapped {
                    if !out.iter().any(|p| p == item) {
                        out.push(item.to_string());
                    }
                }
            }
            if out.is_empty() {
                None
            } else {
                // The catalog is embedded, but keep the generated shell command
                // limited to package-name characters as defence in depth.
                out.retain(|p| {
                    !p.is_empty()
                        && p.chars().all(|c| {
                            c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '+')
                        })
                });
                Some(out)
            }
        }
    }
}

fn install_script(manager: Manager, packages: &[String]) -> Option<String> {
    let pkgs = packages.join(" ");
    let body = match manager {
        Manager::Apt => format!(
            "set -e\nexport DEBIAN_FRONTEND=noninteractive\nsudo -n apt-get update -qq >/dev/null 2>&1 || true\nsudo -n apt-get install -y {pkgs} 2>&1\n"
        ),
        Manager::Dnf => format!("set -e\nsudo -n dnf install -y {pkgs} 2>&1\n"),
        Manager::Pacman => format!("set -e\nsudo -n pacman -Sy --noconfirm --needed {pkgs} 2>&1\n"),
        Manager::Zypper => format!("set -e\nsudo -n zypper --non-interactive install {pkgs} 2>&1\n"),
        Manager::Apk => format!("set -e\nsudo -n apk add {pkgs} 2>&1\n"),
        Manager::Xbps => format!("set -e\nsudo -n xbps-install -Sy {pkgs} 2>&1\n"),
        Manager::Unsupported => return None,
    };
    Some(format!("{body}echo ANYOS_APP_DONE\n"))
}

/// Install one catalog app into a running machine, streaming its output.
/// The caller has already confirmed the download with the person.
#[tauri::command]
pub fn install_app(id: String, app_id: String, on_event: Channel<AppEvent>) -> Result<(), String> {
    let rec = store::load(&id).map_err(|e| e.to_string())?;
    if !vm::record_alive(&rec) {
        return Err("Start the machine first — apps install inside it.".into());
    }
    let entry = catalog()
        .into_iter()
        .find(|a| a.id == app_id)
        .ok_or("Unknown app")?;
    let user = rec.user();
    let ssh_port = rec.ssh_port;
    let task_vm_id = rec.id.clone();
    let task_name = entry.name.clone();

    std::thread::spawn(move || {
        let _task =
            crate::storage::begin_task(&task_vm_id, format!("Installing {task_name}"), None);
        let manager = detect_manager(ssh_port, &user);
        let Some(packages) = packages_for(&entry, manager) else {
            let _ = on_event.send(AppEvent {
                line: if manager == Manager::Unsupported {
                    format!("{} does not have a supported package manager for one-click apps. Use its software centre or terminal inside Linux.", rec.distro_name)
                } else {
                    format!("{} is not packaged for {} ({}). You can still install it with the terminal or a Workbench Pack.", entry.name, rec.distro_name, manager.id())
                },
                done: true,
                ok: false,
            });
            return;
        };
        let Some(script) = install_script(manager, &packages) else {
            let _ = on_event.send(AppEvent {
                line: "Unsupported package manager".into(),
                done: true,
                ok: false,
            });
            return;
        };
        let _ = on_event.send(AppEvent {
            line: format!("Using {} to install {}…", manager.id(), packages.join(", ")),
            done: false,
            ok: false,
        });
        let mut ok = false;
        let finished = vm::ssh_script(ssh_port, &user, &script, |line| {
            let done = line.contains("ANYOS_APP_DONE");
            if done {
                ok = true;
            }
            let _ = on_event.send(AppEvent {
                line: line.to_string(),
                done,
                ok: done,
            });
        });
        if !finished && !ok {
            let _ = on_event.send(AppEvent {
                line: "The machine stopped answering before the install finished.".into(),
                done: true,
                ok: false,
            });
        }
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry() -> AppEntry {
        AppEntry {
            id: "example".into(),
            name: "Example".into(),
            category: "Test".into(),
            description: String::new(),
            packages: vec!["firefox".into(), "build-essential".into()],
            managers: HashMap::new(),
            website: String::new(),
        }
    }

    #[test]
    fn apt_keeps_the_curated_names() {
        assert_eq!(
            packages_for(&entry(), Manager::Apt).unwrap(),
            vec!["firefox", "build-essential"]
        );
    }

    #[test]
    fn pacman_maps_the_base_toolchain() {
        let pkgs = packages_for(&entry(), Manager::Pacman).unwrap();
        assert!(pkgs.contains(&"base-devel".to_string()));
        assert!(!pkgs.contains(&"build-essential".to_string()));
    }

    #[test]
    fn unsupported_manager_gets_no_command() {
        assert!(packages_for(&entry(), Manager::Unsupported).is_none());
        assert!(install_script(Manager::Unsupported, &["x".into()]).is_none());
    }
}
