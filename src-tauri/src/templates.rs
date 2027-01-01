//! Starter project templates (item 131).
//!
//! Six curated, runnable starter folders (React/Vite, Python/FastAPI, Rust,
//! Go, Embedded, Data notebook) written into a machine's shared folder under
//! `Projects/`, so they appear in Linux at `~/AnyOS/Projects` and in Windows
//! in the machine's shared folder on this PC.

use crate::{audit, store};
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Serialize, Clone, Debug)]
pub struct ProjectTemplateInfo {
    pub id: String,
    pub name: String,
    pub description: String,
    pub run_hint: String,
    pub files: Vec<String>,
}

#[derive(Serialize, Clone, Debug)]
pub struct ProjectCreateResult {
    pub path: String,
    pub folder: String,
    pub files: Vec<String>,
    pub message: String,
}

struct TemplateFile {
    path: &'static str,
    content: &'static str,
}

struct TemplateDef {
    id: &'static str,
    name: &'static str,
    description: &'static str,
    run_hint: &'static str,
    files: &'static [TemplateFile],
}

const REACT_PACKAGE: &str = r#"{
  "name": "anyos-react-app",
  "private": true,
  "version": "0.1.0",
  "type": "module",
  "scripts": {
    "dev": "vite",
    "build": "tsc -b && vite build",
    "preview": "vite preview"
  },
  "dependencies": {
    "react": "^19.0.0",
    "react-dom": "^19.0.0"
  },
  "devDependencies": {
    "@types/react": "^19.0.0",
    "@types/react-dom": "^19.0.0",
    "@vitejs/plugin-react": "^4.3.0",
    "typescript": "^5.6.0",
    "vite": "^6.0.0"
  }
}
"#;

const REACT_INDEX: &str = r#"<!doctype html>
<html lang="en">
  <head>
    <meta charset="UTF-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1.0" />
    <title>AnyOS React app</title>
  </head>
  <body>
    <div id="root"></div>
    <script type="module" src="/src/main.tsx"></script>
  </body>
</html>
"#;

const REACT_MAIN: &str = r#"import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import "./styles.css";

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
"#;

const REACT_APP: &str = r#"import { useState } from "react";

export default function App() {
  const [count, setCount] = useState(0);
  return (
    <main>
      <h1>Hello from React inside AnyOS</h1>
      <p>Edit <code>src/App.tsx</code> and save - Vite reloads immediately.</p>
      <button onClick={() => setCount((c) => c + 1)}>Clicked {count} times</button>
    </main>
  );
}
"#;

const REACT_CSS: &str = r#":root {
  font-family: system-ui, -apple-system, "Segoe UI", sans-serif;
  color: #1c2430;
  background: #f4f7fb;
}
body { margin: 0; }
main { max-width: 42rem; margin: 4rem auto; padding: 0 1.5rem; line-height: 1.6; }
button { font-size: 1rem; padding: 0.6rem 1rem; border-radius: 0.6rem; border: 1px solid #cbd5e1; cursor: pointer; }
"#;

const FASTAPI_MAIN: &str = r#"from fastapi import FastAPI

app = FastAPI(title="AnyOS FastAPI starter")


@app.get("/")
def read_root() -> dict[str, str]:
    return {"message": "Hello from FastAPI inside AnyOS"}


@app.get("/health")
def health() -> dict[str, str]:
    return {"status": "ok"}
"#;

const FASTAPI_REQ: &str = r#"fastapi>=0.115
uvicorn[standard]>=0.30
"#;

const FASTAPI_TEST: &str = r#"from fastapi.testclient import TestClient

from app.main import app


def test_health() -> None:
    client = TestClient(app)
    response = client.get("/health")
    assert response.status_code == 200
    assert response.json() == {"status": "ok"}
"#;

const RUST_CARGO: &str = r#"[package]
name = "anyos-rust-cli"
version = "0.1.0"
edition = "2021"

[dependencies]
"#;

const RUST_MAIN: &str = r#"use std::env;

fn main() {
    let name = env::args().nth(1).unwrap_or_else(|| "AnyOS".to_string());
    println!("Hello, {name}! Built with Rust inside Linux.");
}
"#;

const GO_MOD: &str = r#"module anyos-go-service

go 1.22
"#;

const GO_MAIN: &str = r#"package main

import (
	"encoding/json"
	"fmt"
	"log"
	"net/http"
)

func main() {
	http.HandleFunc("/", func(w http.ResponseWriter, r *http.Request) {
		w.Header().Set("Content-Type", "application/json")
		_ = json.NewEncoder(w).Encode(map[string]string{"message": "Hello from Go inside AnyOS"})
	})
	http.HandleFunc("/health", func(w http.ResponseWriter, r *http.Request) {
		w.Header().Set("Content-Type", "application/json")
		_ = json.NewEncoder(w).Encode(map[string]string{"status": "ok"})
	})
	fmt.Println("Listening on http://localhost:8080")
	log.Fatal(http.ListenAndServe(":8080", nil))
}
"#;

const EMBEDDED_PIO: &str = r#"; PlatformIO project for a blinking LED
[env:uno]
platform = atmelavr
board = uno
framework = arduino

[env:pico]
platform = raspberrypi
board = pico
framework = arduino
"#;

const EMBEDDED_CPP: &str = r#"// Blink a built-in LED. Works on Arduino Uno (pin 13 / LED_BUILTIN)
// and Raspberry Pi Pico (LED_BUILTIN) with the Arduino framework.
#include <Arduino.h>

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

const NOTEBOOK: &str = r##"{
 "cells": [
  {
   "cell_type": "markdown",
   "metadata": {},
   "source": ["# AnyOS data notebook\n", "\n", "Edit the code cells, then run them in Jupyter Notebook or JupyterLab.\n"]
  },
  {
   "cell_type": "code",
   "execution_count": null,
   "metadata": {},
   "outputs": [],
   "source": ["import pandas as pd\n", "df = pd.read_csv('data/sample.csv')\n", "df.describe()\n"]
  },
  {
   "cell_type": "code",
   "execution_count": null,
   "metadata": {},
   "outputs": [],
   "source": ["df.groupby('group')['score'].mean().sort_values(ascending=False)\n"]
  }
 ],
 "metadata": {
  "kernelspec": {"display_name": "Python 3", "language": "python", "name": "python3"},
  "language_info": {"name": "python"}
 },
 "nbformat": 4,
 "nbformat_minor": 5
}
"##;

const NOTEBOOK_CSV: &str =
    "name,group,score\nAlpha,red,8\nBeta,blue,6\nGamma,red,9\nDelta,blue,7\nEpsilon,red,10\n";

const README_REACT: &str = "# React + Vite starter\n\n## Run it\n\n```bash\nnpm install\nnpm run dev -- --host 0.0.0.0\n```\n\nThen open the printed address in Firefox inside Linux. The default port\nis 5173.\n\n## Build for production\n\n```bash\nnpm run build\n```\n";

const README_FASTAPI: &str = "# Python FastAPI starter\n\n## Run it\n\n```bash\npython3 -m venv .venv\nsource .venv/bin/activate\npip install -r requirements.txt\nuvicorn app.main:app --reload --host 0.0.0.0 --port 8000\n```\n\nOpen `http://localhost:8000/` and `http://localhost:8000/docs`.\n\n## Test\n\n```bash\npip install pytest httpx\npytest\n```\n";

const README_RUST: &str = "# Rust command-line starter\n\n## Run it\n\n```bash\ncargo run -- World\n```\n\nThe Rust pack (or Rust toolchain) must be installed: open **Packs** in AnyOS\nand install *Rust & native builds* if `cargo` is missing.\n";

const README_GO: &str = "# Go HTTP service starter\n\n## Run it\n\n```bash\ngo run .\n```\n\nThe service listens on `http://localhost:8080/` and `/health`.\n\n## Build a binary\n\n```bash\ngo build -o anyos-go-service .\n```\n";

const README_EMBEDDED: &str = "# Embedded (PlatformIO) starter\n\nA blink sketch for Arduino Uno and Raspberry Pi Pico.\n\n## Build\n\nInstall PlatformIO (or the Arduino IDE from the **Arduino & electronics**\nPack in AnyOS), then from this folder:\n\n```bash\npio run -e uno\n```\n\n`src/main.cpp` is the sketch. The same code compiles for both boards.\n";

const README_NOTEBOOK: &str = "# Data notebook starter\n\n## Run it\n\nInstall the Data pack (Jupyter + pandas) from AnyOS **Packs**, then:\n\n```bash\njupyter notebook analysis.ipynb\n```\n\n`data/sample.csv` is a small example dataset you can replace.\n";

const GITIGNORE_NODE: &str = "node_modules/\ndist/\n.vite/\n";
const GITIGNORE_PY: &str = "__pycache__/\n.venv/\n.pytest_cache/\n";
const GITIGNORE_RUST: &str = "target/\n";
const GITIGNORE_PIO: &str = ".pio/\n";

static TEMPLATES: &[TemplateDef] = &[
    TemplateDef {
        id: "react-vite",
        name: "React + Vite",
        description: "TypeScript React app with Vite dev server, ready for a web UI.",
        run_hint: "npm install && npm run dev -- --host 0.0.0.0",
        files: &[
            TemplateFile {
                path: "package.json",
                content: REACT_PACKAGE,
            },
            TemplateFile {
                path: "index.html",
                content: REACT_INDEX,
            },
            TemplateFile {
                path: "src/main.tsx",
                content: REACT_MAIN,
            },
            TemplateFile {
                path: "src/App.tsx",
                content: REACT_APP,
            },
            TemplateFile {
                path: "src/styles.css",
                content: REACT_CSS,
            },
            TemplateFile {
                path: "README.md",
                content: README_REACT,
            },
            TemplateFile {
                path: ".gitignore",
                content: GITIGNORE_NODE,
            },
        ],
    },
    TemplateDef {
        id: "python-fastapi",
        name: "Python + FastAPI",
        description: "FastAPI web API with a health endpoint and a pytest test.",
        run_hint: "uvicorn app.main:app --reload --port 8000",
        files: &[
            TemplateFile {
                path: "app/main.py",
                content: FASTAPI_MAIN,
            },
            TemplateFile {
                path: "app/__init__.py",
                content: "",
            },
            TemplateFile {
                path: "requirements.txt",
                content: FASTAPI_REQ,
            },
            TemplateFile {
                path: "tests/test_main.py",
                content: FASTAPI_TEST,
            },
            TemplateFile {
                path: "README.md",
                content: README_FASTAPI,
            },
            TemplateFile {
                path: ".gitignore",
                content: GITIGNORE_PY,
            },
        ],
    },
    TemplateDef {
        id: "rust-cli",
        name: "Rust CLI",
        description: "Small Cargo binary project that greets a name from the command line.",
        run_hint: "cargo run -- World",
        files: &[
            TemplateFile {
                path: "Cargo.toml",
                content: RUST_CARGO,
            },
            TemplateFile {
                path: "src/main.rs",
                content: RUST_MAIN,
            },
            TemplateFile {
                path: "README.md",
                content: README_RUST,
            },
            TemplateFile {
                path: ".gitignore",
                content: GITIGNORE_RUST,
            },
        ],
    },
    TemplateDef {
        id: "go-service",
        name: "Go HTTP service",
        description: "Go standard-library JSON server with / and /health routes.",
        run_hint: "go run .",
        files: &[
            TemplateFile {
                path: "go.mod",
                content: GO_MOD,
            },
            TemplateFile {
                path: "main.go",
                content: GO_MAIN,
            },
            TemplateFile {
                path: "README.md",
                content: README_GO,
            },
            TemplateFile {
                path: ".gitignore",
                content: "anyos-go-service\n",
            },
        ],
    },
    TemplateDef {
        id: "embedded",
        name: "Embedded (PlatformIO)",
        description: "Arduino/PlatformIO blink project for Uno and Pi Pico.",
        run_hint: "pio run -e uno",
        files: &[
            TemplateFile {
                path: "platformio.ini",
                content: EMBEDDED_PIO,
            },
            TemplateFile {
                path: "src/main.cpp",
                content: EMBEDDED_CPP,
            },
            TemplateFile {
                path: "README.md",
                content: README_EMBEDDED,
            },
            TemplateFile {
                path: ".gitignore",
                content: GITIGNORE_PIO,
            },
        ],
    },
    TemplateDef {
        id: "data-notebook",
        name: "Data notebook",
        description: "Jupyter notebook with pandas and a small sample CSV.",
        run_hint: "jupyter notebook analysis.ipynb",
        files: &[
            TemplateFile {
                path: "analysis.ipynb",
                content: NOTEBOOK,
            },
            TemplateFile {
                path: "requirements.txt",
                content: "pandas\nmatplotlib\njupyter\n",
            },
            TemplateFile {
                path: "data/sample.csv",
                content: NOTEBOOK_CSV,
            },
            TemplateFile {
                path: "README.md",
                content: README_NOTEBOOK,
            },
            TemplateFile {
                path: ".gitignore",
                content: GITIGNORE_PY,
            },
        ],
    },
];

#[tauri::command]
pub fn list_project_templates() -> Vec<ProjectTemplateInfo> {
    TEMPLATES
        .iter()
        .map(|t| ProjectTemplateInfo {
            id: t.id.to_string(),
            name: t.name.to_string(),
            description: t.description.to_string(),
            run_hint: t.run_hint.to_string(),
            files: t.files.iter().map(|f| f.path.to_string()).collect(),
        })
        .collect()
}

fn valid_folder(raw: &str) -> Result<String, String> {
    let name = raw.trim();
    if name.is_empty() || name.chars().count() > 64 {
        return Err("Give the project folder a name between 1 and 64 characters.".into());
    }
    if name.starts_with('.')
        || name.contains('/')
        || name.contains('\\')
        || name.contains(':')
        || name.contains("..")
        || name
            .chars()
            .any(|c| c.is_control() || "<>\"|?*".contains(c))
    {
        return Err(
            "Use only letters, numbers, spaces, dashes and underscores in the folder name.".into(),
        );
    }
    if name.ends_with('.') || name.ends_with(' ') {
        return Err("The project folder name cannot end with a dot or space.".into());
    }
    let reserved = [
        "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8",
        "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
    ];
    if reserved.contains(&name.to_ascii_lowercase().as_str()) {
        return Err("That folder name is reserved by Windows. Choose another name.".into());
    }
    Ok(name.to_string())
}

fn write_template(
    root: &Path,
    template_id: &str,
    folder: &str,
) -> Result<ProjectCreateResult, String> {
    let def = TEMPLATES
        .iter()
        .find(|t| t.id == template_id)
        .ok_or("Unknown project template.")?;
    let folder = valid_folder(folder)?;
    let project_dir = root.join(&folder);
    if project_dir.exists() {
        return Err(format!(
            "A folder named \"{folder}\" already exists here. Choose a different project name."
        ));
    }
    std::fs::create_dir_all(&project_dir)
        .map_err(|e| format!("Could not create the project folder: {e}"))?;
    let mut files = Vec::new();
    let result: Result<(), String> = (|| {
        for file in def.files {
            let target = project_dir.join(file.path);
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            std::fs::write(&target, file.content)
                .map_err(|e| format!("Could not write {}: {e}", file.path))?;
            files.push(format!("$folder/{}", file.path));
        }
        Ok(())
    })();
    if let Err(e) = result {
        let _ = std::fs::remove_dir_all(&project_dir);
        return Err(e);
    }
    Ok(ProjectCreateResult {
        path: project_dir.display().to_string(),
        folder: folder.clone(),
        files,
        message: format!(
            "Created {folder} from the {} template ({} files). It syncs to ~/AnyOS/Projects/{folder} inside Linux.",
            def.name,
            def.files.len()
        ),
    })
}

/// Create a starter project in a running or stopped machine's shared folder.
/// The shared folder is just a Windows folder, so this works even before the
/// machine boots and appears inside Linux on the next sync.
#[tauri::command]
pub fn create_vm_project(
    vm_id: String,
    template_id: String,
    folder_name: String,
) -> Result<ProjectCreateResult, String> {
    let rec = store::load(&vm_id).map_err(|e| e.to_string())?;
    let root: PathBuf = rec.share_dir().join("Projects");
    std::fs::create_dir_all(&root).map_err(|e| e.to_string())?;
    let result = write_template(&root, &template_id, &folder_name)?;
    crate::agent::nudge_sync(&vm_id);
    audit::record(
        "project.template",
        &format!(
            "Created {} project {} in {}",
            template_id, result.folder, rec.name
        ),
    );
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn templates_are_well_formed_and_json_files_parse() {
        assert_eq!(TEMPLATES.len(), 6);
        for t in TEMPLATES {
            assert!(!t.id.is_empty() && !t.name.is_empty() && !t.files.is_empty());
            for f in t.files {
                assert!(!f.path.starts_with('/') && !f.path.contains(".."));
                if f.path.ends_with(".json") || f.path.ends_with(".ipynb") {
                    serde_json::from_str::<serde_json::Value>(f.content)
                        .unwrap_or_else(|e| panic!("{}/{} invalid JSON: {e}", t.id, f.path));
                }
            }
        }
    }

    #[test]
    fn write_template_refuses_overwrite_and_creates_files() {
        let root =
            std::env::temp_dir().join(format!("anyos-tpl-test-{}", uuid::Uuid::new_v4().simple()));
        std::fs::create_dir_all(&root).unwrap();
        let res = write_template(&root, "python-fastapi", "my api").unwrap();
        assert!(res.files.iter().any(|f| f.ends_with("app/main.py")));
        assert!(root.join("my api").join("requirements.txt").is_file());
        assert!(write_template(&root, "python-fastapi", "my api").is_err());
        assert!(write_template(&root, "data-notebook", "../escape").is_err());
        assert!(write_template(&root, "data-notebook", "con").is_err());
        assert!(write_template(&root, "unknown", "x").is_err());
        let _ = std::fs::remove_dir_all(&root);
    }
}
