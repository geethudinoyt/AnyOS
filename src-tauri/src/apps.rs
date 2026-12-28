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

fn valid_package(pkg: &str) -> bool {
    !pkg.is_empty()
        && pkg
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '+'))
}

fn valid_app_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn marker_path_script(app_id: &str) -> String {
    format!("$HOME/.local/share/anyos/apps/{app_id}.list")
}

/// apt install script that records only the packages this machine did not
/// already have, so uninstall never removes base-image software.
fn apt_install_script(app_id: &str, packages: &[String]) -> Option<String> {
    if !valid_app_id(app_id) || packages.is_empty() || !packages.iter().all(|p| valid_package(p)) {
        return None;
    }
    let list = packages.join(" ");
    Some(format!(
        r#"set -e
if ! command -v apt-get >/dev/null 2>&1; then
  echo "This app installs with apt, which this machine does not use."
  exit 1
fi
MARKER_DIR="$HOME/.local/share/anyos/apps"
mkdir -p "$MARKER_DIR"
MISSING=""
for p in {list}; do
  if ! dpkg -s "$p" 2>/dev/null | grep -q '^Status: install ok installed'; then
    MISSING="$MISSING $p"
  fi
done
if [ -n "$MISSING" ]; then
  echo "Refreshing package lists..."
  sudo -n env DEBIAN_FRONTEND=noninteractive apt-get update -qq 2>&1 || true
  echo "Installing$MISSING..."
  sudo -n env DEBIAN_FRONTEND=noninteractive apt-get install -y $MISSING 2>&1
else
  echo "All packages for this app are already installed."
fi
: > "{marker}"
for p in $MISSING; do
  echo "$p" >> "{marker}"
done
echo ANYOS_APP_DONE
"#,
        list = list,
        marker = marker_path_script(app_id),
    ))
}

fn apt_update_script(app_id: &str, packages: &[String]) -> Option<String> {
    if !valid_app_id(app_id) || packages.is_empty() || !packages.iter().all(|p| valid_package(p)) {
        return None;
    }
    let list = packages.join(" ");
    Some(format!(
        r#"set -e
if ! command -v apt-get >/dev/null 2>&1; then
  echo "App updates in AnyOS are available on apt-based machines."
  exit 1
fi
sudo -n env DEBIAN_FRONTEND=noninteractive apt-get update -qq 2>&1 || true
echo "Updating {list}..."
sudo -n env DEBIAN_FRONTEND=noninteractive apt-get install -y --only-upgrade {list} 2>&1
echo ANYOS_APP_DONE
"#,
        list = list
    ))
}

fn apt_remove_script(app_id: &str, packages: &[String]) -> Option<String> {
    if !valid_app_id(app_id) || !packages.iter().all(|p| valid_package(p)) {
        return None;
    }
    let remove = if packages.is_empty() {
        "echo \"No extra packages were added by this app; the base system was kept.\"".to_string()
    } else {
        let list = packages.join(" ");
        format!(
            r#"echo "Removing {list}..."
sudo -n env DEBIAN_FRONTEND=noninteractive apt-get remove -y {list} 2>&1
echo "Cleaning up unused dependencies..."
sudo -n env DEBIAN_FRONTEND=noninteractive apt-get autoremove -y 2>&1 || true"#
        )
    };
    Some(format!(
        r#"set -e
if ! command -v apt-get >/dev/null 2>&1; then
  echo "App removal in AnyOS is available on apt-based machines."
  exit 1
fi
{remove}
rm -f "{marker}"
echo ANYOS_APP_DONE
"#,
        remove = remove,
        marker = marker_path_script(app_id)
    ))
}

fn marker_packages(ssh_port: u16, user: &str, app_id: &str) -> Option<Vec<String>> {
    if !valid_app_id(app_id) {
        return None;
    }
    let script = format!(
        "cat \"{}\" 2>/dev/null || true\necho ANYOS_APP_MARKER_DONE\n",
        marker_path_script(app_id)
    );
    let mut owned = Vec::new();
    let mut complete = false;
    let finished = vm::ssh_script(ssh_port, user, &script, |line| {
        let line = line.trim();
        if line.is_empty() {
            return;
        }
        if line.contains("ANYOS_APP_MARKER_DONE") {
            complete = true;
        } else if valid_package(line) {
            owned.push(line.to_string());
        }
    });
    (finished && complete).then_some(owned)
}

fn installed_app_ids(ssh_port: u16, user: &str) -> Option<Vec<String>> {
    let script = r#"for f in "$HOME/.local/share/anyos/apps"/*.list; do
  [ -f "$f" ] || continue
  b=$(basename "$f" .list)
  echo "APP_INSTALLED $b"
done
echo ANYOS_APPS_STATUS
"#;
    let mut found = Vec::new();
    let mut complete = false;
    let finished = vm::ssh_script(ssh_port, user, script, |line| {
        if let Some(id) = line.trim().strip_prefix("APP_INSTALLED ") {
            let id = id.trim();
            if valid_app_id(id) && !found.iter().any(|x| x == id) {
                found.push(id.to_string());
            }
        }
        if line.contains("ANYOS_APPS_STATUS") {
            complete = true;
        }
    });
    if !finished || !complete {
        return None;
    }
    found.sort();
    Some(found)
}

/// Return the ids of catalog apps installed through AnyOS in this machine.
#[tauri::command]
pub fn list_installed_apps(id: String) -> Result<Vec<String>, String> {
    let rec = store::load(&id).map_err(|e| e.to_string())?;
    if !vm::record_alive(&rec) || !vm::ssh_ready(rec.ssh_port) {
        return Ok(Vec::new());
    }
    Ok(installed_app_ids(rec.ssh_port, &rec.user()).unwrap_or_default())
}

fn run_app_stream(
    ssh_port: u16,
    user: &str,
    script: &str,
    app_name: &str,
    on_event: &Channel<AppEvent>,
) -> bool {
    let mut ok = false;
    let finished = vm::ssh_script(ssh_port, user, script, |line| {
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
            line: format!("The machine stopped answering before {app_name} finished."),
            done: true,
            ok: false,
        });
    }
    ok
}

fn send_app_failure(on_event: &Channel<AppEvent>, message: String) {
    let _ = on_event.send(AppEvent {
        line: message,
        done: true,
        ok: false,
    });
}

/// Install one catalog app into a running machine, streaming its output.
/// The caller has already confirmed the download with the person.
#[tauri::command]
pub fn install_app(id: String, app_id: String, on_event: Channel<AppEvent>) -> Result<(), String> {
    let rec = store::load(&id).map_err(|e| e.to_string())?;
    if !vm::record_alive(&rec) {
        return Err("Start the machine first ? apps install inside it.".into());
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
            send_app_failure(
                &on_event,
                if manager == Manager::Unsupported {
                    format!("{} does not have a supported package manager for one-click apps. Use its software centre or terminal inside Linux.", rec.distro_name)
                } else {
                    format!("{} is not packaged for {} ({}). You can still install it with the terminal or a Workbench Pack.", entry.name, rec.distro_name, manager.id())
                },
            );
            return;
        };
        let script = if manager == Manager::Apt {
            apt_install_script(&entry.id, &packages)
        } else {
            let _ = on_event.send(AppEvent {
                line: format!(
                    "Using {} to install {}...",
                    manager.id(),
                    packages.join(", ")
                ),
                done: false,
                ok: false,
            });
            install_script(manager, &packages).map(|base| {
                let marker = format!(
                    "mkdir -p \"$HOME/.local/share/anyos/apps\"\nprintf '%s\\n' {list} > \"{marker}\"\n",
                    list = packages.join(" "),
                    marker = marker_path_script(&entry.id),
                );
                if let Some(pos) = base.rfind("echo ANYOS_APP_DONE") {
                    format!("{}{}{}", &base[..pos], marker, &base[pos..])
                } else {
                    format!("{base}{marker}")
                }
            })
        };
        let Some(script) = script else {
            send_app_failure(&on_event, "Unsupported package manager".into());
            return;
        };
        if run_app_stream(ssh_port, &user, &script, &entry.name, &on_event) {
            crate::audit::record(
                "app.install",
                &format!("Installed {} in {}", entry.name, rec.name),
            );
        }
    });
    Ok(())
}

/// Check for and install available updates for an app installed through AnyOS.
#[tauri::command]
pub fn update_app(id: String, app_id: String, on_event: Channel<AppEvent>) -> Result<(), String> {
    let rec = store::load(&id).map_err(|e| e.to_string())?;
    if !vm::record_alive(&rec) {
        return Err("Start the machine first ? app updates run inside it.".into());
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
        let _task = crate::storage::begin_task(&task_vm_id, format!("Updating {task_name}"), None);
        if detect_manager(ssh_port, &user) != Manager::Apt {
            send_app_failure(
                &on_event,
                "App updates in AnyOS are available on apt-based machines (Workbench, Ubuntu, Debian, Mint)."
                    .into(),
            );
            return;
        }
        let Some(script) = apt_update_script(&entry.id, &entry.packages) else {
            send_app_failure(
                &on_event,
                "That app contains an invalid package name.".into(),
            );
            return;
        };
        if run_app_stream(ssh_port, &user, &script, &entry.name, &on_event) {
            crate::audit::record(
                "app.update",
                &format!("Updated {} in {}", entry.name, rec.name),
            );
        }
    });
    Ok(())
}

/// Uninstall an app installed through AnyOS. Only packages recorded in its
/// marker are removed; tools that came with the base image are kept.
#[tauri::command]
pub fn uninstall_app(
    id: String,
    app_id: String,
    on_event: Channel<AppEvent>,
) -> Result<(), String> {
    let rec = store::load(&id).map_err(|e| e.to_string())?;
    if !vm::record_alive(&rec) {
        return Err("Start the machine first ? apps are removed inside it.".into());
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
        let _task = crate::storage::begin_task(&task_vm_id, format!("Removing {task_name}"), None);
        if detect_manager(ssh_port, &user) != Manager::Apt {
            send_app_failure(
                &on_event,
                "App removal in AnyOS is available on apt-based machines (Workbench, Ubuntu, Debian, Mint)."
                    .into(),
            );
            return;
        }
        let Some(owned) = marker_packages(ssh_port, &user, &entry.id) else {
            send_app_failure(
                &on_event,
                format!(
                    "Could not read the install record for {}, so nothing was removed.",
                    entry.name
                ),
            );
            return;
        };
        let Some(script) = apt_remove_script(&entry.id, &owned) else {
            send_app_failure(
                &on_event,
                "That app contains an invalid package name.".into(),
            );
            return;
        };
        if run_app_stream(ssh_port, &user, &script, &entry.name, &on_event) {
            crate::audit::record(
                "app.uninstall",
                &format!("Removed {} from {}", entry.name, rec.name),
            );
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

    #[test]
    fn apt_lifecycle_scripts_track_owned_packages_and_reject_bad_names() {
        let pkgs = vec!["python3-pandas".to_string(), "jupyter-notebook".to_string()];
        let install = apt_install_script("jupyter", &pkgs).unwrap();
        assert!(install.contains("MISSING=\"\""));
        assert!(install.contains("dpkg -s \"$p\""));
        assert!(install.contains("jupyter.list"));
        assert!(install.contains("echo ANYOS_APP_DONE"));
        assert!(apt_install_script("bad id", &pkgs).is_none());
        assert!(apt_install_script("jupyter", &["bad; rm -rf /".into()]).is_none());
        let update = apt_update_script("jupyter", &pkgs).unwrap();
        assert!(update.contains("--only-upgrade"));
        assert!(update.contains("python3-pandas jupyter-notebook"));
        assert!(apt_update_script("bad id", &pkgs).is_none());
        let remove = apt_remove_script("jupyter", &pkgs).unwrap();
        assert!(remove.contains("apt-get remove -y python3-pandas jupyter-notebook"));
        assert!(remove.contains("autoremove"));
        assert!(remove.contains("rm -f \"$HOME/.local/share/anyos/apps/jupyter.list\""));
        assert!(apt_remove_script("bad id", &pkgs).is_none());
        let empty = apt_remove_script("jupyter", &[]).unwrap();
        assert!(empty.contains("No extra packages were added"));
        assert!(!install_script(Manager::Unsupported, &["x".into()]).is_some());
    }
}
