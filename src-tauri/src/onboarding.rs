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
    pub message: String,
}

struct RoleFile {
    path: &'static str,
    content: &'static str,
}

struct RoleDef {
    id: &'static str,
    name: &'static str,
    files: &'static [RoleFile],
}

const LEARN_README: &str = r#"# Welcome to Linux

Your Starter folder lives at `~/AnyOS/Starter` inside Linux and in your Windows
AnyOS folder. This is your safe place to experiment: nothing here can harm
Windows.

## First steps

1. On the Linux desktop, open the **AnyOS First Steps** checklist.
2. Try the terminal: open **Terminal**, type `ls` and press Enter.
3. Open Firefox, Files and the shared AnyOS folder from the checklist.
4. In AnyOS (on Windows), click **Backups** on your machine card and save a
   restore point. If something breaks, **Restore** takes you back.

## Three habits that make Linux easy

- `pwd` shows where you are; `ls` shows what is here.
- `cd folder` enters a folder; `cd ..` goes up one level.
- Every command has a manual: `man ls` (press `q` to quit).

## Need help?

Open **Linux Coach** in AnyOS to paste an error or command and get an offline,
plain-language explanation. For deeper guides, open **Learn** in AnyOS.
"#;

const LEARN_CHEATSHEET: &str = r#"AnyOS starter cheat sheet
==========================

Navigation
  pwd                 show the current folder
  ls                  list files (-la shows hidden files and sizes)
  cd folder           enter a folder
  cd ..               go up one level
  cd ~                go to your home folder

Files
  cp a b              copy a to b
  mv a b              move or rename a to b
  mkdir folder        create a folder
  rm file             delete a file (careful: no Recycle Bin)
  cat file            print a file to the terminal
  less file           page through a file (q to quit)
  nano file           edit a file in the terminal (Ctrl+O save, Ctrl+X quit)

Software (Debian / Ubuntu / Workbench)
  sudo apt update     refresh package lists
  sudo apt install X  install a package
  sudo apt remove X   remove a package
  df -h               show free disk space
  free -h             show memory and swap

Safety
  - Read a command before pasting it from the internet.
  - Use AnyOS Backups on the machine card before risky experiments.
  - Files in ~/AnyOS appear on Windows automatically; keep big projects in
    ~/projects and copy deliverables to ~/AnyOS.
"#;

const CODE_README: &str = r#"# Code starter

- `hello.py` - run with `python3 hello.py`
- `hello.sh` - run with `bash hello.sh`
- `web/index.html` - double-click to open in Firefox

Install more tools from **AnyOS > Packs** (for example *Rust & native builds*,
*Data & AI*, or *Containers*). GCC, Python, Node.js and Go are already in
Workbench.

Keep big projects such as Git repositories in `~/projects` inside Linux;
`~/AnyOS` is a live sync folder for small files and deliverables.
"#;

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

const BUILD_C: &str = r#"#include <stdio.h>

int main(void) {
    printf("Hello from C inside AnyOS!\n");
    return 0;
}
"#;

const BUILD_MAKEFILE: &str = "hello: hello.c\n\tgcc -Wall -O2 hello.c -o hello\n\nrun: hello\n\t./hello\n\nclean:\n\trm -f hello\n";

const BUILD_INO: &str = r#"// Blink sketch starter (Arduino IDE is in the Arduino & electronics Pack)
void setup() {
  pinMode(LED_BUILTIN, OUTPUT);
}

void loop() {
  digitalWrite(LED_BUILTIN, HIGH);
  delay(500);
  digitalWrite(LED_BUILTIN, LOW);
  delay(500);
}
"#;

const TINKER_README: &str = r#"# Tinker starter

Pick one small thing and try it:

- Run `python3 hello.py` in a terminal.
- Open `web/index.html` in Firefox.
- Change a line of `hello.py` and run it again.
- Install a Pack from AnyOS > Packs for electronics, 3D, media or containers.

When an error appears you do not understand, open **Linux Coach** in AnyOS and
paste it there for a plain-language explanation.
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

static ROLES: &[RoleDef] = &[
    RoleDef {
        id: "learn",
        name: "Learn Linux",
        files: &[
            RoleFile {
                path: "README.md",
                content: LEARN_README,
            },
            RoleFile {
                path: "linux-cheatsheet.txt",
                content: LEARN_CHEATSHEET,
            },
        ],
    },
    RoleDef {
        id: "code",
        name: "Code",
        files: &[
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
            RoleFile {
                path: "README.md",
                content: CODE_README,
            },
        ],
    },
    RoleDef {
        id: "write",
        name: "Write",
        files: &[
            RoleFile {
                path: "welcome.md",
                content: WRITE_WELCOME,
            },
            RoleFile {
                path: "letter-template.txt",
                content: WRITE_LETTER,
            },
        ],
    },
    RoleDef {
        id: "study",
        name: "Study",
        files: &[
            RoleFile {
                path: "study-plan.md",
                content: STUDY_PLAN,
            },
            RoleFile {
                path: "flashcards.md",
                content: STUDY_FLASHCARDS,
            },
        ],
    },
    RoleDef {
        id: "build",
        name: "Build",
        files: &[
            RoleFile {
                path: "hello.c",
                content: BUILD_C,
            },
            RoleFile {
                path: "Makefile",
                content: BUILD_MAKEFILE,
            },
            RoleFile {
                path: "blink.ino",
                content: BUILD_INO,
            },
        ],
    },
    RoleDef {
        id: "tinker",
        name: "Tinker",
        files: &[
            RoleFile {
                path: "README.md",
                content: TINKER_README,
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
];

pub fn valid_role(role: &str) -> bool {
    ROLES.iter().any(|r| r.id == role)
}

fn write_role_files(root: &Path, role: &str) -> Result<(String, Vec<String>), String> {
    let def = ROLES
        .iter()
        .find(|r| r.id == role)
        .ok_or("Unknown role preset.")?;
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
    Ok((def.name.to_string(), created))
}

/// Apply a "What do you want to do?" role: create starter files in ~/AnyOS,
/// remember the role on the machine, and mark the launcher answered.
#[tauri::command]
pub fn apply_role_preset(id: String, role: String) -> Result<RoleResult, String> {
    let role = role.trim().to_ascii_lowercase();
    if !valid_role(&role) {
        return Err("Unknown role preset.".into());
    }
    let mut rec = store::load(&id).map_err(|e| e.to_string())?;
    let share = rec.share_dir();
    std::fs::create_dir_all(&share).map_err(|e| e.to_string())?;
    let (name, created) = write_role_files(&share, &role)?;
    rec.role = Some(role.clone());
    rec.welcome_done = true;
    store::save(&rec).map_err(|e| e.to_string())?;
    let message = if created.is_empty() {
        format!("{name} selected - starter files are already in ~/AnyOS/Starter")
    } else {
        format!(
            "{name} selected - added {} starter file{} to ~/AnyOS/Starter",
            created.len(),
            if created.len() == 1 { "" } else { "s" }
        )
    };
    Ok(RoleResult {
        role,
        name,
        share_dir: share.display().to_string(),
        created,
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
        let (name, created) = write_role_files(&dir, "code").unwrap();
        assert_eq!(name, "Code");
        assert!(created.iter().any(|p| p == "Starter/hello.py"));
        let hello = dir.join("Starter").join("hello.py");
        std::fs::write(&hello, "my edits").unwrap();
        let (_, again) = write_role_files(&dir, "code").unwrap();
        assert!(again.is_empty());
        assert_eq!(std::fs::read_to_string(&hello).unwrap(), "my edits");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
