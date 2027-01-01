//! Optional Workbench Packs.
//!
//! The default Workbench image stays under GitHub's 2 GiB asset limit, so
//! heavier specialist toolchains are offered as clearly-sized, opt-in packs.
//! Nothing here downloads until the person confirms a pack in the UI.
//!
//! Packs write a small marker in the guest's home directory listing the
//! packages they actually installed. Uninstalling a pack removes only those
//! packages (never system packages that were already part of the Linux image)
//! and keeps anything another installed pack still needs.

use crate::{store, vm};
use serde::Serialize;
use std::collections::HashSet;
use tauri::ipc::Channel;

#[derive(Serialize, Clone)]
pub struct PackVariant {
    pub id: String,
    pub name: String,
    pub blurb: String,
    pub packages: Vec<String>,
    pub download_mb: u32,
    pub disk_mb: u32,
}

#[derive(Serialize, Clone)]
pub struct Pack {
    pub id: String,
    pub name: String,
    pub blurb: String,
    pub category: String,
    pub packages: Vec<String>,
    /// Approximate download size measured with apt on Debian 13 (Trixie).
    pub download_mb: u32,
    /// Approximate additional disk space used inside Linux.
    pub disk_mb: u32,
    /// Install choices. The first entry is always "full"; larger packs also
    /// offer a smaller "lite" variant so small disks can install core tools.
    pub variants: Vec<PackVariant>,
}

struct PackDef {
    id: &'static str,
    name: &'static str,
    blurb: &'static str,
    category: &'static str,
    download_mb: u32,
    disk_mb: u32,
    packages: &'static [&'static str],
}

static PACKS: &[PackDef] = &[
    PackDef {
        id: "starter",
        name: "Starter essentials",
        blurb: "One-click toolbox for a new machine: git, curl, wget, vim, nano, htop, tree, zip tools, jq and the Python build essentials. Recommended first install.",
        category: "Essential",
        download_mb: 45,
        disk_mb: 230,
        packages: &[
            "git",
            "curl",
            "wget",
            "vim",
            "nano",
            "htop",
            "tree",
            "unzip",
            "zip",
            "jq",
            "build-essential",
            "python3-pip",
            "python3-venv",
        ],
    },
    PackDef {
        id: "data-ai",
        name: "Data & AI",
        blurb: "Jupyter notebooks, pandas, scikit-learn and seaborn for data analysis and first machine-learning models.",
        category: "Data",
        download_mb: 155,
        disk_mb: 1020,
        packages: &[
            "jupyter-notebook",
            "python3-pandas",
            "python3-sklearn",
            "python3-seaborn",
        ],
    },
    PackDef {
        id: "containers",
        name: "Containers (Podman + Compose)",
        blurb: "Rootless Podman engine, Compose support, user namespace mapping and networking. Run OCI/Docker images and compose files with podman / podman-compose ? no daemon and no reboot. Newer Workbench images already include it.",
        category: "Servers",
        download_mb: 38,
        disk_mb: 164,
        packages: &[
            "podman",
            "podman-compose",
            "uidmap",
            "passt",
            "nftables",
            "aardvark-dns",
        ],
    },
    PackDef {
        id: "docker",
        name: "Docker Engine & Compose",
        blurb: "Full Docker daemon, docker CLI and Compose v2 plugin for tools that expect the Docker socket. Adds your account to the docker group. Conflicts with the Podman docker wrapper, so use one or the other.",
        category: "Servers",
        download_mb: 77,
        disk_mb: 290,
        packages: &["docker.io", "docker-cli", "docker-compose", "nftables"],
    },
    PackDef {
        id: "rust",
        name: "Rust & native builds",
        blurb: "Rust compiler, Cargo, pkg-config and the system libraries they need. GCC, make and CMake are already part of Workbench.",
        category: "Development",
        download_mb: 67,
        disk_mb: 299,
        packages: &["rustc", "cargo", "pkg-config"],
    },
    PackDef {
        id: "gamedev",
        name: "Game development",
        blurb: "Godot 3 plus SDL2, OpenAL, OpenGL and Vulkan development headers for making games with C/C++ or GDScript.",
        category: "Creation",
        download_mb: 50,
        disk_mb: 190,
        packages: &[
            "godot3",
            "libsdl2-dev",
            "libopenal-dev",
            "libgl1-mesa-dev",
            "libvulkan-dev",
        ],
    },
    PackDef {
        id: "design3d",
        name: "3D, CAD & PCB design",
        blurb: "Blender, FreeCAD, OpenSCAD and KiCad for 3D art, parametric CAD and circuit boards.",
        category: "Creation",
        download_mb: 480,
        disk_mb: 2290,
        packages: &["blender", "freecad", "openscad", "kicad"],
    },
    PackDef {
        id: "electronics",
        name: "Arduino & electronics",
        blurb: "Arduino IDE, KiCad, AVR and ARM embedded toolchains, avrdude and serial tooling for microcontrollers and robots.",
        category: "Tinkering",
        download_mb: 225,
        disk_mb: 1180,
        packages: &[
            "arduino",
            "kicad",
            "avrdude",
            "gcc-avr",
            "avr-libc",
            "gcc-arm-none-eabi",
            "python3-serial",
        ],
    },
    PackDef {
        id: "video",
        name: "Video & streaming",
        blurb: "OBS Studio, Kdenlive and HandBrake for screen recording, streaming and video editing.",
        category: "Creation",
        download_mb: 275,
        disk_mb: 880,
        packages: &["obs-studio", "kdenlive", "handbrake"],
    },
    PackDef {
        id: "server",
        name: "Home server",
        blurb: "Podman containers, nginx, PostgreSQL and Redis for self-hosted services and backend projects.",
        category: "Servers",
        download_mb: 105,
        disk_mb: 390,
        packages: &[
            "podman",
            "nginx",
            "postgresql",
            "redis-server",
            "uidmap",
            "passt",
            "nftables",
            "aardvark-dns",
        ],
    },
    PackDef {
        id: "security",
        name: "Security lab",
        blurb: "Wireshark, Aircrack-ng, John the Ripper, Hydra and sqlmap for learning and practising security testing.",
        category: "Security",
        download_mb: 35,
        disk_mb: 95,
        packages: &["wireshark", "aircrack-ng", "john", "hydra", "sqlmap"],
    },
    PackDef {
        id: "study",
        name: "Study & notes",
        blurb: "Granule flashcards, the GoldenDict-ng dictionary, Zim notes and Xournal++ handwriting for vocabulary, revision and lecture notes.",
        category: "Learning",
        download_mb: 190,
        disk_mb: 550,
        packages: &["granule", "goldendict-ng", "zim", "xournalpp"],
    },
];

struct LiteVariantDef {
    pack_id: &'static str,
    id: &'static str,
    name: &'static str,
    blurb: &'static str,
    download_mb: u32,
    disk_mb: u32,
    packages: &'static [&'static str],
}

static LITE_VARIANTS: &[LiteVariantDef] = &[
    LiteVariantDef {
        pack_id: "data-ai",
        id: "lite",
        name: "Lite",
        blurb: "Jupyter Notebook and pandas only - a lighter data toolkit.",
        download_mb: 105,
        disk_mb: 680,
        packages: &["jupyter-notebook", "python3-pandas"],
    },
    LiteVariantDef {
        pack_id: "gamedev",
        id: "lite",
        name: "Lite",
        blurb: "Godot 3 only - skip the C/C++ game development libraries.",
        download_mb: 30,
        disk_mb: 100,
        packages: &["godot3"],
    },
    LiteVariantDef {
        pack_id: "design3d",
        id: "lite",
        name: "Lite",
        blurb: "Blender and OpenSCAD only - 3D art and parametric models without FreeCAD or KiCad.",
        download_mb: 190,
        disk_mb: 900,
        packages: &["blender", "openscad"],
    },
    LiteVariantDef {
        pack_id: "electronics",
        id: "lite",
        name: "Lite",
        blurb: "AVR toolchain, avrdude and serial tools - no Arduino IDE or KiCad.",
        download_mb: 35,
        disk_mb: 105,
        packages: &["avrdude", "gcc-avr", "avr-libc", "python3-serial"],
    },
    LiteVariantDef {
        pack_id: "video",
        id: "lite",
        name: "Lite",
        blurb: "HandBrake only - video conversion without OBS Studio or Kdenlive.",
        download_mb: 25,
        disk_mb: 70,
        packages: &["handbrake"],
    },
    LiteVariantDef {
        pack_id: "server",
        id: "lite",
        name: "Lite",
        blurb: "Podman containers and nginx only - skip PostgreSQL and Redis.",
        download_mb: 55,
        disk_mb: 190,
        packages: &[
            "podman",
            "nginx",
            "uidmap",
            "passt",
            "nftables",
            "aardvark-dns",
        ],
    },
    LiteVariantDef {
        pack_id: "study",
        id: "lite",
        name: "Lite",
        blurb: "Zim notes and Xournal++ handwriting - no dictionary or flashcards.",
        download_mb: 70,
        disk_mb: 230,
        packages: &["zim", "xournalpp"],
    },
];

fn variants_for(def: &PackDef) -> Vec<PackVariant> {
    let mut variants = vec![PackVariant {
        id: "full".into(),
        name: "Full".into(),
        blurb: def.blurb.to_string(),
        packages: def.packages.iter().map(|p| p.to_string()).collect(),
        download_mb: def.download_mb,
        disk_mb: def.disk_mb,
    }];
    for lite in LITE_VARIANTS {
        if lite.pack_id == def.id {
            variants.push(PackVariant {
                id: lite.id.to_string(),
                name: lite.name.to_string(),
                blurb: lite.blurb.to_string(),
                packages: lite.packages.iter().map(|p| (*p).to_string()).collect(),
                download_mb: lite.download_mb,
                disk_mb: lite.disk_mb,
            });
        }
    }
    variants
}

fn public_pack(def: &PackDef) -> Pack {
    Pack {
        id: def.id.to_string(),
        name: def.name.to_string(),
        blurb: def.blurb.to_string(),
        category: def.category.to_string(),
        packages: def.packages.iter().map(|p| p.to_string()).collect(),
        download_mb: def.download_mb,
        disk_mb: def.disk_mb,
        variants: variants_for(def),
    }
}

pub fn list() -> Vec<Pack> {
    PACKS.iter().map(public_pack).collect()
}

#[derive(Serialize, Clone)]
pub struct PackEvent {
    pub line: String,
    pub done: bool,
    pub ok: bool,
}

#[tauri::command]
pub fn list_packs() -> Vec<Pack> {
    list()
}

fn valid_package(pkg: &str) -> bool {
    !pkg.is_empty()
        && pkg
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '+'))
}

fn marker_path_script(pack_id: &str) -> String {
    format!("$HOME/.local/share/anyos/packs/{pack_id}.list")
}

fn marker_dir_script() -> &'static str {
    "$HOME/.local/share/anyos/packs"
}

/// Lists which packs have an AnyOS install marker in this machine.
pub fn installed_packs_script() -> String {
    let ids = PACKS.iter().map(|p| p.id).collect::<Vec<_>>().join(" ");
    format!(
        r#"for id in {ids}; do
  if [ -f "$HOME/.local/share/anyos/packs/$id.list" ]; then
    echo "PACK_INSTALLED $id"
  fi
done
echo ANYOS_PACKS_STATUS
"#
    )
}

/// Reads back the packages a pack installed (its owned marker list).
pub fn read_marker_script(pack_id: &str) -> String {
    format!(
        "cat \"{}\" 2>/dev/null || true\necho ANYOS_MARKER_DONE\n",
        marker_path_script(pack_id)
    )
}

fn valid_user(user: &str) -> bool {
    !user.is_empty()
        && user.len() <= 32
        && user
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        && user
            .chars()
            .next()
            .map(|c| c.is_ascii_alphabetic() || c == '_')
            .unwrap_or(false)
}

/// Extra setup a pack needs after its apt packages are installed.
fn post_install_script(pack_id: &str, user: &str) -> String {
    if !valid_user(user) {
        return String::new();
    }
    match pack_id {
        "containers" | "server" => format!(
            r#"if command -v podman >/dev/null 2>&1; then
  sudo -n usermod --add-subuids 100000-165535 --add-subgids 100000-165535 "{user}" >/dev/null 2>&1 || true
fi
"#
        ),
        "docker" => format!(
            r#"if command -v docker >/dev/null 2>&1; then
  sudo -n usermod -aG docker "{user}" >/dev/null 2>&1 || true
  sudo -n systemctl enable --now docker >/dev/null 2>&1 || sudo -n service docker start >/dev/null 2>&1 || true
  echo "Docker Engine is ready. Open a new terminal to run docker commands as {user} (sign out and back in for desktop apps started earlier)."
fi
"#
        ),
        _ => String::new(),
    }
}

pub fn install_script(pack_id: &str, packages: &[String], user: &str) -> Option<String> {
    if !valid_package(pack_id) || packages.is_empty() || !packages.iter().all(|p| valid_package(p))
    {
        return None;
    }
    let list = packages.join(" ");
    let marker = marker_path_script(pack_id);
    let post = post_install_script(pack_id, user);
    Some(format!(
        r#"set -e
if ! command -v apt-get >/dev/null 2>&1; then
  echo "AnyOS Packs currently install on apt-based machines (AnyOS Workbench, Ubuntu, Debian, Mint)."
  echo "Use this machine's own software centre or terminal to install extra tools here."
  exit 1
fi
MARKER_DIR="{marker_dir}"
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
  echo "All packages for this pack are already installed."
fi
: > "{marker}"
for p in $MISSING; do
  echo "$p" >> "{marker}"
done
{post}
echo ANYOS_PACK_DONE
"#,
        marker_dir = marker_dir_script(),
        marker = marker,
        post = post,
    ))
}

/// Removes only the packages the pack itself installed. Empty `packages` is
/// valid: it means everything was shared or already part of the base image, so
/// only the pack marker is removed. `deep_clean` additionally runs
/// `apt-get autoremove`; the default keeps shared dependencies untouched.
pub fn uninstall_script(pack_id: &str, packages: &[String], deep_clean: bool) -> Option<String> {
    if !valid_package(pack_id) || !packages.iter().all(|p| valid_package(p)) {
        return None;
    }
    let marker = marker_path_script(pack_id);
    let remove = if packages.is_empty() {
        if deep_clean {
            "echo \"No packages were added by this pack; cleaning up unused dependencies...\"\nsudo -n env DEBIAN_FRONTEND=noninteractive apt-get autoremove -y 2>&1 || true"
                .to_string()
        } else {
            "echo \"No packages needed removing; shared or pre-existing packages were kept.\""
                .to_string()
        }
    } else {
        let list = packages.join(" ");
        let cleanup = if deep_clean {
            "\necho \"Deep clean: removing unused dependencies...\"\nsudo -n env DEBIAN_FRONTEND=noninteractive apt-get autoremove -y 2>&1 || true"
        } else {
            "\necho \"Shared dependencies were kept (choose Deep clean next time to remove unused ones).\""
        };
        format!(
            r#"echo "Removing {list}..."
sudo -n env DEBIAN_FRONTEND=noninteractive apt-get remove -y {list} 2>&1{cleanup}"#
        )
    };
    Some(format!(
        r#"set -e
if ! command -v apt-get >/dev/null 2>&1; then
  echo "AnyOS Packs currently uninstall on apt-based machines (AnyOS Workbench, Ubuntu, Debian, Mint)."
  exit 1
fi
{remove}
rm -f "{marker}"
echo ANYOS_PACK_DONE
"#,
        remove = remove,
        marker = marker,
    ))
}

/// Work out which of a pack's owned packages can safely be removed, keeping
/// anything another installed pack lists as one of its packages.
fn removal_plan(pack: &PackDef, installed: &HashSet<String>, owned: &[String]) -> Vec<String> {
    let allowed: Vec<String> = variants_for(pack)
        .into_iter()
        .flat_map(|v| v.packages)
        .collect();
    let mut keep: HashSet<&str> = HashSet::new();
    for other in PACKS {
        if other.id != pack.id && installed.contains(other.id) {
            for pkg in other.packages {
                keep.insert(*pkg);
            }
        }
    }
    let mut out: Vec<String> = Vec::new();
    for pkg in owned {
        if allowed.iter().any(|p| p == pkg)
            && valid_package(pkg)
            && !keep.contains(pkg.as_str())
            && !out.contains(pkg)
        {
            out.push(pkg.clone());
        }
    }
    out
}

fn installed_pack_ids(port: u16, user: &str) -> Option<HashSet<String>> {
    let mut found = HashSet::new();
    let mut complete = false;
    let finished = vm::ssh_script(port, user, &installed_packs_script(), |line| {
        if let Some(id) = line.trim().strip_prefix("PACK_INSTALLED ") {
            found.insert(id.trim().to_string());
        }
        if line.contains("ANYOS_PACKS_STATUS") {
            complete = true;
        }
    });
    (finished && complete).then_some(found)
}

fn marker_packages(port: u16, user: &str, pack_id: &str) -> Option<Vec<String>> {
    let mut owned = Vec::new();
    let mut complete = false;
    let finished = vm::ssh_script(port, user, &read_marker_script(pack_id), |line| {
        let line = line.trim();
        if line.is_empty() {
            return;
        }
        if line.contains("ANYOS_MARKER_DONE") {
            complete = true;
        } else if valid_package(line) {
            owned.push(line.to_string());
        }
    });
    (finished && complete).then_some(owned)
}

fn send_failure(on_event: &Channel<PackEvent>, message: String) {
    let _ = on_event.send(PackEvent {
        line: message,
        done: true,
        ok: false,
    });
}

/// Plan a pack install for recipes and automations: returns the display name,
/// the guest shell script and the estimated extra disk in MB.
pub(crate) fn recipe_install_plan(
    pack_id: &str,
    variant_id: Option<&str>,
    user: &str,
) -> Result<(String, String, u64), String> {
    let pack = PACKS
        .iter()
        .find(|p| p.id == pack_id)
        .ok_or_else(|| format!("Unknown pack id: {pack_id}"))?;
    let variants = variants_for(pack);
    let chosen = match variant_id {
        None | Some("") => variants.first(),
        Some(vid) => variants.iter().find(|v| v.id == vid),
    }
    .ok_or_else(|| format!("Unknown pack variant for {pack_id}"))?;
    let script = install_script(pack.id, &chosen.packages, user)
        .ok_or_else(|| format!("Pack {pack_id} contains an invalid package name"))?;
    let name = if chosen.id == "full" {
        pack.name.to_string()
    } else {
        format!("{} ({})", pack.name, chosen.name)
    };
    Ok((name, script, u64::from(chosen.disk_mb)))
}

/// Return the ids of packs installed through AnyOS in this machine.
#[tauri::command]
pub fn list_installed_packs(id: String) -> Result<Vec<String>, String> {
    let rec = store::load(&id).map_err(|e| e.to_string())?;
    if !vm::record_alive(&rec) || !vm::ssh_ready(rec.ssh_port) {
        return Ok(Vec::new());
    }
    let Some(found) = installed_pack_ids(rec.ssh_port, &rec.user()) else {
        return Ok(Vec::new());
    };
    let mut ids: Vec<String> = found.into_iter().collect();
    ids.sort();
    Ok(ids)
}

/// Install an opt-in Workbench Pack inside a running machine. The UI has
/// already shown the size and asked for confirmation.
#[tauri::command]
pub fn install_pack(
    id: String,
    pack_id: String,
    variant_id: Option<String>,
    on_event: Channel<PackEvent>,
) -> Result<(), String> {
    let rec = store::load(&id).map_err(|e| e.to_string())?;
    if !vm::record_alive(&rec) {
        return Err("Start the Linux machine first - packs install inside it.".into());
    }
    let pack = PACKS
        .iter()
        .find(|p| p.id == pack_id)
        .ok_or("Unknown Workbench Pack")?;
    let variants = variants_for(pack);
    let chosen = match variant_id.as_deref() {
        None => variants.first(),
        Some(vid) => variants.iter().find(|v| v.id == vid),
    }
    .ok_or("Unknown pack variant")?;
    let packages: Vec<String> = chosen.packages.clone();
    let user = rec.user();
    let Some(script) = install_script(pack.id, &packages, &user) else {
        return Err("That pack contains an invalid package name.".into());
    };
    let ssh_port = rec.ssh_port;
    let pack_name = if chosen.id == "full" {
        pack.name.to_string()
    } else {
        format!("{} ({})", pack.name, chosen.name)
    };
    let pack_disk_mb = u64::from(chosen.disk_mb);
    let task_vm_id = id.clone();

    std::thread::spawn(move || {
        let _task = crate::storage::begin_task(
            &task_vm_id,
            format!("Installing {pack_name}"),
            Some(pack_disk_mb),
        );
        let mut ok = false;
        let finished = vm::ssh_script(ssh_port, &user, &script, |line| {
            let done = line.contains("ANYOS_PACK_DONE");
            if done {
                ok = true;
            }
            let _ = on_event.send(PackEvent {
                line: line.to_string(),
                done,
                ok: done,
            });
        });
        if !finished && !ok {
            send_failure(
                &on_event,
                format!(
                    "The {pack_name} pack did not finish installing. Read the last messages above, then try again."
                ),
            );
        } else if ok {
            crate::audit::record("pack.install", &format!("Installed the {pack_name} pack"));
        }
    });
    Ok(())
}

/// Update the packages of an installed Workbench Pack (apt --only-upgrade).
#[tauri::command]
pub fn update_pack(
    id: String,
    pack_id: String,
    on_event: Channel<PackEvent>,
) -> Result<(), String> {
    let rec = store::load(&id).map_err(|e| e.to_string())?;
    if !vm::record_alive(&rec) {
        return Err("Start the Linux machine first - pack updates run inside it.".into());
    }
    let pack = PACKS
        .iter()
        .find(|p| p.id == pack_id)
        .ok_or("Unknown Workbench Pack")?;
    let packages: Vec<String> = pack.packages.iter().map(|p| (*p).to_string()).collect();
    let pack_name = pack.name.to_string();
    let user = rec.user();
    let ssh_port = rec.ssh_port;
    let task_vm_id = id.clone();
    std::thread::spawn(move || {
        let _task = crate::storage::begin_task(&task_vm_id, format!("Updating {pack_name}"), None);
        if let Some(script) = update_script(&packages) {
            let mut ok = false;
            let finished = vm::ssh_script(ssh_port, &user, &script, |line| {
                let done = line.contains("ANYOS_PACK_DONE");
                if done {
                    ok = true;
                }
                let _ = on_event.send(PackEvent {
                    line: line.to_string(),
                    done,
                    ok: done,
                });
            });
            if !finished && !ok {
                send_failure(
                    &on_event,
                    format!("The {pack_name} update did not finish. Read the last messages, then try again."),
                );
            } else if ok {
                crate::audit::record("pack.update", &format!("Updated the {pack_name} pack"));
            }
        } else {
            send_failure(
                &on_event,
                "That pack contains an invalid package name.".into(),
            );
        }
    });
    Ok(())
}

/// apt-only upgrade of the installed packages belonging to a pack.
pub fn update_script(packages: &[String]) -> Option<String> {
    if packages.is_empty() || !packages.iter().all(|p| valid_package(p)) {
        return None;
    }
    let list = packages.join(" ");
    Some(format!(
        r#"set -e
if ! command -v apt-get >/dev/null 2>&1; then
  echo "Pack updates in AnyOS are available on apt-based machines (Workbench, Ubuntu, Debian, Mint)."
  exit 1
fi
sudo -n env DEBIAN_FRONTEND=noninteractive apt-get update -qq 2>&1 || true
INSTALLED=""
for p in {list}; do
  if dpkg -s "$p" 2>/dev/null | grep -q '^Status: install ok installed'; then
    INSTALLED="$INSTALLED $p"
  fi
done
if [ -n "$INSTALLED" ]; then
  echo "Checking updates for$INSTALLED..."
  sudo -n env DEBIAN_FRONTEND=noninteractive apt-get install -y --only-upgrade $INSTALLED 2>&1
else
  echo "None of the packages for this pack are installed, so there is nothing to update."
fi
echo ANYOS_PACK_DONE
"#
    ))
}

/// Uninstall a Workbench Pack from a running machine. Only packages that the
/// pack installed itself are removed; shared packages and packages the base
/// image shipped with are kept unless `deep_clean` asks apt to also autoremove
/// unused dependencies.
#[tauri::command]
pub fn uninstall_pack(
    id: String,
    pack_id: String,
    deep_clean: Option<bool>,
    on_event: Channel<PackEvent>,
) -> Result<(), String> {
    let rec = store::load(&id).map_err(|e| e.to_string())?;
    if !vm::record_alive(&rec) {
        return Err("Start the Linux machine first — packs are removed inside it.".into());
    }
    let pack = PACKS
        .iter()
        .find(|p| p.id == pack_id)
        .ok_or("Unknown Workbench Pack")?;
    let user = rec.user();
    let ssh_port = rec.ssh_port;
    let pack_name = pack.name.to_string();
    let task_vm_id = id.clone();

    std::thread::spawn(move || {
        let _task = crate::storage::begin_task(&task_vm_id, format!("Removing {pack_name}"), None);
        let Some(installed) = installed_pack_ids(ssh_port, &user) else {
            send_failure(
                &on_event,
                format!(
                    "Could not check the packs installed in this machine to remove {pack_name}."
                ),
            );
            return;
        };
        if !installed.contains(pack.id) {
            send_failure(
                &on_event,
                format!("The {pack_name} pack is not marked as installed in this machine."),
            );
            return;
        }
        let Some(owned) = marker_packages(ssh_port, &user, pack.id) else {
            send_failure(
                &on_event,
                format!(
                    "Could not read the package record for {pack_name}, so nothing was removed."
                ),
            );
            return;
        };
        let remove = removal_plan(pack, &installed, &owned);
        let Some(script) = uninstall_script(pack.id, &remove, deep_clean.unwrap_or(false)) else {
            send_failure(
                &on_event,
                "That pack contains an invalid package name.".into(),
            );
            return;
        };
        let mode = if deep_clean.unwrap_or(false) {
            "deep clean"
        } else {
            "keeping shared dependencies"
        };
        let mut ok = false;
        let finished = vm::ssh_script(ssh_port, &user, &script, |line| {
            let done = line.contains("ANYOS_PACK_DONE");
            if done {
                ok = true;
            }
            let _ = on_event.send(PackEvent {
                line: line.to_string(),
                done,
                ok: done,
            });
        });
        if !finished && !ok {
            send_failure(
                &on_event,
                format!(
                    "The {pack_name} pack did not finish uninstalling. Read the last messages above, then try again."
                ),
            );
        } else if ok {
            crate::audit::record(
                "pack.uninstall",
                &format!("Removed the {pack_name} pack ({mode})"),
            );
        }
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn installed(ids: &[&str]) -> HashSet<String> {
        ids.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn packs_have_unique_ids_and_valid_package_names() {
        let mut ids = HashSet::new();
        for p in PACKS {
            assert!(ids.insert(p.id), "duplicate pack id {}", p.id);
            assert!(p.download_mb > 0);
            assert!(p.disk_mb >= p.download_mb);
            assert!(!p.packages.is_empty());
            for pkg in p.packages {
                assert!(valid_package(pkg), "invalid package name {pkg}");
            }
            assert!(install_script(p.id, &public_pack(p).packages, "anyos").is_some());
            assert!(uninstall_script(p.id, &public_pack(p).packages, false).is_some());
            assert!(uninstall_script(p.id, &public_pack(p).packages, true).is_some());
            assert!(update_script(&public_pack(p).packages).is_some());
        }
        assert!(PACKS.iter().any(|p| p.id == "data-ai"));
        assert!(!PACKS.iter().any(|p| p.id == "gaming"));
    }

    #[test]
    fn install_script_tracks_only_missing_packages_and_rejects_metacharacters() {
        assert!(install_script("data-ai", &["git; rm -rf /".into()], "anyos").is_none());
        assert!(install_script("bad id", &["git".into()], "anyos").is_none());
        let script = install_script("data-ai", &["git".into(), "curl".into()], "anyos").unwrap();
        assert!(script.contains("for p in git curl"));
        assert!(script.contains("apt-get install -y $MISSING"));
        assert!(script.contains("data-ai.list"));
        assert!(script.contains("ANYOS_PACK_DONE"));
    }

    #[test]
    fn uninstall_script_removes_and_clears_marker() {
        assert!(uninstall_script("data-ai", &["git; rm -rf /".into()], false).is_none());
        let keep = uninstall_script("data-ai", &["git".into(), "curl".into()], false).unwrap();
        assert!(keep.contains("apt-get remove -y git curl"));
        assert!(!keep.contains("apt-get autoremove -y"));
        assert!(keep.contains("Shared dependencies were kept"));
        assert!(keep.contains("rm -f \"$HOME/.local/share/anyos/packs/data-ai.list\""));
        assert!(keep.contains("ANYOS_PACK_DONE"));
        let deep = uninstall_script("data-ai", &["git".into(), "curl".into()], true).unwrap();
        assert!(deep.contains("apt-get remove -y git curl"));
        assert!(deep.contains("apt-get autoremove -y"));
        assert!(deep.contains("Deep clean"));
        let empty = uninstall_script("data-ai", &[], false).unwrap();
        assert!(empty.contains("No packages needed removing"));
        assert!(!empty.contains("autoremove"));
        assert!(empty.contains("ANYOS_PACK_DONE"));
        let empty_deep = uninstall_script("data-ai", &[], true).unwrap();
        assert!(empty_deep.contains("autoremove"));
    }

    #[test]
    fn update_script_only_upgrades_installed_pack_packages() {
        let script = update_script(&["git".into(), "curl".into()]).unwrap();
        assert!(script.contains("for p in git curl"));
        assert!(script.contains("apt-get install -y --only-upgrade $INSTALLED"));
        assert!(script.contains("ANYOS_PACK_DONE"));
        assert!(update_script(&["bad; rm -rf /".into()]).is_none());
        assert!(update_script(&[]).is_none());
    }

    #[test]
    fn uninstall_keeps_packages_another_pack_needs() {
        let design = PACKS.iter().find(|p| p.id == "design3d").unwrap();
        let owned: Vec<String> = ["blender", "freecad", "openscad", "kicad"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        // With only design3d installed, all four packages are removed.
        assert_eq!(
            removal_plan(design, &installed(&["design3d"]), &owned).len(),
            4
        );
        // With electronics also installed, kicad stays because that pack uses it.
        let plan = removal_plan(design, &installed(&["design3d", "electronics"]), &owned);
        assert_eq!(plan, vec!["blender", "freecad", "openscad"]);
        // Packages that were already in the base image are never in `owned`,
        // and marker entries outside the pack definition are ignored.
        let electronics = PACKS.iter().find(|p| p.id == "electronics").unwrap();
        let owned_el = vec!["arduino".to_string(), "kicad".to_string()];
        assert_eq!(
            removal_plan(electronics, &installed(&["electronics"]), &owned_el),
            vec!["arduino", "kicad"]
        );
    }

    #[test]
    fn container_and_rust_packs_exist_with_post_install_setup() {
        for id in ["containers", "docker", "rust"] {
            assert!(PACKS.iter().any(|p| p.id == id), "missing pack {id}");
        }
        let containers = PACKS.iter().find(|p| p.id == "containers").unwrap();
        let script =
            install_script(containers.id, &public_pack(containers).packages, "anyos").unwrap();
        assert!(script.contains("usermod --add-subuids"));
        let docker = PACKS.iter().find(|p| p.id == "docker").unwrap();
        let script = install_script(docker.id, &public_pack(docker).packages, "anyos").unwrap();
        assert!(script.contains("usermod -aG docker \"anyos\""));
        assert!(script.contains("systemctl enable --now docker"));
        // An invalid account name never reaches the shell.
        assert!(!post_install_script("docker", "anyos; rm -rf /").contains("rm -rf"));
        // The Docker pack must not collide with the preinstalled Podman base.
        assert!(!docker.packages.contains(&"podman-docker"));
    }

    #[test]
    fn packs_expose_full_and_lite_variants_with_valid_packages() {
        let mut lite_packs = 0;
        for p in PACKS {
            let variants = variants_for(p);
            let full = variants.first().unwrap();
            assert_eq!(full.id, "full");
            assert_eq!(full.packages, public_pack(p).packages);
            assert_eq!(full.download_mb, p.download_mb);
            assert_eq!(full.disk_mb, p.disk_mb);
            let mut ids = HashSet::new();
            for v in &variants {
                assert!(ids.insert(v.id.clone()), "duplicate variant in {}", p.id);
                assert!(v.download_mb > 0 && v.disk_mb >= v.download_mb);
                assert!(!v.packages.is_empty());
                for pkg in &v.packages {
                    assert!(valid_package(pkg), "invalid variant package {pkg}");
                }
            }
            if variants.len() > 1 {
                lite_packs += 1;
                assert!(variants.iter().any(|v| v.id == "lite"));
            }
        }
        assert!(lite_packs >= 4);
        let data = PACKS.iter().find(|p| p.id == "data-ai").unwrap();
        let lite = variants_for(data)
            .into_iter()
            .find(|v| v.id == "lite")
            .unwrap();
        assert!(lite.disk_mb < data.disk_mb);
        assert!(!lite.packages.iter().any(|p| p == "python3-sklearn"));
    }

    #[test]
    fn status_and_marker_scripts_name_every_pack() {
        let status = installed_packs_script();
        assert!(status.contains("ANYOS_PACKS_STATUS"));
        for p in PACKS {
            assert!(status.contains(p.id));
            assert!(read_marker_script(p.id).contains(&format!("{}.list", p.id)));
        }
    }
}
