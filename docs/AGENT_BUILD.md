# AnyOS Build — a local Linux build worker for coding agents

AnyOS Build turns the AnyOS already installed on a Windows PC into an on-demand
Linux build environment for coding agents. No GitHub Actions minutes, no second
Linux download, no YAML pipeline and no "works on my machine" setup work: the
agent calls a tool, AnyOS syncs the project, builds it inside Linux and returns
the artifacts.

## How it works

- **One dedicated headless VM.** `anyos-build` creates a machine named
  **AnyOS Builder** from the Workbench base image with a copy-on-write overlay.
  It is separate from the person's desktop machines, is not auto-paused when the
  AnyOS window is minimised or closed, and is shown in the Library like any
  other machine.
- **No second Linux.** The builder reuses the Workbench image already installed
  under `%LOCALAPPDATA%\AnyOS\images`. If the person chose another distro during
  first-run setup, the first `anyos-build` call downloads Workbench once
  (SHA-256 verified) and reuses it for every later build and by the desktop app.
- **Source over SSH, not a shared-folder mirror.** The project is streamed with
  Windows' built-in `tar` over SSH into `~/anyos-builds/<project>/work` inside
  Linux. `.git`, `node_modules`, `target`, `dist`, `.venv`, `venv`,
  `__pycache__`, `.pytest_cache`, `.cache`, `.anyos-build`, `.DS_Store`,
  `Thumbs.db` and `*.pyc` are excluded by default; add project-specific names
  to `.anyosignore`.
- **Caches stay in Linux.** `target/` and `.venv` are symlinked into a
  per-project persistent cache inside the VM, so warm builds are incremental.
  Each sync replaces the source tree, so deleted files never linger.
- **Real exit codes and logs.** Steps run with `set -euo pipefail` under a
  remote `timeout`; output is streamed, saved to a log file and returned as a
  tail for tools.
- **One build at a time by default.** A PID-aware lock in
  `%LOCALAPPDATA%\AnyOS\builds\builder.lock` queues concurrent callers and
  cleans itself up if a caller dies.
- **Artifacts.** Files matched by the recipe are copied back to
  `<project>/dist/linux`, with a SHA-256 for each file and a
  `anyos-artifacts.json` manifest.

## Build and install the helper

```powershell
cd D:\games\anyos
cargo build --manifest-path src-tauri/Cargo.toml --release --bin anyos-build
New-Item -ItemType Directory -Force "$env:LOCALAPPDATA\AnyOS\bin" | Out-Null
Copy-Item src-tauri\target\release\anyos-build.exe "$env:LOCALAPPDATA\AnyOS\bin\anyos-build.exe"
```

Add `%LOCALAPPDATA%\AnyOS\bin` to `PATH` if you want to type `anyos-build`
directly. It can also be invoked from a source checkout as
`cargo run --manifest-path src-tauri/Cargo.toml --bin anyos-build -- <args>`.

## CLI

```text
anyos-build env status [--json]
anyos-build env ensure [--wait SECS] [--json]
anyos-build env stop [--wait SECS] [--json]
anyos-build env reset [--wait SECS] [--json]
anyos-build build [--project DIR] [--recipe NAME] [--release|--debug]
                  [--timeout SECS] [--wait SECS] [--json]
anyos-build exec [--project DIR] [--timeout SECS] [--wait SECS] [--json]
                 -- <command...>
anyos-build mcp
anyos-build version
```

Examples:

```powershell
# Start (or create) the headless builder
anyos-build env ensure

# Build the current project with auto-detection
anyos-build build --project C:\work\my-rust-app

# Structured result for scripts and agents (logs go to stderr)
anyos-build build --project C:\work\my-rust-app --json > result.json

# Run an arbitrary command inside the synced Linux project
anyos-build exec --project C:\work\my-rust-app -- "cargo test -- --nocapture"

# Stop the builder; files and caches stay on its disk
anyos-build env stop

# Reset the builder disk to a clean copy-on-write overlay
anyos-build env reset
```

With `--json`, build logs go to stderr and the final `BuildResult` JSON goes to
stdout. Without it, logs stream live and a short summary is printed at the end.
The process exits with the build's real exit code (1 for setup/config errors,
2 for usage errors).

## MCP server for agents

`anyos-build mcp` is a stdio MCP server (newline-delimited JSON-RPC 2.0). It
exposes:

| Tool | What it does |
|---|---|
| `anyos_env_status` | Workbench availability, builder state, active job |
| `anyos_env_ensure` | Starts the builder (creates it or downloads Workbench once if needed) |
| `anyos_env_stop` | Stops the builder after the active job (or `wait_seconds`) |
| `anyos_build` | Syncs + builds a project, returns `BuildResult` with artifacts and hashes |
| `anyos_exec` | Syncs + runs an arbitrary command in the project workspace |

Example client configuration (path and shape depend on your agent client;
this is the OpenCode local MCP form):

```json
{
  "mcp": {
    "anyos-build": {
      "type": "local",
      "command": ["C:\\Users\\<you>\\AppData\\Local\\AnyOS\\bin\\anyos-build.exe", "mcp"],
      "enabled": true
    }
  }
}
```

`anyos_build` arguments:

- `project_dir` (required) — absolute path (or path relative to the server's
  working directory) of the project folder.
- `recipe` — `auto` (default), `rust`, `node`, `go`, `python`, `file`, or a
  named custom recipe.
- `release` — default `true` for auto-detected recipes.
- `timeout_secs` — overrides the recipe timeout (default 1800).
- `wait_seconds` — how long to queue behind another build (default 1800).

`anyos_exec` arguments: `project_dir`, `command`, `timeout_secs` (default 900),
`wait_seconds`.

Tool failures use MCP's `isError: true` result with a `structuredContent`
object carrying the error (or the failed `BuildResult`), so an agent can read
the exit code, log tail and next step without parsing prose.

## Recipes

### Auto-detection

With no `anyos.build.yaml`, `anyos-build build` detects:

| Project | Detection | Default steps | Default artifacts |
|---|---|---|---|
| Rust | `Cargo.toml` | `cargo build [--release]` | `target/<profile>/<package>`, `*.so`, `*.a` |
| Node | `package.json` | `npm ci` (or `npm install`), `npm run build` if present | `dist/**` (only if a build script exists) |
| Go | `go.mod` | `go build -trimpath -o build/<folder> .` | `build/*` |
| Python | `pyproject.toml` or `setup.py` | create `.venv`, install `build`, `python -m build` | `dist/*` |

Rust auto builds apt-install `build-essential`, `pkg-config`, `rustc`, `cargo`
and `ca-certificates` once, then skip the install on later builds. Node, Go and
Python install their missing toolchain packages the same way. Packages already
present in Workbench are left alone.

### Custom recipe: `anyos.build.yaml`

```yaml
version: 1
name: my-tauri-app
description: Tauri desktop app as AppImage + deb
target: linux-x86_64
packages:
  - libwebkit2gtk-4.1-dev
  - libgtk-3-dev
  - libayatana-appindicator3-dev
  - librsvg2-dev
  - patchelf
steps:
  - npm ci --no-audit --no-fund
  - npm run tauri build -- --bundles appimage,deb
artifacts:
  - target/release/bundle/appimage/*.AppImage
  - target/release/bundle/deb/*.deb
env:
  NODE_ENV: production
timeout_secs: 1800
```

Fields:

- `packages` — Debian package names installed once with `apt-get` when missing.
  Only letters, digits, `+`, `.`, `-` and `_` are accepted.
- `steps` — one shell line per step; they run in order in the project workspace.
- `artifacts` — relative paths or globs (`*`, `**`, `?`, `[...]`), no absolute
  paths, no `..`, no whitespace or shell metacharacters. A build that succeeds
  with no matching artifacts is still `ok: true` and adds a warning.
- `env` — extra environment variables for the steps. `ANYOS_BUILD=1`,
  `ANYOS_RELEASE=0|1` and `CARGO_TERM_COLOR=never` are always set.
- `timeout_secs` — 10 to 86400; the CLI `--timeout` flag wins.

Auto-detected recipes can be forced with `--recipe rust|node|go|python`.
`--recipe file` forces `anyos.build.yaml`. A recipe file always wins over
auto-detection when present.

## Outputs

- **Artifacts:** `<project>\dist\linux\<relative path>` plus
  `<project>\dist\linux\anyos-artifacts.json`.
- **Job logs:** `%LOCALAPPDATA%\AnyOS\builds\logs\<job-id>.log`.
- **Job results:** `%LOCALAPPDATA%\AnyOS\builds\results\<job-id>.json` and
  `last.json`.
- **In-VM project:** `~/anyos-builds/<folder>-<path-hash>/work` and `cache/`.
  The builder owns this area; it is not the person's shared folder.

## Security model

- SSH keys, QEMU and the guest stay loopback-only; the builder is created with
  the same per-machine key, cloud-init seed and isolated qcow2 overlay as any
  other AnyOS machine.
- The builder has no access to the host home directory. Only project files
  stream in; only declared artifacts stream out.
- Host environment variables and SSH agents are not forwarded. Secrets in the
  project folder are uploaded with the source, so keep `.env` files out of the
  project or list them in `.anyosignore`.
- Artifact paths are validated before extraction; `..`, absolute paths and
  backslashes are rejected, and extraction happens under
  `<project>/dist/linux`.
- The MCP server runs as the current user over stdio and adds no network
  listener. Any process that can spawn it already has the user's privileges;
  do not expose it through a remote shell.

## Honest limits

- Native builds target **Linux x86_64**. ARM64 Linux needs a recipe with
  cross-toolchains (for example `gcc-aarch64-linux-gnu` and
  `rustup target add aarch64-unknown-linux-gnu`) or emulation; it is not a
  built-in target yet.
- **macOS cannot be built or signed** from a Linux builder. Windows targets
  need a recipe with mingw-w64 or Wine; that is not built in.
- GUI applications that need a display during build or tests should use
  `xvfb-run` in a recipe; the builder itself is headless.
- Tauri, Electron, AppImage, deb/rpm and similar desktop packaging need their
  system packages declared in `anyos.build.yaml`. Auto-detection builds the
  project's language artifacts, not a desktop installer.
- One builder runs one job at a time by default. The queue is fair by arrival
  and survives a crashed caller via PID-aware stale-lock cleanup.
- There is no separate cancel tool yet: use a shorter `timeout_secs` to bound a
  job. `anyos-build env stop --wait N` waits up to N seconds for the active job
  to finish before stopping; it never kills a running job.
- Local builds require the PC to be on and awake. The AnyOS window can be
  closed or minimised; the builder is exempt from the desktop app's auto-pause
  and `suspend_all`.
- Workbench is downloaded on first build only if it is not already installed.
  On a slow connection that first call can take a few minutes.

## Verified locally (2027-01-01)

- Fresh data dir (`ANYOS_DATA_DIR` + `ANYOS_BOOTSTRAP_MANIFEST`): setup showed
  the distro picker, downloaded the 84.2 MB engine plus Debian 13 Trixie
  (326 MB) only, skipped the 1.8 GB Workbench, created the Debian machine with
  4 GB / 4 vCPU / 40 GB and booted it from the Ready screen.
- Stale pinned SHA-512 for Debian's rolling cloud image was updated to the
  vendor's current value; image downloads now also consult `SHA512SUMS` next to
  the URL when a pinned SHA-512 moves.
- On-demand Workbench install from a distro-only data dir: 1.84 GB downloaded,
  SHA-256 verified, builder created and SSH-ready, then stopped.
- Rust auto recipe: first build (including one-time apt install of rustc, cargo,
  build-essential and pkg-config) 12.1 s; warm build 0.8 s; ELF 64-bit artifact
  ran inside the builder and printed `Hello from AnyOS Build on linux!`.
- Custom YAML recipe (`gcc` + `hello.c`): built in 0.7 s, artifact collected.
- `exec` preserved exit code 7 and exit code 3 through CLI and MCP.
- Two concurrent `exec` calls queued correctly (second logged the wait).
- MCP stdio test: initialize, tools/list, env status, exec, build, failure
  result and unknown-tool error all passed.
- `cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`
  and `npm run build` pass (100 Rust tests).
