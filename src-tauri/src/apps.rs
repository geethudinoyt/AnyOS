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
    /// GUI executable to offer "Open" after install, when the package has one.
    #[serde(default)]
    pub exec: String,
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

/// Catalog lookup for recipe validation and other backend helpers.
pub(crate) fn catalog_entry(app_id: &str) -> Option<AppEntry> {
    catalog().into_iter().find(|a| a.id == app_id)
}

/// Build the install script for one catalog app, choosing the package names
/// for this machine's package manager. Used by setup recipes.
pub(crate) fn recipe_install_script(
    ssh_port: u16,
    user: &str,
    app_id: &str,
) -> Result<(String, String), String> {
    let entry = catalog_entry(app_id).ok_or_else(|| format!("Unknown app id: {app_id}"))?;
    let manager = detect_manager(ssh_port, user);
    let Some(packages) = packages_for(&entry, manager) else {
        return Err(if manager == Manager::Unsupported {
            format!(
                "{} does not have a supported package manager for automatic app installs.",
                entry.name
            )
        } else {
            format!(
                "{} is not packaged for this machine's package manager ({}).",
                entry.name,
                manager.id()
            )
        });
    };
    let script = if manager == Manager::Apt {
        apt_install_script(&entry.id, &packages)
    } else {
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
    let script =
        script.ok_or_else(|| format!("Could not build an install script for {}.", entry.name))?;
    Ok((entry.name, script))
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

fn valid_exec(exec: &str) -> bool {
    !exec.is_empty()
        && exec.len() <= 64
        && exec
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '+'))
}

/// apt install of Flatpak plus the Flathub remote. Idempotent.
fn flatpak_install_script() -> &'static str {
    r#"set -e
if ! command -v apt-get >/dev/null 2>&1; then
  echo "Flatpak setup in AnyOS is available on apt-based machines (Workbench, Ubuntu, Debian, Mint)."
  exit 1
fi
echo "Refreshing package lists..."
sudo -n env DEBIAN_FRONTEND=noninteractive apt-get update -qq 2>&1 || true
if ! command -v flatpak >/dev/null 2>&1; then
  echo "Installing Flatpak..."
  sudo -n env DEBIAN_FRONTEND=noninteractive apt-get install -y flatpak 2>&1
else
  echo "Flatpak is already installed."
fi
echo "Adding the Flathub catalog..."
sudo -n flatpak remote-add --if-not-exists flathub https://flathub.org/repo/flathub.flatpakrepo 2>&1
flatpak --version 2>&1 || true
flatpak remotes --columns=name 2>&1 | sed 's/^/ANYOS_FLATPAK_REMOTE /' || true
echo ANYOS_APP_DONE
"#
}

fn flatpak_status_script() -> &'static str {
    r#"if command -v flatpak >/dev/null 2>&1 && flatpak remotes --columns=name 2>/dev/null | grep -qx flathub; then
  echo "ANYOS_FLATPAK_READY $(flatpak --version 2>/dev/null | head -n 1)"
else
  echo "ANYOS_FLATPAK_MISSING"
fi
"#
}

/// Whether Flatpak and the Flathub remote are ready inside this running machine.
#[tauri::command]
pub fn flatpak_status(id: String) -> Result<bool, String> {
    let rec = store::load(&id).map_err(|e| e.to_string())?;
    if !vm::record_alive(&rec) || !vm::ssh_ready(rec.ssh_port) {
        return Ok(false);
    }
    let mut ready = false;
    let finished = vm::ssh_script(rec.ssh_port, &rec.user(), flatpak_status_script(), |line| {
        if line.trim().starts_with("ANYOS_FLATPAK_READY") {
            ready = true;
        }
    });
    Ok(finished && ready)
}

/// One-click Flatpak + Flathub setup inside an apt-based machine.
#[tauri::command]
pub fn setup_flatpak(id: String, on_event: Channel<AppEvent>) -> Result<(), String> {
    let rec = store::load(&id).map_err(|e| e.to_string())?;
    if !vm::record_alive(&rec) {
        return Err("Start the machine first - Flatpak installs inside it.".into());
    }
    let user = rec.user();
    let ssh_port = rec.ssh_port;
    let task_vm_id = rec.id.clone();
    let task_name = rec.name.clone();
    std::thread::spawn(move || {
        let _task = crate::storage::begin_task(&task_vm_id, "Setting up Flatpak".to_string(), None);
        if detect_manager(ssh_port, &user) != Manager::Apt {
            send_app_failure(
                &on_event,
                "Flatpak setup in AnyOS is available on apt-based machines (Workbench, Ubuntu, Debian, Mint).".into(),
            );
            return;
        }
        if run_app_stream(
            ssh_port,
            &user,
            flatpak_install_script(),
            "Flatpak",
            &on_event,
        ) {
            crate::audit::record(
                "flatpak.setup",
                &format!("Set up Flatpak and Flathub in {task_name}"),
            );
        }
    });
    Ok(())
}

/// Best-effort desktop launch for an installed app. The display and D-Bus
/// environment are copied from the running desktop session because SSH
/// sessions do not inherit them.
fn launch_app_script(exec: &str) -> Option<String> {
    if !valid_exec(exec) {
        return None;
    }
    Some(format!(
        r#"set -u
if ! command -v {exec} >/dev/null 2>&1; then
  echo "ANYOS_LAUNCH_MISSING"
  exit 0
fi
if pgrep -u "$(id -un)" -x "{exec}" >/dev/null 2>&1; then
  echo "ANYOS_LAUNCH_RUNNING"
  exit 0
fi
FOUND_DISPLAY=""
FOUND_AUTH=""
FOUND_BUS=""
for pid in $(pgrep -u "$(id -un)" -f 'xfce4-session|xfwm4|gnome-shell|gnome-session|plasmashell|mate-panel|lxsession|openbox' 2>/dev/null || true); do
  [ -r "/proc/$pid/environ" ] || continue
  envs=$(tr '\0' '\n' < "/proc/$pid/environ" 2>/dev/null)
  d=$(printf '%s\n' "$envs" | sed -n 's/^DISPLAY=//p' | head -n 1)
  a=$(printf '%s\n' "$envs" | sed -n 's/^XAUTHORITY=//p' | head -n 1)
  b=$(printf '%s\n' "$envs" | sed -n 's/^DBUS_SESSION_BUS_ADDRESS=//p' | head -n 1)
  if [ -n "${{d:-}}" ] && [ -z "$FOUND_DISPLAY" ]; then FOUND_DISPLAY="$d"; fi
  if [ -n "${{a:-}}" ] && [ -z "$FOUND_AUTH" ]; then FOUND_AUTH="$a"; fi
  if [ -n "${{b:-}}" ] && [ -z "$FOUND_BUS" ]; then FOUND_BUS="$b"; fi
done
if [ -n "$FOUND_DISPLAY" ]; then export DISPLAY="$FOUND_DISPLAY"; else export DISPLAY="${{DISPLAY:-:0}}"; fi
if [ -n "$FOUND_AUTH" ]; then export XAUTHORITY="$FOUND_AUTH"; fi
if [ -n "$FOUND_BUS" ]; then export DBUS_SESSION_BUS_ADDRESS="$FOUND_BUS"; fi
cd "$HOME"
if command -v setsid >/dev/null 2>&1; then
  nohup setsid {exec} >/dev/null 2>&1 &
else
  nohup {exec} >/dev/null 2>&1 &
fi
sleep 0.7
if pgrep -u "$(id -un)" -x "{exec}" >/dev/null 2>&1; then
  echo "ANYOS_LAUNCHED"
else
  echo "ANYOS_LAUNCH_FAILED"
fi
"#,
        exec = exec
    ))
}

/// Open a just-installed GUI app on the machine's desktop, if one is running.
#[tauri::command]
pub fn launch_app(id: String, app_id: String) -> Result<String, String> {
    let rec = store::load(&id).map_err(|e| e.to_string())?;
    if !vm::record_alive(&rec) || !vm::ssh_ready(rec.ssh_port) {
        return Err("The machine is not running, so its desktop is not available.".into());
    }
    let entry = catalog()
        .into_iter()
        .find(|a| a.id == app_id)
        .ok_or("Unknown app")?;
    if entry.exec.is_empty() {
        return Err(format!(
            "{} is a command-line tool - open a terminal to use it.",
            entry.name
        ));
    }
    let script = launch_app_script(&entry.exec).ok_or("That app has an invalid launcher name.")?;
    let mut launched = false;
    let mut running = false;
    let mut missing = false;
    let mut failed = false;
    let finished = vm::ssh_script(rec.ssh_port, &rec.user(), &script, |line| {
        match line.trim() {
            "ANYOS_LAUNCHED" => launched = true,
            "ANYOS_LAUNCH_RUNNING" => running = true,
            "ANYOS_LAUNCH_MISSING" => missing = true,
            "ANYOS_LAUNCH_FAILED" => failed = true,
            _ => {}
        }
    });
    if launched {
        crate::audit::record(
            "app.launch",
            &format!("Opened {} in {}", entry.name, rec.name),
        );
        Ok(format!(
            "{} is opening on the {} desktop.",
            entry.name, rec.name
        ))
    } else if running {
        Ok(format!("{} is already open.", entry.name))
    } else if missing {
        Err(format!(
            "{} was installed, but its launcher '{}' was not found. Look for it in the desktop menu.",
            entry.name, entry.exec
        ))
    } else if failed || !finished {
        Err(format!(
            "{} could not open on the desktop. Check the display in the AnyOS window, or start it from the desktop menu.",
            entry.name
        ))
    } else {
        Err(format!(
            "{} did not report back. Look for it on the desktop.",
            entry.name
        ))
    }
}

/// Exact apt size estimate shown before installing an app.
#[derive(Serialize, Clone, Debug)]
pub struct AppInstallPreview {
    pub known: bool,
    pub download_mb: f64,
    pub disk_mb: f64,
    pub already_installed: bool,
    pub missing: Vec<String>,
    pub note: Option<String>,
}

/// Result of checking every catalog package name against the machine's
/// current package lists.
#[derive(Serialize, Clone, Debug)]
pub struct AppCatalogCheck {
    pub ok: bool,
    pub checked_apps: usize,
    pub checked_packages: usize,
    pub missing: Vec<String>,
    pub note: String,
}

fn parse_apt_size_mb(text: &str) -> Option<f64> {
    let mut parts = text.split_whitespace();
    let number: f64 = parts.next()?.parse().ok()?;
    let unit = parts.next()?.to_ascii_lowercase();
    let factor = match unit.as_str() {
        "b" => 1.0 / (1024.0 * 1024.0),
        "kb" | "kib" => 1.0 / 1024.0,
        "mb" | "mib" => 1.0,
        "gb" | "gib" => 1024.0,
        _ => return None,
    };
    Some(number * factor)
}

fn parse_preview_output(lines: &[String]) -> AppInstallPreview {
    let mut download_mb = 0.0f64;
    let mut disk_mb = 0.0f64;
    let mut saw_size = false;
    let mut already = false;
    let mut unsupported = false;
    let mut missing: Vec<String> = Vec::new();
    for raw in lines {
        let line = raw.trim();
        if line == "ANYOS_PREVIEW_ALREADY" {
            already = true;
        } else if line == "ANYOS_PREVIEW_UNSUPPORTED" {
            unsupported = true;
        } else if let Some(pkg) = line.strip_prefix("ANYOS_PREVIEW_MISSING ") {
            let pkg = pkg.trim();
            if !pkg.is_empty() {
                missing.push(pkg.to_string());
            }
        } else if let Some(rest) = line.strip_prefix("Need to get ") {
            if let Some(mb) = parse_apt_size_mb(rest.strip_suffix(" of archives.").unwrap_or(rest))
            {
                download_mb = mb;
                saw_size = true;
            }
        } else if let Some(rest) = line.strip_prefix("After this operation, ") {
            let amount = rest
                .split(" of additional disk space")
                .next()
                .unwrap_or(rest);
            if let Some(mb) = parse_apt_size_mb(amount) {
                disk_mb = mb;
                saw_size = true;
            }
        }
    }
    if already {
        return AppInstallPreview {
            known: true,
            download_mb: 0.0,
            disk_mb: 0.0,
            already_installed: true,
            missing: Vec::new(),
            note: None,
        };
    }
    if unsupported {
        return AppInstallPreview {
            known: false,
            download_mb: 0.0,
            disk_mb: 0.0,
            already_installed: false,
            missing: Vec::new(),
            note: Some("Exact size preview is available on apt-based machines.".into()),
        };
    }
    AppInstallPreview {
        known: saw_size,
        download_mb,
        disk_mb,
        already_installed: false,
        note: if saw_size {
            None
        } else if !missing.is_empty() {
            Some(format!(
                "{} was not found in this machine's repositories - it may need a different distro or the Flatpak apps panel.",
                missing.join(", ")
            ))
        } else {
            Some(
                "Could not estimate the download size (the package lists may need a refresh)."
                    .into(),
            )
        },
        missing,
    }
}

fn preview_script(packages: &[String]) -> Option<String> {
    if packages.is_empty() || !packages.iter().all(|p| valid_package(p)) {
        return None;
    }
    let list = packages.join(" ");
    Some(format!(
        r#"export LC_ALL=C
if ! command -v apt-get >/dev/null 2>&1 || ! command -v dpkg >/dev/null 2>&1; then
  echo "ANYOS_PREVIEW_UNSUPPORTED"
  echo "ANYOS_PREVIEW_DONE"
  exit 0
fi
NEED=""
for p in {list}; do
  if ! dpkg -s "$p" 2>/dev/null | grep -q '^Status: install ok installed'; then
    NEED="$NEED $p"
  fi
done
if [ -z "$NEED" ]; then
  echo "ANYOS_PREVIEW_ALREADY"
  echo "ANYOS_PREVIEW_DONE"
  exit 0
fi
# --simulate hides the download/disk summary on newer apt (3.x). A real
# resolve with --assume-no prints exact sizes and aborts at the prompt.
OUT=$(sudo -n env LC_ALL=C DEBIAN_FRONTEND=noninteractive apt-get install --assume-no $NEED 2>&1 || true)
printf '%s\n' "$OUT" | grep -E '^Need to get |^After this operation, ' || true
printf '%s\n' "$OUT" | grep -E '^E: Unable to locate package ' | while read -r line; do
  echo "ANYOS_PREVIEW_MISSING ${{line#E: Unable to locate package }}"
done
echo "ANYOS_PREVIEW_DONE"
"#
    ))
}

/// Estimate apt download/disk sizes for an app before asking to install it.
#[tauri::command]
pub fn preview_app_install(id: String, app_id: String) -> Result<AppInstallPreview, String> {
    let rec = store::load(&id).map_err(|e| e.to_string())?;
    if !vm::record_alive(&rec) || !vm::ssh_ready(rec.ssh_port) {
        return Err("Start the machine first - sizes are checked inside it.".into());
    }
    let entry = catalog()
        .into_iter()
        .find(|a| a.id == app_id)
        .ok_or("Unknown app")?;
    let script =
        preview_script(&entry.packages).ok_or("That app contains an invalid package name.")?;
    let mut lines: Vec<String> = Vec::new();
    let finished = vm::ssh_script(rec.ssh_port, &rec.user(), &script, |line| {
        lines.push(line.to_string());
    });
    if !finished {
        return Err("The machine did not answer while checking the download size.".into());
    }
    Ok(parse_preview_output(&lines))
}

fn catalog_check_script(packages: &[String]) -> Option<String> {
    if packages.is_empty() || !packages.iter().all(|p| valid_package(p)) {
        return None;
    }
    let list = packages.join(" ");
    Some(format!(
        r#"export LC_ALL=C
if ! command -v apt-cache >/dev/null 2>&1 || ! command -v apt-get >/dev/null 2>&1; then
  echo "ANYOS_CATALOG_UNSUPPORTED"
  echo "ANYOS_CATALOG_DONE"
  exit 0
fi
echo "ANYOS_CATALOG_REFRESHING"
sudo -n env DEBIAN_FRONTEND=noninteractive apt-get update -qq >/dev/null 2>&1 || true
for p in {list}; do
  if ! apt-cache show "$p" >/dev/null 2>&1; then
    echo "ANYOS_MISSING $p"
  fi
done
echo "ANYOS_CATALOG_DONE"
"#
    ))
}

/// Refresh the machine's package lists and check whether every catalog
/// package name is still available from its repositories.
#[tauri::command]
pub fn check_app_catalog(id: String) -> Result<AppCatalogCheck, String> {
    let rec = store::load(&id).map_err(|e| e.to_string())?;
    if !vm::record_alive(&rec) || !vm::ssh_ready(rec.ssh_port) {
        return Err("Start the machine first - package lists are checked inside it.".into());
    }
    let apps = catalog();
    let mut packages: Vec<String> = Vec::new();
    for app in &apps {
        for pkg in &app.packages {
            if !packages.iter().any(|p| p == pkg) {
                packages.push(pkg.clone());
            }
        }
    }
    let checked_apps = apps.len();
    let checked_packages = packages.len();
    let script =
        catalog_check_script(&packages).ok_or("The catalog contains an invalid package name.")?;
    let mut missing: Vec<String> = Vec::new();
    let mut unsupported = false;
    let mut done = false;
    let finished = vm::ssh_script(rec.ssh_port, &rec.user(), &script, |line| {
        let line = line.trim();
        if line == "ANYOS_CATALOG_UNSUPPORTED" {
            unsupported = true;
        } else if line == "ANYOS_CATALOG_DONE" {
            done = true;
        } else if let Some(pkg) = line.strip_prefix("ANYOS_MISSING ") {
            let pkg = pkg.trim();
            if !pkg.is_empty() && !missing.iter().any(|p| p == pkg) {
                missing.push(pkg.to_string());
            }
        }
    });
    if !finished || !done {
        return Err("The machine stopped answering while checking the app catalog.".into());
    }
    if unsupported {
        return Ok(AppCatalogCheck {
            ok: true,
            checked_apps,
            checked_packages,
            missing: Vec::new(),
            note: "Catalog checks are available on apt-based machines (Workbench, Ubuntu, Debian, Mint).".into(),
        });
    }
    missing.sort();
    let note = if missing.is_empty() {
        format!(
            "All {checked_apps} apps ({checked_packages} packages) were found in this machine's repositories after refreshing the package lists."
        )
    } else {
        format!(
            "{} package name{} not found in this machine's repositories: {}. Those apps may need a different distro or a manual install; everything else is available.",
            missing.len(),
            if missing.len() == 1 { " was" } else { "s were" },
            missing.join(", ")
        )
    };
    Ok(AppCatalogCheck {
        ok: missing.is_empty(),
        checked_apps,
        checked_packages,
        missing,
        note,
    })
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
            exec: String::new(),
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

    #[test]
    fn flatpak_scripts_are_apt_only_and_add_flathub() {
        let script = flatpak_install_script();
        assert!(script.contains("apt-get install -y flatpak"));
        assert!(script.contains("remote-add --if-not-exists flathub"));
        assert!(script.contains("ANYOS_APP_DONE"));
        assert!(flatpak_status_script().contains("ANYOS_FLATPAK_READY"));
    }

    #[test]
    fn launch_app_script_validates_names_and_captures_desktop_environment() {
        let script = launch_app_script("libreoffice").expect("valid exec");
        assert!(script.contains("command -v libreoffice"));
        assert!(script.contains("DISPLAY="));
        assert!(script.contains("DBUS_SESSION_BUS_ADDRESS"));
        assert!(script.contains("ANYOS_LAUNCHED"));
        assert!(launch_app_script("firefox; rm -rf /").is_none());
        assert!(launch_app_script("").is_none());
    }

    #[test]
    fn apt_size_parser_handles_units_and_preview_output() {
        assert!((parse_apt_size_mb("15.2 MB").unwrap() - 15.2).abs() < 0.001);
        assert!((parse_apt_size_mb("512 kB").unwrap() - 0.5).abs() < 0.001);
        assert!((parse_apt_size_mb("1.5 GB").unwrap() - 1536.0).abs() < 0.001);
        assert!(parse_apt_size_mb("nonsense").is_none());
        let preview = parse_preview_output(&[
            "Need to get 12.5 MB of archives.".into(),
            "After this operation, 48 kB of additional disk space will be used.".into(),
            "ANYOS_PREVIEW_DONE".into(),
        ]);
        assert!(preview.known);
        assert!(!preview.already_installed);
        assert!((preview.download_mb - 12.5).abs() < 0.001);
        assert!((preview.disk_mb - 48.0 / 1024.0).abs() < 0.001);
        let already =
            parse_preview_output(&["ANYOS_PREVIEW_ALREADY".into(), "ANYOS_PREVIEW_DONE".into()]);
        assert!(already.known && already.already_installed && already.disk_mb == 0.0);
        let unsupported = parse_preview_output(&["ANYOS_PREVIEW_UNSUPPORTED".into()]);
        assert!(!unsupported.known);
        let missing = parse_preview_output(&[
            "ANYOS_PREVIEW_MISSING anki".into(),
            "ANYOS_PREVIEW_DONE".into(),
        ]);
        assert!(!missing.known);
        assert_eq!(missing.missing, vec!["anki".to_string()]);
        assert!(missing.note.as_deref().unwrap_or("").contains("anki"));
    }

    #[test]
    fn preview_and_catalog_scripts_validate_packages() {
        let script = preview_script(&["meld".into(), "firefox".into()]).unwrap();
        assert!(script.contains("for p in meld firefox"));
        assert!(script.contains(
            "sudo -n env LC_ALL=C DEBIAN_FRONTEND=noninteractive apt-get install --assume-no $NEED"
        ));
        assert!(script.contains("ANYOS_PREVIEW_DONE"));
        assert!(preview_script(&["bad; rm -rf /".into()]).is_none());
        let check = catalog_check_script(&["meld".into()]).unwrap();
        assert!(check.contains("apt-get update -qq"));
        assert!(check.contains("apt-cache show \"$p\""));
        assert!(check.contains("ANYOS_CATALOG_DONE"));
        assert!(catalog_check_script(&["bad; rm -rf /".into()]).is_none());
    }
}
