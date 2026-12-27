//! Optional Workbench Packs.
//!
//! The default Workbench image stays under GitHub's 2 GiB asset limit, so
//! heavier specialist toolchains are offered as clearly-sized, opt-in packs.
//! Nothing here downloads until the person confirms a pack in the UI.

use crate::{store, vm};
use serde::Serialize;
use tauri::ipc::Channel;

#[derive(Serialize, Clone)]
pub struct Pack {
    pub id: String,
    pub name: String,
    pub blurb: String,
    pub category: String,
    pub packages: Vec<String>,
    pub approx_mb: u32,
}

struct PackDef {
    id: &'static str,
    name: &'static str,
    blurb: &'static str,
    category: &'static str,
    approx_mb: u32,
    packages: &'static [&'static str],
}

const PACKS: &[PackDef] = &[
    PackDef {
        id: "data-ai",
        name: "Data & AI",
        blurb: "Jupyter notebooks, pandas, scikit-learn and seaborn for data analysis and first machine-learning models.",
        category: "Data",
        approx_mb: 650,
        packages: &[
            "jupyter-notebook",
            "python3-pandas",
            "python3-sklearn",
            "python3-seaborn",
        ],
    },
    PackDef {
        id: "gamedev",
        name: "Game development",
        blurb: "Godot 3 plus SDL2, OpenAL, OpenGL and Vulkan development headers for making games with C/C++ or GDScript.",
        category: "Creation",
        approx_mb: 450,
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
        approx_mb: 1700,
        packages: &["blender", "freecad", "openscad", "kicad"],
    },
    PackDef {
        id: "electronics",
        name: "Arduino & electronics",
        blurb: "Arduino IDE, KiCad, AVR and ARM embedded toolchains, avrdude and serial tooling for microcontrollers and robots.",
        category: "Tinkering",
        approx_mb: 1100,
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
        approx_mb: 650,
        packages: &["obs-studio", "kdenlive", "handbrake"],
    },
    PackDef {
        id: "server",
        name: "Home server",
        blurb: "Podman containers, nginx, PostgreSQL and Redis for self-hosted services and backend projects.",
        category: "Servers",
        approx_mb: 500,
        packages: &["podman", "nginx", "postgresql", "redis-server"],
    },
    PackDef {
        id: "security",
        name: "Security lab",
        blurb: "Wireshark, Aircrack-ng, John the Ripper, Hydra and sqlmap for learning and practising security testing.",
        category: "Security",
        approx_mb: 500,
        packages: &["wireshark", "aircrack-ng", "john", "hydra", "sqlmap"],
    },
    PackDef {
        id: "study",
        name: "Study & notes",
        blurb: "Granule flashcards, the GoldenDict-ng dictionary, Zim notes and Xournal++ handwriting for vocabulary, revision and lecture notes.",
        category: "Learning",
        approx_mb: 200,
        packages: &["granule", "goldendict-ng", "zim", "xournalpp"],
    },
];

fn public_pack(def: &PackDef) -> Pack {
    Pack {
        id: def.id.to_string(),
        name: def.name.to_string(),
        blurb: def.blurb.to_string(),
        category: def.category.to_string(),
        packages: def.packages.iter().map(|p| p.to_string()).collect(),
        approx_mb: def.approx_mb,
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

pub fn install_script(packages: &[String]) -> Option<String> {
    if packages.is_empty() || !packages.iter().all(|p| valid_package(p)) {
        return None;
    }
    let list = packages.join(" ");
    Some(format!(
        r#"set -e
if ! command -v apt-get >/dev/null 2>&1; then
  echo "AnyOS Packs currently install on apt-based machines (AnyOS Workbench, Ubuntu, Debian, Mint)."
  echo "Use this machine's own software centre or terminal to install extra tools here."
  exit 1
fi
export DEBIAN_FRONTEND=noninteractive
echo "Refreshing package lists…"
sudo -n env DEBIAN_FRONTEND=noninteractive apt-get update -qq 2>&1 || true
echo "Installing {list}…"
sudo -n env DEBIAN_FRONTEND=noninteractive apt-get install -y {list} 2>&1
echo ANYOS_PACK_DONE
"#
    ))
}

/// Install an opt-in Workbench Pack inside a running machine. The UI has
/// already shown its size and asked for confirmation.
#[tauri::command]
pub fn install_pack(
    id: String,
    pack_id: String,
    on_event: Channel<PackEvent>,
) -> Result<(), String> {
    let rec = store::load(&id).map_err(|e| e.to_string())?;
    if !vm::record_alive(&rec) {
        return Err("Start the Linux machine first — packs install inside it.".into());
    }
    let pack = PACKS
        .iter()
        .find(|p| p.id == pack_id)
        .ok_or("Unknown Workbench Pack")?;
    let packages: Vec<String> = pack.packages.iter().map(|p| p.to_string()).collect();
    let Some(script) = install_script(&packages) else {
        return Err("That pack contains an invalid package name.".into());
    };
    let user = rec.user();
    let ssh_port = rec.ssh_port;
    let pack_name = pack.name.to_string();

    std::thread::spawn(move || {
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
            let _ = on_event.send(PackEvent {
                line: format!(
                    "The {pack_name} pack did not finish installing. Read the last messages above, then try again."
                ),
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

    #[test]
    fn packs_have_unique_ids_and_valid_package_names() {
        let mut ids = std::collections::HashSet::new();
        for p in PACKS {
            assert!(ids.insert(p.id), "duplicate pack id {}", p.id);
            assert!(p.approx_mb > 0);
            assert!(!p.packages.is_empty());
            for pkg in p.packages {
                assert!(valid_package(pkg), "invalid package name {pkg}");
            }
            assert!(install_script(&public_pack(p).packages).is_some());
        }
        assert!(PACKS.iter().any(|p| p.id == "data-ai"));
        assert!(!PACKS.iter().any(|p| p.id == "gaming"));
    }

    #[test]
    fn install_script_rejects_shell_metacharacters() {
        assert!(install_script(&["git; rm -rf /".into()]).is_none());
        let script = install_script(&["git".into(), "curl".into()]).unwrap();
        assert!(script.contains("apt-get install -y git curl"));
        assert!(script.contains("ANYOS_PACK_DONE"));
    }
}
