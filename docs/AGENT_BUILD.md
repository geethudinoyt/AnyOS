# AnyOS Build - a local Linux build worker for coding agents

AnyOS Build turns the AnyOS already installed on a Windows PC into an on-demand
Linux build environment for coding agents. No GitHub Actions minutes, no second
Linux download, no YAML pipeline and no "works on my machine" setup work: the
agent calls a tool, AnyOS syncs the project, builds it inside Linux and returns
the artifacts.

## How it works

- **Engine first, Library second.** First-run setup only installs the small
  AnyOS engine (about 84 MB) and then opens the Library. Choosing (and
  downloading) a Linux happens in the Library's **Choose the Linux you want**
  picker; Workbench is never downloaded silently.
- **One dedicated headless VM.** `anyos-build` creates a machine named
  **AnyOS Builder** from the Workbench base image with a copy-on-write overlay.
  It is separate from the person's desktop machines, is not auto-paused when the
  AnyOS window is minimised or closed, and is hidden from the Library's machine
  list (the Library header shows a small "AI build worker running" note while
  it is active).
- **No second Linux.** The builder reuses the Workbench image already installed
  under `%LOCALAPPDATA%\AnyOS\images`. If the person has not installed Workbench
  yet, the first `anyos-build` call downloads it once (SHA-256 verified) and
  reuses it for every later build and by the desktop app.
- **Source over SSH, not a shared-folder mirror.** The project is streamed with
  Windows' built-in `tar` over SSH into `~/anyos-builds/<project>/work` inside
  Linux. `.git`, `node_modules`, `target`, `dist`, `.venv`, `venv`,
  `__pycache__`, `.pytest_cache`, `.cache`, `.anyos-build`, `.DS_Store`,
  `Thumbs.db` and `*.pyc` are excluded by default; add project-specific names
  to `.anyosignore`.
- **Caches stay in Linux.** Each sync replaces the source tree so deleted files
  never linger. Cargo's `target/` is a symlink into a per-project cache inside
  the VM (`cache/cargo-target`), so warm Rust builds are incremental. The Python
  auto recipe keeps its virtualenv in `cache/venv` and links it into the fresh
  work tree after creation. npm, Go and pip caches live in the Linux home
  directory.
- **Real exit codes and logs.** Steps run with `set -euo pipefail` under a
  remote `timeout`; output is streamed, saved to a log file and returned as a
  tail for tools.
- **One build at a time by default.** A PID-aware lock in
  `%LOCALAPPDATA%\AnyOS\builds\builder.lock` queues concurrent callers and
  cleans itself up if a caller dies.
- **Artifacts.** Files matched by the recipe are copied back to
  `<project>/dist/linux`, with a SHA-256 for each file and a
  `anyos-artifacts.json` manifest.

## Build, install and connect in one command

```powershell
cd D:\games\anyos
cargo build --manifest-path src-tauri/Cargo.toml --release --bin anyos-build

# Installs the helper into %LOCALAPPDATA%\AnyOS\bin, detects installed agents,
# backs up their config and adds the AnyOS Build MCP server.
.\src-tauri\target\release\anyos-build.exe connect --write
```

`connect` is safe to run repeatedly: already-connected agents are left alone,
updated helper paths replace the old entry, and every modified config gets a
timestamped `.bak-anyos-<stamp>` backup next to it. If an agent is currently
running `anyos-build.exe mcp` on Windows, the updater renames the running copy
aside and puts the new helper in place, so a live agent session never blocks an
update and never breaks.

Helper path: `%LOCALAPPDATA%\AnyOS\bin\anyos-build.exe`.

## Connect any AI agent

### One command

```powershell
anyos-build connect                       # show what is detected / already connected
anyos-build connect --write               # connect every detected agent
anyos-build connect --client antigravity --write   # connect one client explicitly
anyos-build connect --client generic      # copy-paste snippets for any MCP client
anyos-build doctor                        # engine, WHPX, Workbench, helper, builder, last build
```

Supported clients and where `connect` writes:

| Client id | Client | Config file |
|---|---|---|
| `opencode` | OpenCode | `~/.config/opencode/opencode.json` (uses existing `mcp.servers` shape or `mcp` directly) |
| `antigravity` | Google Antigravity (app, IDE and CLI share this) | `~/.gemini/config/mcp_config.json` |
| `gemini` | Gemini CLI | `~/.gemini/settings.json` |
| `claude` | Claude Code | `~/.claude.json` |
| `claude-desktop` | Claude Desktop | `%APPDATA%\Claude\claude_desktop_config.json` |
| `cursor` | Cursor | `~/.cursor/mcp.json` |
| `vscode` | VS Code (user profile) | `%APPDATA%\Code\User\mcp.json` |
| `windsurf` | Windsurf | `~/.codeium/windsurf/mcp_config.json` |
| `codex` | Codex CLI | `~/.codex/config.toml` (`[mcp_servers.anyos-build]`) |
| `generic` | Anything else | prints the standard JSON / TOML snippets |

All entries run `"<helper>" mcp`. The JSON clients use their native shape
(`mcpServers`, OpenCode `mcp`, or VS Code `servers`); Antigravity uses
`mcpServers`. UTF-8 BOMs in existing configs are handled, and discovery is
conservative: a client is only auto-configured when its config file or install
marker exists.

If a config is JSONC (comments), `connect` prints the snippet instead of
rewriting it. Shell-only agents without MCP can call the helper directly; see
`--client generic` output.

### Manual MCP configuration

Standard local stdio shape used by Claude, Cursor, Antigravity, Windsurf and
Gemini CLI:

```json
{
  "mcpServers": {
    "anyos-build": {
      "command": "C:\\Users\\<you>\\AppData\\Local\\AnyOS\\bin\\anyos-build.exe",
      "args": ["mcp"]
    }
  }
}
```

OpenCode:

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

VS Code uses `"servers": { "anyos-build": { "type": "stdio", "command": "...", "args": ["mcp"] } }`.
Codex CLI uses:

```toml
[mcp_servers.anyos-build]
command = 'C:\Users\<you>\AppData\Local\AnyOS\bin\anyos-build.exe'
args = ["mcp"]
```

Restart or reload the agent after adding the server. The first call starts the
AnyOS Builder automatically.

## MCP server

`anyos-build mcp` is a stdio MCP server (newline-delimited JSON-RPC 2.0) with
tool annotations (`readOnlyHint`, `destructiveHint`, `idempotentHint`,
`openWorldHint`) and structured results:

| Tool | What it does |
|---|---|
| `anyos_env_status` | Workbench availability, builder state, resources, active job |
| `anyos_env_ensure` | Starts the builder (creates it or downloads Workbench once if needed) |
| `anyos_env_stop` | Stops the builder after the active job (or `wait_seconds`) |
| `anyos_env_reset` | Destructive: resets the builder disk (clears build caches/packages inside the builder only) |
| `anyos_build` | Syncs + builds a project, returns `BuildResult` with artifacts and hashes |
| `anyos_exec` | Syncs + runs an arbitrary command in the project workspace |

`anyos_build` arguments:

- `project_dir` (required) - absolute path (or path relative to the server's
  working directory) of the project folder.
- `recipe` - `auto` (default), `rust`, `node`, `go`, `python`, `file`, or a
  named custom recipe.
- `release` - default `true` for auto-detected recipes.
- `timeout_secs` - overrides the recipe timeout (default 1800).
- `wait_seconds` - how long to queue behind another build (default 1800).

`anyos_exec` arguments: `project_dir`, `command`, `timeout_secs` (default 900),
`wait_seconds`.

Tool failures use MCP's `isError: true` result with a `structuredContent`
object carrying the error or the failed `BuildResult`, plus a short tail of the
last output, so an agent can read the exit code, output and log path without
parsing prose. Successful `anyos_exec` results include the command's output
tail; successful `anyos_build` results list artifact paths, sizes and SHA-256
hashes.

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
anyos-build connect [--client auto|all|opencode|antigravity|gemini|claude|
                     claude-desktop|cursor|vscode|windsurf|codex|generic]
                    [--write] [--json]
anyos-build install [--json]
anyos-build doctor [--json]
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

## Recipes

### Auto-detection

With no `anyos.build.yaml`, `anyos-build build` detects:

| Project | Detection | Default steps | Default artifacts |
|---|---|---|---|
| Rust | `Cargo.toml` | `cargo build [--release]` | `target/<profile>/<package>`, `*.so`, `*.a` |
| Node | `package.json` | `npm ci` (or `npm install`), `npm run build` if present | `dist/**` (only if a build script exists) |
| Go | `go.mod` | `go build -trimpath -o build/<folder> .` | `build/*` |
| Python | `pyproject.toml` or `setup.py` | reuse/create cached venv, install `build`, `python -m build` | `dist/*` |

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

- `version` - optional schema version; when present it must be `1`. Unknown
  fields are rejected with a clear error (a typo such as `artifact:` instead of
  `artifacts:` fails loudly instead of silently producing no artifacts).
- `name`, `description`, `target` - optional labels for the result and docs.
- `packages` - Debian package names installed once with `apt-get` when missing.
  Only letters, digits, `+`, `.`, `-` and `_` are accepted.
- `steps` - one shell line per step; they run in order in the project workspace.
- `artifacts` - relative paths or globs (`*`, `**`, `?`, `[...]`), no absolute
  paths, no `..`, no whitespace or shell metacharacters. A build that succeeds
  with no matching artifacts is still `ok: true` and adds a warning.
- `env` - extra environment variables for the steps. `ANYOS_BUILD=1`,
  `ANYOS_RELEASE=0|1`, `BASE` (the project's folder inside the builder) and
  `CARGO_TERM_COLOR=never` are always set.
- `timeout_secs` - 10 to 86400; the CLI `--timeout` flag wins.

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
- `connect` only writes an MCP server entry (command + `mcp` argument). It never
  prints or copies API keys, tokens or other entries from the agent configs.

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
- Debian's apt `rustc`/`cargo` is 1.85; projects that need a newer Rust should
  install upstream Rust in a recipe. The Node auto recipe uses the distro's
  Node/npm and runs `npm run build`; it does not build Electron installers.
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
- Config file locations can change between agent releases. `connect --client
  generic` always prints snippets, and `connect --json` includes the resolved
  paths and snippets.

## Verified locally (2027-01-01)

- **Fresh engine-only setup:** empty data dir -> SetupScreen downloaded only the
  84.2 MB engine -> auto-opened the Library -> "Choose the Linux you want" grid
  of 10 options.
- **Library distro flow:** selected Debian 13 Trixie in the Library, machine
  size Balanced (4 GB / 4 vCPU / 40 GB) -> downloaded only Debian's 326 MB image
  with a progress bar -> created the VM -> Library showed the Debian card with
  Start. `setup-choice.json` recorded `mode: distro`.
- **Library Workbench flow:** with Workbench already installed and no VMs,
  selecting AnyOS Workbench offered "Create Workbench machine", created
  "My Linux PC" (8 GB / 8 vCPU / 64 GB) and saved `mode: workbench`.
- **Library Workbench download flow:** with only the engine installed, selecting
  AnyOS Workbench showed inline progress, downloaded the 1.8 GB image, verified
  it, created "My Linux PC" and saved `mode: workbench`; the card appeared in
  the Library with Start.
- **On-demand Workbench install** from a Workbench-less data dir: 1.84 GB
  downloaded, SHA-256 verified, builder created and SSH-ready, then stopped.
- **Rust auto recipe:** first build (including one-time apt install of rustc,
  cargo, build-essential and pkg-config) 12.1 s; warm build 0.8 s; ELF 64-bit
  artifact ran inside the builder and printed `Hello from AnyOS Build on linux!`.
- **Node auto recipe:** `npm install`, `npm run build`, artifact copied; the
  generated JS ran with Node inside the builder.
- **Go auto recipe:** `go build` produced an ELF that ran inside the builder
  (`hello from Go build on linux/amd64`).
- **Python auto recipe:** cached venv + `python -m build` produced both a wheel
  and an sdist in 4.6 s.
- **Custom YAML recipe:** `gcc` + `hello.c` built in 0.7 s, artifact collected.
- **`exec`:** exit codes 7 (CLI) and 3/1 (MCP) propagated; output tail returned.
- **Concurrency:** two simultaneous `exec` calls queued correctly (the second
  logged the wait).
- **Agent connection:** `anyos-build connect --write` configured OpenCode,
  Google Antigravity (`~/.gemini/config/mcp_config.json`) and VS Code on this
  PC; a second run reported "Already connected". The existing OpenCode config
  was verified to be identical after removing just the added
  `mcp.servers.anyos-build` entry, with a timestamped backup beside it. The new
  MCP server was loaded live by OpenCode, and `anyos_env_status` plus
  `anyos_exec` calls succeeded through it.
- **Catalog checksum audit:** all pinned SHA-256/SHA-512 values that have a
  vendor sums file (Ubuntu 24.04, Ubuntu 26.04, Debian 13, AlmaLinux 9, Ubuntu
  Desktop 24.04, Linux Mint 22, plus direct vendor checks for Alpine 3.23,
  Rocky 9 and Fedora 45) match the vendor's current published checksums. The
  rolling-image fallback now also parses BSD `SHA256 (file) = hash` files
  (Rocky/Fedora), reads bare-hash sidecars such as `<image>.sha512` (Alpine),
  and discovers versioned `*-CHECKSUM` files from a mirror's directory listing;
  a network-gated test (`--ignored`) verifies all three live.
- **Piped capture (agent harnesses):** from a stopped builder, Python
  `subprocess.run([..., "build", "--json"], capture_output=True)` returned exit
  code 0 in 16.6 s with valid JSON instead of hanging. Starting QEMU previously
  let it inherit the caller's stdout/stderr pipes on Windows, so a capturing
  harness never saw EOF; the builder now launches the engine with
  `bInheritHandles = FALSE` through a hidden wrapper.
- **Dependency and build audit (v0.9.0):** `zip` upgraded 2.6.1 -> 9.9.0
  (fixes GHSA-m665-v7pm-7grj, GHSA-q7v9-x93c-xqv3 and GHSA-8hxf-qr8p-62x4);
  `serde_json` 1.0.157, `serde` 1.0.230, `zbus` 5.19.3, `zvariant` 5.15.2 and
  `field-offset` 0.3.8 lock updates; deprecated `serde_yaml` replaced with the
  maintained pure-Rust `serde-saphyr` 3.2.0. In the polish round the remaining
  `tauri-plugin-single-instance` dependency was replaced by an internal
  single-instance guard (`src-tauri/src/single_instance.rs`: named mutex plus
  window focus on Windows, lock file elsewhere), removing `zbus`,
  `zbus_names`, `zvariant` and `zvariant_derive` from `Cargo.lock`. Direct date
  handling moved from `chrono` to the maintained `time` 0.3 crate and `fatfs`
  now disables its unused default `chrono` feature. `cargo audit` reports 0
  vulnerabilities and 0 unignored warnings; `.cargo/audit.toml` documents the
  single ignored advisory (`RUSTSEC-2026-0543`) because `chrono` remains in
  `Cargo.lock` only as an unactivated optional dependency of Tauri's
  `serde_with` (`cargo tree -e features -i chrono` is empty). Declared
  `rust-version` corrected to 1.94 to match the dependency MSRV.
- **Frontend stack and startup (v0.9.0):** React 19.3.1, Vite 8.4.6
  (Rolldown/Oxc), TypeScript 7.1.2, `@vitejs/plugin-react` 6.4.0,
  framer-motion 15.1.0, lucide-react 1.98.0, Tauri CLI 2.13.1, zustand 5.1.1.
  The TS 7 config uses relative `paths` (removed `baseUrl`) and the Vite 8
  config uses `import.meta.dirname` and Oxc minification. `npm audit` reports
  0 vulnerabilities. Screens, `CreateModal`, the Library dialogs, Terminal
  (xterm) and Display (noVNC) are lazy-loaded: the initial JS bundle dropped
  from 1,164.89 kB (324.53 kB gzip) to 278.86 kB (86.61 kB gzip), with Terminal
  at 353.48 kB (90.09 kB gzip) and Display at 202.66 kB (61.88 kB gzip) fetched
  on demand; the >500 kB chunk warning is gone.
- **UI polish and live checks (v0.9.0):** Settings account fields are a real
  form, clearing the Chromium "Password field is not contained in a form"
  warning; native controls use `color-scheme: dark`. Escape now closes Backups,
  Tune, Ports, Add a distro, New virtual machine, What's New, the role picker
  and reset confirmation; the command palette uses combobox/listbox ARIA with
  `aria-activedescendant` and restores focus on close. A renderer error boundary
  shows error details, Copy and Reload instead of a blank window (exercised live
  while developing). Playwright over WebView2 CDP verified every main screen at
  1708x1068 and 900x560 (no horizontal overflow), all dialogs opening and
  closing with Escape, and a full VM run: Start -> desktop (noVNC) -> role
  picker skipped with Escape -> Terminal (xterm) -> Stop, with zero console
  errors. A second AnyOS launch exited with code 0 in 0.6 s, focused the first
  window and left exactly one process.
- **v0.10.0 feature batch (15 roadmap items, 2027-01-01):** contextual Help
  buttons on every main screen opening highlighted Learn sections (#6);
  first-run four-step PC check wizard with live RAM/CPU/disk values and the
  recommended machine size (#8); offline Find a Linux alternative search with
  22 Windows apps/aliases and Show in Apps actions (#23); one-click Flatpak +
  Flathub setup from Apps (`flatpak_status` / `setup_flatpak`; live on
  Workbench: Flatpak 1.16.6 + flathub remote, UI ready state) (#30); Starter
  essentials pack installed and marked on Workbench (#32); post-install Open
  app toast action (`launch_app`; live with Meld: toast reported opening and
  `pgrep` found `/usr/bin/meld`) (#35); Distro Family/Desktop/Difficulty/
  Purpose/Sort filters with result counts (#37); Best for beginners badges
  (#38) and five per-distro compatibility pills (#39); Add a distro URL
  auto-detection filling Ubuntu 24.04.2, Debian and Live desktop suggestions
  (#40); in-app Release notes & update history viewer for app and content
  releases (#109); update signing key panel showing Minisign Ed25519 key ID
  `AD8CB2CB55CC8F1D` from `tauri.conf.json` (`update_signing_info`, unit
  tested) (#119); guest port auto-preview toast with Open preview (live:
  `python3 -m http.server 8000` detected, tcp 8000 -> 8000 forward added,
  `http://127.0.0.1:8000` returned 200) (#132); interactive Learn first-hour
  checkable steps with progress bar and badge (#144); Terminal Explain
  selection and automatic Explain action on every error toast prefilling
  offline Linux Coach (#145). Roadmap checklist now 80 done / 11 partial /
  59 planned of 150.
- **v0.11.0 roadmap batch (9 items):** guided shared-folder demo in Learn
  (`share_demo_push` / `share_demo_pull`; live: `hello-from-windows.txt`
  arrived in guest `~/AnyOS`, `hello-from-linux.txt` collected to the host
  share folder) (#11); Did-you-know tips in Splash, PageLoading, Setup progress
  and Catalog empty state (#14); Pack Update (`update_pack`, verified live on
  Starter essentials) (#18); Pack removal modal Keep shared dependencies vs
  Deep clean (`uninstall_pack` deep_clean; live keep path + reinstall, both
  scripts unit tested) (#20); hardware-aware Pack recommendations using host
  RAM/CPU/disk (live: "Good fit for this 32-thread / 32 GB PC") (#26);
  Library app shortcuts for installed GUI apps (live: Meld shortcut launched
  `/usr/bin/meld` and opened the display) (#27); offline Help Center with 12
  searchable guides in the sidebar/command palette (live search + article +
  Escape) (#106); Shell starter milestone from `terminal.command` on first
  submitted command (live: typed `echo` logged terminal.command and marked
  the milestone done) (#149); tailored What's New by machines/running state
  (live: Tailored to this PC banner + relevant items) (#150). Roadmap
  checklist now 89 done / 7 partial / 54 planned of 150.
- **v0.12.0 roadmap batch (5 items):** exact app install preview with apt
  download/disk sizes and free-space warnings (`preview_app_install` using
  `apt-get install --assume-no`; live on Workbench: Blender 89 MB download /
  390 MB disk / 51.9 GB free, already-installed VLC/GIMP say no download,
  missing Anki stops with a clear toast) (#29); App catalog refresh check
  (`check_app_catalog`; live on Debian 13: found `anki` missing from the
  repositories) (#34); plain-language "What does this mean?" glossary with 17
  terms and Why this matters, `?` buttons in Tune/Settings and palette entry
  (#5); local `update-history.json` for installed app and content updates
  shown in Release notes → This PC's update history (#101); explicit cached
  image reuse with `cached_images`, On this PC badges and Reuse cached flow
  (#42). Fixed a Packs space-warning MB/MB comparison bug and nested-dialog
  Escape handling. Roadmap checklist now 94 done / 4 partial / 52 planned of
  150.
- **Gates (v0.12.0):** 123 Rust tests (plus one network test under
  `--ignored`, passing), `cargo clippy --all-targets -- -D warnings`,
  `cargo fmt --check`, `npm run build`, catalog validation, guest helper
  compile, secret scan, `npm audit` and `cargo audit` all pass; release
  `anyos.exe`, `anyos-build.exe` and unsigned NSIS/MSI bundles were built
  locally.
- **v0.13.0 distro batch (#36 progress):** six more catalog entries with
  official URL/SHA-256 checks: openSUSE Tumbleweed GNOME Live, Fedora
  Workstation 45, Pop!_OS 24.04, CachyOS, Bazzite Stable and Kali Linux
  2026.4. Each image was reused from the verified cache and booted in the
  real debug app: openSUSE GNOME desktop + welcome tour, Pop!_OS 24.04
  COSMIC desktop + installer, CachyOS KDE Plasma + CachyOS Hello, Bazzite
  KDE Plasma + Bazzite Portal, Fedora Workstation 45 Anaconda installer
  (auto-install reached boot-loader setup) and Kali text installer language
  screen. Bazzite initially failed under SeaBIOS ("Could not read from CDROM
  (code 0003)"); added `firmware: "uefi"` catalog metadata, optional
  `CreateVmRequest.firmware` -> `VmRecord.firmware` and OVMF pflash boot
  (`share/edk2-x86_64-code.fd`) in `start_vm`, after which Bazzite reached
  its desktop ("UEFI: YES"). Catalog cards/details show a UEFI badge; New VM
  hints distinguish live desktop, installer ISO and UEFI live image. Added
  Gaming/Security purposes and Performance/Gaming/Security categories plus
  metadata, facts, docs links and media for the new distros. elementary OS
  remains open (no stable direct URL). Roadmap checklist now 94 done /
  5 partial / 51 planned of 150 (item #36 advanced to Partial, 7 of 8 named
  distros verified).
- **Gates (v0.13.0):** 124 Rust tests (plus the `--ignored` live vendor
  checksum test, passing), `cargo clippy --all-targets -- -D warnings`,
  `cargo fmt --check`, `npm ci`, `npm run build`, `npm audit` 0,
  `cargo audit` 0, online catalog validation 15/15 URLs OK, guest helper
  compile and secret scan (399 files) all pass; local unsigned NSIS/MSI
  bundles, `anyos-build.exe` and `anyos.exe` were built and recorded in
  `docs/release.md`.
- **v0.14.0 all-partials-complete batch (7 items: 5 partials + 2 planned):**
  completed #12 desktop tour (new `image/anyos-tour.py` + launcher, launched
  by `anyos-welcome --once`; four highlighted steps for Applications menu,
  Terminal, Files and Start Here; Finish/Skip stored in `tour.json`; live
  verified on Workbench), #36 with **Zorin OS 18.2 Core** (owner-approved
  replacement for elementary OS; official kernel.org mirror; live desktop +
  installer welcome verified; 8 of 8 distros verified), #44 hardware editor
  (Tune edits network adapter model Virtio/Intel e1000e and USB controller
  plus RAM/vCPU/disk/display; live verified xHCI removal and Intel 82574L NIC
  with SSH healthy), #97 content progress modal + snapshot/rollback
  (`bootstrap_rollback_info`, `bootstrap_rollback_content`; live verified with
  a real local Workbench 0.8.0 -> 0.14.0-test update and rollback), #100
  crash recovery (`crashed` detection, `crash_report`/`dismiss_crash`,
  CrashRecoveryModal with logs, Restart & reopen display and Dismiss; live
  verified by killing QEMU and recovering), #41 image library manager
  (`imagelib.rs`: list/verify/rename/delete/unused lock; live verified with
  checksum mismatch, rename, delete, real Alpine re-download, genuine Zorin
  SHA-256 verification and in-use lock), and #107 pre-download storage alert
  with one-click cleanup (debug fake free-space hook; live verified low-space
  alert, cleanup, still-needed message and continue-to-confirm happy path).
  Roadmap checklist is now 101 done / 0 partial / 49 planned of 150.

- **v0.15.0 tools-and-safety batch (9 planned items):** #3 role presets
  (Student/Developer/Creator/Tinkerer/Office starter files, SVG wallpaper
  applied on Xfce with fresh-channel and session-bus handling, recommended
  packs); #33/#148 setup recipes (save/apply installed packs+apps+role, URL
  fetch with https/localhost guard, 256 KB cap, BOM tolerance, preview and
  streamed apply); #43/#134 machine tools (`vmmgmt.rs`: rename, stopped clone
  with compressed standalone disk+seed+share, `.anyosvm` archive export/import,
  OVA OVF+VMDK export/import, shareable preset JSON read/create); #65 conflict
  resolver (recorded conflicts, side-by-side compare, keep both/Windows/Linux);
  #66 shared-folder trash/version history (both-side snapshots, restore,
  delete/clear, 200 entries / 2 GB cap); #131 six project templates written to
  Projects/; #139 localhost-only token-protected automation API (off by
  default, Host/Origin guards, health/status/vms/start/stop, token in
  automation.json outside exports). Also fixed sync-loop slot takeover with
  generations and shorter timeout so a paused machine's old loop cannot block
  the restarted machine. Verified live on Workbench (role wallpaper, FastAPI
  template py_compile, local HTTP recipe apply, conflict compare/actions,
  trash restore, automation HTTP 401/403/200/start/stop, rename/clone,
  2.4 GB archive/OVA export-import and boot, preset create). Roadmap
  checklist is now 110 done / 0 partial / 40 planned of 150.

- **v0.16.0 daily-care batch (7 planned items):** #7 resettable tutorial VM
  (`create_tutorial_vm`, tutorial/ephemeral flags, Student starters, Library
  Tutorial button + card Reset); #54 scheduled restore points + Tune
  pre-change "Save a restore point first?" prompt; #138 scheduled project and
  sanitized-config zip backups with retention/status/Run now; #68 guest
  screenshot watcher -> `~/AnyOS/Screenshots` -> `Pictures\AnyOS` with
  Controlled Folder Access PowerShell fallback; #121 per-machine `share_mode`
  permission review and sync enforcement; #129 VS Code/Cursor/Zed Remote-SSH
  detection, idempotent `~/.ssh/config` block, extension install and remote
  open; #143 offline deterministic action planner with numbered steps and
  confirm/run. Also added unit tests for planner parsing, due math, SSH config
  merge and screenshot export. Verified live on Workbench; roadmap checklist
  is now 117 done / 0 partial / 33 planned of 150.
