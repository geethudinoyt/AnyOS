//! Beginner onboarding helpers.
//!
//! * Role presets create starter files in a machine's shared folder (which
//!   syncs to `~/AnyOS/Starter` in Linux) and remember the choice on the VM.
//! * `install_guest_checklist` installs the small Tkinter first-steps checklist
//!   into any apt/desktop guest (including existing Workbench images) without
//!   changing the base image.

use crate::{store, vm};
use serde::Serialize;
use std::path::Path;

const WELCOME_PY: &str = include_str!("../../image/anyos-welcome.py");
const CHECKLIST_LAUNCHER: &str = include_str!("../../image/anyos-checklist-launcher.desktop");
const CHECKLIST_AUTOSTART: &str = include_str!("../../image/anyos-checklist.desktop");
const TOUR_PY: &str = include_str!("../../image/anyos-tour.py");
const TOUR_LAUNCHER: &str = include_str!("../../image/anyos-tour-launcher.desktop");

#[derive(Serialize, Clone, Debug)]
pub struct RoleResult {
    pub role: String,
    pub name: String,
    pub share_dir: String,
    pub created: Vec<String>,
    /// Recommended Workbench pack ids for this role.
    pub packs: Vec<String>,
    pub wallpaper_applied: bool,
    pub message: String,
}

struct RoleFile {
    path: &'static str,
    content: &'static str,
}

struct RoleDef {
    id: &'static str,
    name: &'static str,
    tagline: &'static str,
    /// Recommended Workbench packs for this role (ids from packs.rs).
    packs: &'static [&'static str],
    files: &'static [RoleFile],
}

const WRITE_WELCOME: &str = r#"# A blank page

Use this file as a place to start writing. You can replace every word here.

## Today I want to write...

- Something about today
- A message to someone
- Notes from something I learned

When you are finished, save this file. It lives in Linux at
`~/AnyOS/Starter/welcome.md` and on Windows in your AnyOS folder.
"#;

const WRITE_LETTER: &str = r#"Dear [Name],

Thank you for [reason]. I wanted to take a moment to tell you [what you
appreciate or remember].

[Add a paragraph with the main news or story.]

With warm wishes,
[Your name]
"#;

const STUDY_PLAN: &str = r#"# Study plan

Use this simple cycle for each topic:

1. **Preview** (5 minutes): skim the material and write two questions.
2. **Focus** (25 minutes): read or watch, taking short notes.
3. **Recall** (10 minutes): close the book and write what you remember.
4. **Check** (5 minutes): look back and fix anything you missed.

## My study plan

| Day | Topic | Recall score (1-5) | What to revisit |
| --- | ----- | ------------------ | --------------- |
| Mon |       |                    |                 |
| Tue |       |                    |                 |
| Wed |       |                    |                 |
"#;

const STUDY_FLASHCARDS: &str = r#"# Flashcard notes

Keep each card short: one idea per card.

Card 1
  Front (question):
  Back (answer):

Card 2
  Front (question):
  Back (answer):

Card 3
  Front (question):
  Back (answer):

Tip: install the **Study & notes** Pack in AnyOS for flashcards, dictionaries
and handwriting notes.
"#;

const TINKER_PY: &str = r#"name = input("What is your name? ") or "friend"
print(f"Hello, {name}! You are running Python inside Linux.")
for step in range(1, 4):
    print(f"Tinkering step {step}")
"#;

const TINKER_WEB: &str = r#"<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>Hello from AnyOS</title>
  <style>
    body { font-family: system-ui, sans-serif; margin: 3rem auto; max-width: 36rem; line-height: 1.6; padding: 0 1rem; }
    button { font-size: 1rem; padding: .5rem 1rem; border-radius: .5rem; cursor: pointer; }
  </style>
</head>
<body>
  <h1>Hello from Linux!</h1>
  <p>This page lives in <code>~/AnyOS/Starter/web/index.html</code>.</p>
  <button onclick="document.querySelector('h1').textContent = 'You edited a web page!'">
    Click me
  </button>
</body>
</html>
"#;

const TINKER_IDEAS: &str = r#"# Things to try next

- [ ] Change a file in ~/AnyOS on Windows and watch it appear in Linux.
- [ ] Open a terminal and run `df -h` to see your free disk space.
- [ ] Save a restore point from AnyOS Backups.
- [ ] Install one Pack from AnyOS > Packs.
- [ ] Ask Linux Coach about one error message.
"#;

const STUDENT_README: &str = r#"# Student starter

Welcome! Your AnyOS Student kit lives in ~/AnyOS/Starter.

- `study-plan.md` - a simple preview / focus / recall cycle
- `flashcards.md` - a short card template
- `notes.md` - lecture and reading notes
- `wallpaper.svg` - your Student desktop wallpaper

## Recommended packs in AnyOS > Packs

- **Study & notes** - flashcards, dictionary, Zim notes and Xournal++ handwriting
- **Data & AI** - Jupyter notebooks, pandas and first machine-learning models

Everything is optional: install only what you need from Packs.
"#;

const STUDENT_NOTES: &str = r#"# Course notes

## Topic

### Key idea

### Questions to revisit

- [ ] 

## Summary in three sentences
"#;

const DEVELOPER_README: &str = r#"# Developer starter

Your AnyOS Developer kit lives in ~/AnyOS/Starter.

- `hello.py` - run with `python3 hello.py`
- `hello.sh` - run with `bash hello.sh`
- `web/index.html` - open in Firefox
- `wallpaper.svg` - your Developer desktop wallpaper

## Recommended packs in AnyOS > Packs

- **Starter essentials** - git, curl, vim, build-essential, pip and venv
- **Containers (Podman + Compose)** - OCI containers with no daemon
- **Rust & native builds** - Rust compiler and Cargo

## Project templates

Open **AnyOS > Library > Manage a machine > Starter project** to create
React/Vite, FastAPI, Rust, Go, Embedded or Data notebook projects in
~/AnyOS/Projects. Keep big Git repositories in ~/projects inside Linux.
"#;

const CREATOR_README: &str = r#"# Creator starter

Your AnyOS Creator kit lives in ~/AnyOS/Starter.

- `storyboard.md` - plan a short video or scene
- `ideas.md` - a place to capture ideas and references
- `portfolio/index.html` - a simple page for your work
- `wallpaper.svg` - your Creator desktop wallpaper

## Recommended packs in AnyOS > Packs

- **Video & streaming** - OBS Studio, Kdenlive and HandBrake
- **3D, CAD & PCB design** - Blender, FreeCAD, OpenSCAD and KiCad
- **Game development** - Godot 3 plus SDL2/OpenGL headers
"#;

const CREATOR_STORYBOARD: &str = r#"# Storyboard

**Title:**
**Length:** 30-60 seconds
**Audience:**
**One sentence promise:**

| # | Time | Picture | Action / camera | Sound / music | Text on screen |
| - | ---- | ------- | --------------- | ------------- | -------------- |
| 1 | 0:00 |         |                 |               |                |
| 2 | 0:05 |         |                 |               |                |
| 3 | 0:10 |         |                 |               |                |
| 4 | 0:15 |         |                 |               |                |
"#;

const CREATOR_IDEAS: &str = r#"# Ideas and references

- [ ] Idea 1
- [ ] Idea 2
- [ ] Idea 3

## References

- 
"#;

const CREATOR_PORTFOLIO: &str = r#"<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>My portfolio</title>
  <style>
    body { font-family: system-ui, sans-serif; margin: 3rem auto; max-width: 42rem; padding: 0 1rem; line-height: 1.6; background: #140c24; color: #f5eaff; }
    h1 { font-size: 2.4rem; margin-bottom: .2rem; }
    .tag { color: #f0abfc; }
    .card { background: #1f1435; border: 1px solid #3b2a5f; border-radius: 14px; padding: 1rem 1.2rem; margin: 1rem 0; }
    a { color: #f0abfc; }
  </style>
</head>
<body>
  <h1>Your name</h1>
  <p class="tag">Video &middot; Design &middot; Stories</p>
  <div class="card"><h2>Project one</h2><p>Describe what you made and what you learned.</p></div>
  <div class="card"><h2>Project two</h2><p>Edit this page in ~/AnyOS/Starter/portfolio/index.html.</p></div>
</body>
</html>
"#;

const TINKERER_README: &str = r#"# Tinkerer starter

Your AnyOS Tinkerer kit lives in ~/AnyOS/Starter.

- `hello.py` - edit it and run `python3 hello.py`
- `web/index.html` - a tiny page you can change
- `ideas.txt` - things to try next
- `wallpaper.svg` - your Tinkerer desktop wallpaper

## Recommended packs in AnyOS > Packs

- **Arduino & electronics** - Arduino IDE, KiCad, AVR/ARM toolchains and serial tools
- **Containers (Podman + Compose)** - try services without installing them on Windows
- **Security lab** - Wireshark and learning tools

When an error appears, open **Linux Coach** in AnyOS and paste it there.
"#;

const OFFICE_README: &str = r#"# Office starter

Your AnyOS Office kit lives in ~/AnyOS/Starter.

- `welcome.md` - a blank page for writing
- `letter-template.txt` - a letter to adapt
- `budget.csv` - a simple budget table (opens in LibreOffice Calc)
- `todo.md` - a short weekly task list
- `wallpaper.svg` - your Office desktop wallpaper

## Recommended packs in AnyOS > Packs

- **Study & notes** - Zim notes, dictionary, flashcards and Xournal++
- **Security lab** - optional privacy and network learning tools
"#;

const OFFICE_BUDGET: &str = "Category,Planned,Actual,Difference
Rent,0,0,0
Food,0,0,0
Transport,0,0,0
Utilities,0,0,0
Savings,0,0,0
";
const OFFICE_TODO: &str = "# Weekly tasks

- [ ] Task one
- [ ] Task two
- [ ] Task three

## Appointments

| Day | Time | What |
| --- | ---- | ---- |
| Mon |      |      |
| Tue |      |      |
| Wed |      |      |
";

static ROLES: &[RoleDef] = &[
    RoleDef {
        id: "student",
        name: "Student",
        tagline: "Study plan, flashcards and notes - plus study and data packs",
        packs: &["study", "data-ai"],
        files: &[
            RoleFile {
                path: "README.md",
                content: STUDENT_README,
            },
            RoleFile {
                path: "study-plan.md",
                content: STUDY_PLAN,
            },
            RoleFile {
                path: "flashcards.md",
                content: STUDY_FLASHCARDS,
            },
            RoleFile {
                path: "notes.md",
                content: STUDENT_NOTES,
            },
        ],
    },
    RoleDef {
        id: "developer",
        name: "Developer",
        tagline: "Code starters, web page and a project workspace - plus dev packs",
        packs: &["starter", "containers", "rust"],
        files: &[
            RoleFile {
                path: "README.md",
                content: DEVELOPER_README,
            },
            RoleFile {
                path: "hello.py",
                content: "print(\"Hello from Python inside AnyOS!\")\n",
            },
            RoleFile {
                path: "hello.sh",
                content: "#!/usr/bin/env bash\necho \"Hello from Bash inside AnyOS!\"\n",
            },
            RoleFile {
                path: "web/index.html",
                content: TINKER_WEB,
            },
        ],
    },
    RoleDef {
        id: "creator",
        name: "Creator",
        tagline: "Storyboard, ideas and a portfolio page - plus media packs",
        packs: &["video", "design3d", "gamedev"],
        files: &[
            RoleFile {
                path: "README.md",
                content: CREATOR_README,
            },
            RoleFile {
                path: "storyboard.md",
                content: CREATOR_STORYBOARD,
            },
            RoleFile {
                path: "ideas.md",
                content: CREATOR_IDEAS,
            },
            RoleFile {
                path: "portfolio/index.html",
                content: CREATOR_PORTFOLIO,
            },
        ],
    },
    RoleDef {
        id: "tinkerer",
        name: "Tinkerer",
        tagline: "Small things to try, tinker with and learn - plus maker packs",
        packs: &["electronics", "containers", "security"],
        files: &[
            RoleFile {
                path: "README.md",
                content: TINKERER_README,
            },
            RoleFile {
                path: "hello.py",
                content: TINKER_PY,
            },
            RoleFile {
                path: "web/index.html",
                content: TINKER_WEB,
            },
            RoleFile {
                path: "ideas.txt",
                content: TINKER_IDEAS,
            },
        ],
    },
    RoleDef {
        id: "office",
        name: "Office",
        tagline: "Writing, letters, budget and tasks - plus notes packs",
        packs: &["study"],
        files: &[
            RoleFile {
                path: "README.md",
                content: OFFICE_README,
            },
            RoleFile {
                path: "welcome.md",
                content: WRITE_WELCOME,
            },
            RoleFile {
                path: "letter-template.txt",
                content: WRITE_LETTER,
            },
            RoleFile {
                path: "budget.csv",
                content: OFFICE_BUDGET,
            },
            RoleFile {
                path: "todo.md",
                content: OFFICE_TODO,
            },
        ],
    },
];

/// Map old role ids from earlier releases to the five current presets.
pub fn normalize_role(role: &str) -> Option<&'static str> {
    match role.trim().to_ascii_lowercase().as_str() {
        "student" | "learn" | "study" => Some("student"),
        "developer" | "code" | "build" => Some("developer"),
        "creator" | "write" => Some("creator"),
        "tinkerer" | "tinker" => Some("tinkerer"),
        "office" => Some("office"),
        _ => None,
    }
}

pub fn valid_role(role: &str) -> bool {
    normalize_role(role).is_some()
}

#[derive(Serialize, Clone, Debug)]
pub struct RolePresetInfo {
    pub id: String,
    pub name: String,
    pub tagline: String,
    pub files: Vec<String>,
    pub packs: Vec<String>,
    pub pack_names: Vec<String>,
}

fn role_def(role: &str) -> Option<&'static RoleDef> {
    let id = normalize_role(role)?;
    ROLES.iter().find(|r| r.id == id)
}

pub fn role_info(role: &str) -> Option<RolePresetInfo> {
    let def = role_def(role)?;
    let catalog = crate::packs::list();
    Some(RolePresetInfo {
        id: def.id.to_string(),
        name: def.name.to_string(),
        tagline: def.tagline.to_string(),
        files: def.files.iter().map(|f| f.path.to_string()).collect(),
        packs: def.packs.iter().map(|p| p.to_string()).collect(),
        pack_names: def
            .packs
            .iter()
            .map(|id| {
                catalog
                    .iter()
                    .find(|p| p.id == *id)
                    .map(|p| p.name.clone())
                    .unwrap_or_else(|| id.to_string())
            })
            .collect(),
    })
}

#[tauri::command]
pub fn list_role_presets() -> Vec<RolePresetInfo> {
    ROLES.iter().filter_map(|r| role_info(r.id)).collect()
}

/// A role-specific SVG wallpaper written to Starter/wallpaper.svg and applied
/// on Xfce desktops while the machine is running.
pub fn role_wallpaper(role_id: &str) -> String {
    let (c1, c2, c3, shape, label) = match role_id {
        "student" => ("#0b1e4a", "#2563eb", "#93c5fd", "books", "STUDENT"),
        "developer" => ("#07111f", "#0ea5e9", "#38bdf8", "code", "DEVELOPER"),
        "creator" => ("#24103f", "#db2777", "#f0abfc", "curve", "CREATOR"),
        "tinkerer" => ("#052e2b", "#f59e0b", "#6ee7b7", "gears", "TINKERER"),
        _ => ("#1f2937", "#64748b", "#cbd5e1", "waves", "OFFICE"),
    };
    let art = match shape {
        "books" => {
            r##"<rect x="1180" y="430" width="430" height="70" rx="14" fill="#ffffff" opacity="0.14"/><rect x="1210" y="360" width="370" height="70" rx="14" fill="#ffffff" opacity="0.22"/><rect x="1160" y="500" width="470" height="70" rx="14" fill="#ffffff" opacity="0.10"/>"##
        }
        "code" => {
            r##"<text x="1130" y="620" font-family="monospace" font-size="260" font-weight="700" fill="#ffffff" opacity="0.13">&lt;/&gt;</text>"##
        }
        "curve" => {
            r##"<path d="M980 700 C1180 300, 1420 820, 1700 360" fill="none" stroke="#ffffff" stroke-width="46" opacity="0.16" stroke-linecap="round"/><circle cx="1520" cy="280" r="120" fill="#ffffff" opacity="0.10"/>"##
        }
        "gears" => {
            r##"<circle cx="1420" cy="500" r="200" fill="none" stroke="#ffffff" stroke-width="52" opacity="0.12"/><circle cx="1420" cy="500" r="64" fill="#ffffff" opacity="0.16"/><circle cx="1660" cy="720" r="96" fill="none" stroke="#ffffff" stroke-width="34" opacity="0.12"/>"##
        }
        _ => {
            r##"<path d="M1010 690 C1200 500, 1420 820, 1720 560" fill="none" stroke="#ffffff" stroke-width="40" opacity="0.14" stroke-linecap="round"/><path d="M1040 780 C1240 610, 1460 880, 1740 660" fill="none" stroke="#ffffff" stroke-width="26" opacity="0.10" stroke-linecap="round"/>"##
        }
    };
    format!(
        r##"<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg" width="1920" height="1080" viewBox="0 0 1920 1080">
  <defs>
    <linearGradient id="bg" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0%" stop-color="{c1}"/>
      <stop offset="60%" stop-color="{c2}"/>
      <stop offset="100%" stop-color="{c1}"/>
    </linearGradient>
    <radialGradient id="glow" cx="0.78" cy="0.28" r="0.65">
      <stop offset="0%" stop-color="{c3}" stop-opacity="0.42"/>
      <stop offset="100%" stop-color="{c3}" stop-opacity="0"/>
    </radialGradient>
  </defs>
  <rect width="1920" height="1080" fill="url(#bg)"/>
  <rect width="1920" height="1080" fill="url(#glow)"/>
  {art}
  <text x="110" y="910" font-family="system-ui, 'Segoe UI', sans-serif" font-size="74" font-weight="700" letter-spacing="10" fill="#ffffff" opacity="0.88">{label}</text>
  <text x="114" y="962" font-family="system-ui, 'Segoe UI', sans-serif" font-size="26" letter-spacing="4" fill="#ffffff" opacity="0.55">ANYOS DESKTOP</text>
</svg>
"##,
        c1 = c1,
        c2 = c2,
        c3 = c3,
        art = art,
        label = label
    )
}

fn write_role_files(root: &Path, role: &str) -> Result<(String, Vec<String>), String> {
    let def = role_def(role).ok_or("Unknown role preset.")?;
    let base = root.join("Starter");
    std::fs::create_dir_all(&base).map_err(|e| e.to_string())?;
    let mut created = Vec::new();
    for file in def.files {
        let target = base.join(file.path);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        if target.exists() {
            continue;
        }
        std::fs::write(&target, file.content).map_err(|e| e.to_string())?;
        created.push(format!("Starter/{}", file.path));
    }
    let wallpaper = base.join("wallpaper.svg");
    let wallpaper_existed = wallpaper.exists();
    std::fs::write(&wallpaper, role_wallpaper(def.id)).map_err(|e| e.to_string())?;
    if !wallpaper_existed {
        created.push("Starter/wallpaper.svg".to_string());
    }
    let manifest = serde_json::json!({
        "role": def.id,
        "name": def.name,
        "recommended_packs": def.packs,
        "wallpaper": "Starter/wallpaper.svg",
        "updated_at": crate::clock::utc_rfc3339(),
    });
    std::fs::write(
        base.join("role.json"),
        serde_json::to_string_pretty(&manifest).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    Ok((def.name.to_string(), created))
}

fn apply_guest_wallpaper(ssh_port: u16, user: &str, role_id: &str, host_mtime: f64) -> bool {
    let svg = role_wallpaper(role_id);
    let script = format!(
        r#"set -e
mkdir -p "$HOME/AnyOS/Starter"
cat > "$HOME/AnyOS/Starter/wallpaper.svg" <<'ANYOS_WALLPAPER_EOF'
{svg}ANYOS_WALLPAPER_EOF
# Match the Windows copy's timestamp so the sync loop treats the two files as
# already identical instead of creating a conflict file for the wallpaper.
touch -d "@{host_mtime:.3}" "$HOME/AnyOS/Starter/wallpaper.svg" 2>/dev/null || true
if command -v xfconf-query >/dev/null 2>&1; then
  export DISPLAY="${{DISPLAY:-:0}}"
  if [ -z "$DBUS_SESSION_BUS_ADDRESS" ] && [ -S "/run/user/$(id -u)/bus" ]; then
    export DBUS_SESSION_BUS_ADDRESS="unix:path=/run/user/$(id -u)/bus"
  fi
  # Older Workbench images run the session bus in /tmp/dbus-*; read the
  # environment from the running xfdesktop process if the default is missing.
  DESKTOP_PID=$(ps -u "$(id -u)" -o pid=,comm= 2>/dev/null | awk '$2=="xfdesktop"{{print $1; exit}}')
  if [ -n "$DESKTOP_PID" ] && [ -r "/proc/$DESKTOP_PID/environ" ]; then
    SESSION_ENV=$(tr '\0' '\n' < "/proc/$DESKTOP_PID/environ" 2>/dev/null)
    SESSION_DBUS=$(printf '%s\n' "$SESSION_ENV" | sed -n 's/^DBUS_SESSION_BUS_ADDRESS=//p' | head -n 1)
    SESSION_DISPLAY=$(printf '%s\n' "$SESSION_ENV" | sed -n 's/^DISPLAY=//p' | head -n 1)
    SESSION_XAUTH=$(printf '%s\n' "$SESSION_ENV" | sed -n 's/^XAUTHORITY=//p' | head -n 1)
    if [ -n "$SESSION_DBUS" ]; then export DBUS_SESSION_BUS_ADDRESS="$SESSION_DBUS"; fi
    if [ -n "$SESSION_DISPLAY" ]; then export DISPLAY="$SESSION_DISPLAY"; fi
    if [ -n "$SESSION_XAUTH" ]; then export XAUTHORITY="$SESSION_XAUTH"; fi
  fi
  CHANGED=0
  WALL="$HOME/AnyOS/Starter/wallpaper.svg"
  # Current monitors from XRandR (for example Virtual-1 or VNC-0). Property
  # paths are created on demand; fresh images often have no backdrop props.
  MONITORS=""
  if command -v xrandr >/dev/null 2>&1; then
    MONITORS=$(xrandr --query 2>/dev/null | awk '/ connected/{{print $1}}')
  fi
  [ -z "$MONITORS" ] && MONITORS="Virtual-1"
  for MON in $MONITORS; do
    for WS in workspace0 workspace1 workspace2 workspace3; do
      PROP="/backdrop/screen0/monitor${{MON}}/${{WS}}/last-image"
      if xfconf-query -c xfce4-desktop -p "$PROP" -n -t string -s "$WALL" >/dev/null 2>&1 || xfconf-query -c xfce4-desktop -p "$PROP" -s "$WALL" >/dev/null 2>&1; then
        CHANGED=1
      fi
      STYLE="/backdrop/screen0/monitor${{MON}}/${{WS}}/image-style"
      xfconf-query -c xfce4-desktop -p "$STYLE" -n -t int -s 5 >/dev/null 2>&1 || xfconf-query -c xfce4-desktop -p "$STYLE" -s 5 >/dev/null 2>&1 || true
    done
  done
  if command -v xfdesktop >/dev/null 2>&1; then
    xfdesktop --reload >/dev/null 2>&1 || true
  fi
  if [ "$CHANGED" = "1" ]; then
    echo ANYOS_WALLPAPER_APPLIED
  else
    echo ANYOS_WALLPAPER_NO_DESKTOP
  fi
else
  echo ANYOS_WALLPAPER_FILE_ONLY
fi
"#,
        svg = svg,
        host_mtime = host_mtime,
    );
    let mut applied = false;
    let finished = vm::ssh_script(ssh_port, user, &script, |line| {
        if line.contains("ANYOS_WALLPAPER_APPLIED") {
            applied = true;
        }
    });
    finished && applied
}

/// Apply a role preset: create starter files and wallpaper in ~/AnyOS, save
/// the role on the machine, and set the wallpaper on a running Xfce desktop.
#[tauri::command]
pub fn apply_role_preset(id: String, role: String) -> Result<RoleResult, String> {
    let def = role_def(&role).ok_or("Unknown role preset.")?;
    let mut rec = store::load(&id).map_err(|e| e.to_string())?;
    let share = rec.share_dir();
    std::fs::create_dir_all(&share).map_err(|e| e.to_string())?;
    let (name, created) = write_role_files(&share, def.id)?;
    rec.role = Some(def.id.to_string());
    rec.welcome_done = true;
    store::save(&rec).map_err(|e| e.to_string())?;
    let host_mtime = std::fs::metadata(share.join("Starter").join("wallpaper.svg"))
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0);
    let wallpaper_applied =
        if vm::record_alive(&rec) && rec.ssh_port != 0 && vm::ssh_ready(rec.ssh_port) {
            apply_guest_wallpaper(rec.ssh_port, &rec.user(), def.id, host_mtime)
        } else {
            false
        };
    crate::agent::nudge_sync(&id);
    let packs: Vec<String> = def.packs.iter().map(|p| p.to_string()).collect();
    let wall_note = if wallpaper_applied {
        " Wallpaper applied on the desktop."
    } else if vm::record_alive(&rec) {
        " Wallpaper saved in Starter/wallpaper.svg for the next login."
    } else {
        " Wallpaper saved in Starter/wallpaper.svg."
    };
    let message = if created.is_empty() {
        format!("{name} selected - starter files refreshed in ~/AnyOS/Starter.{wall_note}")
    } else {
        format!(
            "{name} selected - added {} starter file{} to ~/AnyOS/Starter.{wall_note}",
            created.len(),
            if created.len() == 1 { "" } else { "s" }
        )
    };
    crate::audit::record(
        "role.apply",
        &format!("Applied the {name} role preset to {}", rec.name),
    );
    Ok(RoleResult {
        role: def.id.to_string(),
        name,
        share_dir: share.display().to_string(),
        created,
        packs,
        wallpaper_applied,
        message,
    })
}

/// Skip the first-open role launcher without choosing a role.
#[tauri::command]
pub fn skip_welcome(id: String) -> Result<(), String> {
    let mut rec = store::load(&id).map_err(|e| e.to_string())?;
    rec.welcome_done = true;
    store::save(&rec).map_err(|e| e.to_string())
}

/// Create the shared-folder marker that ticks the guest checklist's restore
/// point step after a restore point or backup is saved.
pub fn mark_restore_point_saved(rec: &store::VmRecord) {
    let dir = rec.share_dir().join(".anyos-onboarding");
    if std::fs::create_dir_all(&dir).is_ok() {
        let _ = std::fs::write(dir.join("restore-point"), crate::clock::utc_rfc3339());
    }
}

/// Install/update the desktop checklist in a running guest. Works on older
/// Workbench images too; skips quietly when Tkinter is unavailable.
pub fn install_guest_checklist(ssh_port: u16, user: &str) {
    let script = format!(
        r#"set -e
if ! command -v python3 >/dev/null 2>&1; then
  echo ANYOS_CHECKLIST_NO_PYTHON
  exit 0
fi
# Workbench images before v0.5.0 did not bundle python3-tk; install it once
# so the checklist works on older Workbench machines too (best effort).
if ! python3 -c 'import tkinter' >/dev/null 2>&1; then
  if command -v apt-get >/dev/null 2>&1; then
    sudo -n env DEBIAN_FRONTEND=noninteractive apt-get update -qq >/dev/null 2>&1 || true
    sudo -n env DEBIAN_FRONTEND=noninteractive apt-get install -y python3-tk >/dev/null 2>&1 || true
  fi
fi
if ! python3 -c 'import tkinter' >/dev/null 2>&1; then
  echo ANYOS_CHECKLIST_NO_TK
  exit 0
fi
sudo -n mkdir -p /usr/local/bin /usr/local/share/applications /etc/xdg/autostart
sudo -n tee /usr/local/bin/anyos-welcome >/dev/null <<'ANYOS_WELCOME_EOF'
{welcome}
ANYOS_WELCOME_EOF
sudo -n chmod 0755 /usr/local/bin/anyos-welcome
sudo -n tee /usr/local/bin/anyos-tour >/dev/null <<'ANYOS_TOUR_EOF'
{tour}
ANYOS_TOUR_EOF
sudo -n chmod 0755 /usr/local/bin/anyos-tour
sudo -n tee /usr/local/share/applications/anyos-checklist.desktop >/dev/null <<'ANYOS_LAUNCHER_EOF'
{launcher}
ANYOS_LAUNCHER_EOF
sudo -n tee /usr/local/share/applications/anyos-tour.desktop >/dev/null <<'ANYOS_TOUR_LAUNCHER_EOF'
{tour_launcher}
ANYOS_TOUR_LAUNCHER_EOF
sudo -n tee /etc/xdg/autostart/anyos-checklist.desktop >/dev/null <<'ANYOS_AUTOSTART_EOF'
{autostart}
ANYOS_AUTOSTART_EOF
mkdir -p "$HOME/Desktop" "$HOME/.local/share/applications"
cp /usr/local/share/applications/anyos-checklist.desktop "$HOME/Desktop/AnyOS Checklist.desktop"
chmod +x "$HOME/Desktop/AnyOS Checklist.desktop"
cp /usr/local/share/applications/anyos-checklist.desktop "$HOME/.local/share/applications/anyos-checklist.desktop"
cp /usr/local/share/applications/anyos-tour.desktop "$HOME/Desktop/AnyOS Desktop Tour.desktop"
chmod +x "$HOME/Desktop/AnyOS Desktop Tour.desktop"
cp /usr/local/share/applications/anyos-tour.desktop "$HOME/.local/share/applications/anyos-tour.desktop"
# Mark the Desktop launchers trusted for Xfce (best effort; harmless elsewhere).
if command -v gio >/dev/null 2>&1; then
  for L in "$HOME/Desktop/AnyOS Checklist.desktop" "$HOME/Desktop/AnyOS Desktop Tour.desktop"; do
    SUM=$(sha256sum "$L" 2>/dev/null | cut -d' ' -f1 || true)
    [ -n "$SUM" ] && gio set "$L" metadata::xfce-exe-checksum "$SUM" >/dev/null 2>&1 || true
  done
fi
echo ANYOS_CHECKLIST_OK
"#,
        welcome = WELCOME_PY,
        launcher = CHECKLIST_LAUNCHER,
        autostart = CHECKLIST_AUTOSTART,
        tour = TOUR_PY,
        tour_launcher = TOUR_LAUNCHER,
    );
    for _ in 0..20 {
        let mut done = false;
        let finished = vm::ssh_script(ssh_port, user, &script, |line| {
            if line.contains("ANYOS_CHECKLIST_OK") || line.contains("ANYOS_CHECKLIST_NO_TK") {
                done = true;
            }
        });
        if finished && done {
            return;
        }
        std::thread::sleep(std::time::Duration::from_secs(3));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_role_has_starter_files_and_safe_paths() {
        for role in ROLES {
            assert!(valid_role(role.id));
            assert!(!role.files.is_empty(), "{} has no files", role.id);
            for file in role.files {
                assert!(!file.path.starts_with('/') && !file.path.contains(".."));
                assert!(!file.content.is_empty());
            }
        }
        assert!(!valid_role("unknown"));
        assert!(WELCOME_PY.contains("Your first steps in Linux"));
        assert!(WELCOME_PY.contains("Take the desktop tour"));
        assert!(WELCOME_PY.contains("anyos-tour"));
        assert!(CHECKLIST_AUTOSTART.contains("anyos-welcome --once"));
        assert!(TOUR_PY.contains("DESKTOP TOUR"));
        assert!(TOUR_PY.contains("Skip tour"));
        assert!(TOUR_PY.contains("Start Here"));
        assert!(TOUR_LAUNCHER.contains("Exec=/usr/local/bin/anyos-tour"));
    }

    #[test]
    fn role_files_are_created_once_and_do_not_overwrite_edits() {
        let dir =
            std::env::temp_dir().join(format!("anyos-role-test-{}", uuid::Uuid::new_v4().simple()));
        let (name, created) = write_role_files(&dir, "developer").unwrap();
        assert_eq!(name, "Developer");
        assert!(created.iter().any(|p| p == "Starter/hello.py"));
        let hello = dir.join("Starter").join("hello.py");
        std::fs::write(&hello, "my edits").unwrap();
        let (_, again) = write_role_files(&dir, "developer").unwrap();
        assert!(again.is_empty());
        assert_eq!(std::fs::read_to_string(&hello).unwrap(), "my edits");
        assert!(dir.join("Starter").join("wallpaper.svg").is_file());
        assert!(dir.join("Starter").join("role.json").is_file());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn five_role_presets_have_recommended_packs_and_legacy_ids_map() {
        assert_eq!(ROLES.len(), 5);
        for role in ROLES {
            let info = role_info(role.id).unwrap();
            assert!(!info.files.is_empty());
            assert!(!info.packs.is_empty());
            for pack in &info.packs {
                assert!(
                    crate::packs::list().iter().any(|p| p.id == *pack),
                    "{} -> {}",
                    role.id,
                    pack
                );
            }
            assert!(role_wallpaper(role.id).contains("<svg"));
        }
        assert_eq!(normalize_role("learn"), Some("student"));
        assert_eq!(normalize_role("code"), Some("developer"));
        assert_eq!(normalize_role("write"), Some("creator"));
        assert_eq!(normalize_role("build"), Some("developer"));
        assert_eq!(normalize_role("tinker"), Some("tinkerer"));
        assert!(valid_role("office"));
        assert!(!valid_role("unknown"));
    }
}
