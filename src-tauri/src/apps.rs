//! A small, curated app catalog that installs software **inside** a machine
//! through its own package manager. Beginners get a category list instead of
//! a terminal command they found on the internet.

use crate::{settings, store, vm};
use serde::{Deserialize, Serialize};
use tauri::ipc::Channel;

#[derive(Serialize, Deserialize, Clone)]
pub struct AppEntry {
    pub id: String,
    pub name: String,
    pub category: String,
    pub description: String,
    pub packages: Vec<String>,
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

/// Debian-family machines have `apt`; the catalog names packages for it.
fn supports_apt(distro_id: &str, distro_name: &str) -> bool {
    let hay = format!("{distro_id} {distro_name}").to_lowercase();
    [
        "ubuntu", "debian", "mint", "kali", "pop", "elementary", "zorin", "devuan", "mx", "parrot",
        "raspbian", "deepin", "neon",
    ]
    .iter()
    .any(|family| hay.contains(family))
}

/// Install one catalog app into a running machine, streaming its output.
#[tauri::command]
pub fn install_app(
    id: String,
    app_id: String,
    on_event: Channel<AppEvent>,
) -> Result<(), String> {
    let rec = store::load(&id).map_err(|e| e.to_string())?;
    if !vm::record_alive(&rec) {
        return Err("Start the machine first — apps install inside it.".into());
    }
    if !supports_apt(&rec.distro_id, &rec.distro_name) {
        return Err(format!(
            "{} uses a different package manager. This catalog is for Debian and Ubuntu machines for now.",
            rec.distro_name
        ));
    }
    let entry = catalog()
        .into_iter()
        .find(|a| a.id == app_id)
        .ok_or("Unknown app")?;
    let user = settings::Settings::load().guest_user;
    let ssh_port = rec.ssh_port;

    std::thread::spawn(move || {
        let packages = entry.packages.join(" ");
        // -qq on update keeps the log readable; the install itself is the
        // part a beginner wants to watch.
        let script = format!(
            "set -e\n\
             export DEBIAN_FRONTEND=noninteractive\n\
             sudo -n apt-get update -qq >/dev/null 2>&1 || true\n\
             sudo -n apt-get install -y {packages} 2>&1\n\
             echo ANYOS_APP_DONE\n"
        );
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
