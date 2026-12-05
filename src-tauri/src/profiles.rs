use serde::Serialize;

/// A "what are you here to do" starter kit.
///
/// This is the part no VM manager ships: the machine is not just booted, it is
/// prepared for the thing the person actually came for, with a README in the
/// shared folder telling them where to go next.
#[derive(Serialize, Clone)]
pub struct Profile {
    pub id: String,
    pub name: String,
    pub blurb: String,
    pub packages: Vec<String>,
}

struct Kit {
    id: &'static str,
    name: &'static str,
    blurb: &'static str,
    packages: &'static [&'static str],
    readme: &'static str,
}

const KITS: &[Kit] = &[
    Kit {
        id: "basics",
        name: "Computer science basics",
        blurb: "Compiler, git, editors, debugging and SQLite — the toolkit for a first CS course.",
        packages: &[
            "build-essential",
            "git",
            "curl",
            "vim",
            "tmux",
            "htop",
            "gdb",
            "python3-pip",
            "python3-venv",
            "sqlite3",
        ],
        readme: r#"# Start here — computer science

Everything you need for a first course is installed.

## Try these
- `gcc --version` — the C compiler
- `python3` — the Python REPL (`exit()` to leave)
- `git --version`
- `vimtutor` — 25 minutes that pay off for years

## Where to go next
- MIT Missing Semester: https://missing.csail.mit.edu/
- The Linux command line (free book): https://linuxcommand.org/tlcl.php
- Python tutorial: https://docs.python.org/3/tutorial/

Put your work in this AnyOS folder and it appears on your Windows desktop.
"#,
    },
    Kit {
        id: "web",
        name: "Web development",
        blurb: "Node, npm and a compiler toolchain, ready for a first real project.",
        packages: &["git", "curl", "build-essential", "nodejs", "npm", "python3-pip"],
        readme: r#"# Start here — web development

Node.js, npm and the build toolchain are installed.

## Try this
```bash
mkdir hello && cd hello
npm init -y
npm install express
node -e "require('express') && console.log('express ready')"
```

## Where to go next
- MDN web docs: https://developer.mozilla.org/
- Node.js learn: https://nodejs.org/en/learn
- Frontend practice: https://frontendmasters.com/learn/

Put your project in this AnyOS folder and it appears on your Windows desktop.
"#,
    },
    Kit {
        id: "robotics",
        name: "Robotics and drones",
        blurb: "Python, serial tools, CMake and an ARM cross-compiler for microcontrollers.",
        packages: &[
            "git",
            "curl",
            "build-essential",
            "cmake",
            "python3-pip",
            "python3-venv",
            "python3-numpy",
            "python3-serial",
            "minicom",
            "gcc-arm-none-eabi",
        ],
        readme: r#"# Start here — robotics and drones

Python, NumPy, pyserial, CMake and the ARM cross-compiler are installed.

## First checks
```bash
python3 -c "import serial, numpy; print('pyserial + numpy ok')"
arm-none-eabi-gcc --version | head -1
cmake --version | head -1
```

## Where to go next
- ArduPilot dev docs: https://ardupilot.org/dev/
- PX4 user guide: https://docs.px4.io/main/en/
- ROS 2 tutorials: https://docs.ros.org/en/jazzy/Tutorials.html
- Embedded C with the ARM toolchain: https://interrupt.memfault.com/

Note: 3D simulators run on software rendering inside a virtual machine for now,
so Gazebo will be slow. Give the machine more vCPUs in Settings.
"#,
    },
    Kit {
        id: "data",
        name: "Data and AI",
        blurb: "Python, NumPy, pandas and Jupyter for notebooks and first models.",
        packages: &[
            "git",
            "curl",
            "python3-pip",
            "python3-venv",
            "python3-numpy",
            "python3-pandas",
            "jupyter-notebook",
            "sqlite3",
        ],
        readme: r#"# Start here — data and AI

Python, NumPy, pandas and Jupyter are installed.

## Try this
```bash
jupyter notebook --no-browser --port 8888
```
Then open http://127.0.0.1:8888 from inside the machine's browser.

## Where to go next
- pandas 10 minutes: https://pandas.pydata.org/docs/user_guide/10min.html
- Kaggle learn: https://www.kaggle.com/learn
- Python data science handbook: https://jakevdp.github.io/PythonDataScienceHandbook/

Put notebooks in this AnyOS folder and they appear on your Windows desktop.
"#,
    },
];

pub fn list() -> Vec<Profile> {
    KITS
        .iter()
        .map(|k| Profile {
            id: k.id.to_string(),
            name: k.name.to_string(),
            blurb: k.blurb.to_string(),
            packages: k.packages.iter().map(|p| p.to_string()).collect(),
        })
        .collect()
}

/// The shell script that installs a kit and drops its README in the shared
/// folder. Runs over the machine's SSH channel.
pub fn script(id: &str, user: &str) -> Option<String> {
    let kit = KITS.iter().find(|k| k.id == id)?;
    Some(format!(
        r#"set -e
export DEBIAN_FRONTEND=noninteractive
echo "Preparing {name}…"
sudo -n apt-get update -y
sudo -n apt-get install -y {packages}
mkdir -p "/home/{user}/AnyOS"
cat > "/home/{user}/AnyOS/START-HERE.md" <<'ANYOS_README'
{readme}ANYOS_README
chown {user}:{user} "/home/{user}/AnyOS/START-HERE.md" 2>/dev/null || true
echo "ANYOS_PROFILE_DONE"
"#,
        name = kit.name,
        packages = kit.packages.join(" "),
        user = user,
        readme = kit.readme,
    ))
}

#[tauri::command]
pub fn get_profiles() -> Vec<Profile> {
    list()
}
