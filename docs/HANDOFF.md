# AnyOS handoff and current progress

This file is the **resume point** for every new session. Read it first after
`git fetch origin` and `git log -5 --oneline`. Permanent delivery rules live in
[AGENTS.md](../AGENTS.md).

Last updated: 2027-01-02 (v0.15.0: nine planned items - machine tools, role presets, setup recipes, sharing safety, project templates and local automation).

## Current state

- **Current release:** v0.15.0 - code at commit `a9b904f` on `main`; annotated
  tag `v0.15.0` points at that commit and the GitHub Release is **published**
  at <https://github.com/geethudinoyt/AnyOS/releases/tag/v0.15.0> (published
  2027-01-01T21:00:41Z, Release workflow `53196324813`). It ships nine Planned
  roadmap items and keeps **every prior Partial item complete**.
- **CI:** code run `53195592530` passed all three jobs on `main` at `a9b904f`
  (Rust tests/lints, Web build, Catalog/agent/secret checks). The docs-only
  release-record commit `d27c19e` also passed all three jobs in CI run
  `53199075476`. The final handoff-note commit on top only updates this file;
  confirm its latest CI on `main` with `gh run list --repo geethudinoyt/AnyOS`.
- **Roadmap:** **110 done / 0 partial / 40 planned** of 150 (`BUILD_LIST.md`,
  `docs/ROADMAP.md`).
- **Previous release:** v0.14.0 is published at
  <https://github.com/geethudinoyt/AnyOS/releases/tag/v0.14.0> (tag `v0.14.0`
  on commit `762629c`, Release workflow `53180677380`, published
  2027-01-01T18:50:34Z). v0.13.0 and earlier remain published too.
- **Next feature priorities (40 Planned):** strong candidates are #54 scheduled
  snapshots + pre-action restore prompts, #84 fast-start snapshot for Workbench,
  #127 CLI companion (`anyos vm start`, `anyos pack install`, `anyos doctor` -
  could share the new automation API), #129 VS Code/Remote-SSH shortcut,
  #138 scheduled backups, #142/#143 AI helper and natural-language planner,
  #146 curated project gallery, #147 community recommendations, #52 network
  mode picker, #47 USB passthrough.

## What shipped in v0.15.0

| # | Item | What shipped + live verification |
| --- | --- | --- |
| 3 | Role presets (Student, Developer, Creator, Tinkerer, Office) | `onboarding.rs` defines five presets with starter files, SVG `wallpaper.svg`, `role.json` (recommended packs) and legacy id mapping (`learn`/`study` -> student, `code`/`build` -> developer, `write` -> creator, `tinker` -> tinkerer). `apply_role_preset` writes files, saves the role, and applies the wallpaper on a running Xfce desktop via `xfconf-query` (finds the desktop session bus, uses XRandR monitor names, creates missing backdrop properties, reloads xfdesktop, matches host mtime/bytes). `RolePresets.tsx`/`RoleWelcomeModal.tsx` + Machine tools role tab; `Packs.tsx` shows `For <Role>` badges. Verified live: 5 presets; Developer applied; fresh backdrop channel reset then Student applied -> toast "Wallpaper applied on the desktop", `xfconf-query` showed workspace0-3 `last-image` = `/home/anyos/AnyOS/Starter/wallpaper.svg`; host/guest sizes matched (1291/1162) and no conflicts; Packs badges starter/containers/rust. Evidence `docs/media/v015-role-tools.jpg`, `v015-role-student.jpg`, `v015-role-packs.jpg`. |
| 33 | "My setup recipe" save/restore | `recipes.rs`: `export_setup_recipe` reads installed packs/apps/role from a running machine (no credentials); `apply_setup_recipe` previews and applies selected known packs/apps/role in a background thread with a streamed `RecipeEvent` log. Verified live: exported recipe contained `containers, starter` packs, `git, meld` apps, Developer role, no password/token; applied local HTTP recipe (containers + git + Developer role) in 3 steps with live log and guest markers. Evidence `docs/media/v015-recipe-applied.jpg`. |
| 43 | VM clone, rename, archive and export/import (`.qcow2`/`.ova`) | `vmmgmt.rs`: rename; clone stopped machine (compressed standalone qcow2 via qemu-img, seed + share copy, fresh ports/token/MAC/share folder); portable `.anyosvm` zip archive (flattened compressed disk + vm.json + manifest + seed); OVA export (OVF + streamOptimized VMDK + anyos-vm.json via bundled qemu-img + Windows tar); archive/OVA import as new stopped machine with fresh identity. UI: Machine tools -> rename/clone/export; Library -> Import with path input. Verified live: rename there/back, clone record with disk/seed/share, archive export 2.4 GB in 74.3 s + UI import 11.8 s (standalone zstd qcow2, no backing file), OVA export 2.4 GB in 216.5 s + UI import 64.4 s whose disk booted to LightDM/SSH in console log; test VMs deleted. |
| 65 | Conflict resolver UI with side-by-side compare and "keep both" | Sync records both-side edits in `conflicts.json`; `SharingTab.tsx` Resolve conflicts lists them, shows Windows/Linux pre blocks (or binary flag) with sizes, and offers Keep both / Keep Windows / Keep Linux (Linux replaces original and snapshots old Windows copy). Verified live: compare showed "windows edit" vs "linux edit"; Keep both kept both files synced; Keep Linux and Keep Windows verified on fresh conflicts with trash snapshot and guest convergence. Evidence `docs/media/v015-conflict-compare.jpg`. |
| 66 | Shared-folder trash/version history | Sync snapshots deleted and replaced files from both sides into per-machine `trash/` (kind edit/delete, source windows/linux, time, size; 200 entries / 2 GB cap, 200 MB per file); commands list/restore/delete/clear; Sharing -> Trash & versions UI. Verified live: host edit saved old version (`edit:windows:12`), host delete snapshotted/removed Linux copy (`delete:windows:12`), guest file gone, UI Restore recreated "version two" on Windows and synced into Linux; clear/cleanup works. Evidence `docs/media/v015-share-care.jpg`. |
| 131 | Project templates | `templates.rs`: six embedded templates (React + Vite, Python + FastAPI, Rust CLI, Go HTTP service, Embedded PlatformIO, Data notebook), safe folder names, no overwrite; `create_vm_project` writes to `<share>/Projects`; Machine tools -> Starter project UI. Verified live: UI listed 6 templates, created `live-fastapi` (6 files), synced to `~/AnyOS/Projects/live-fastapi`, `python3 -m py_compile` passed in Workbench. Evidence `docs/media/v015-project-template.jpg`. |
| 134 | Export/import VM configuration as JSON and shareable presets | `VMPreset` JSON (distro, RAM, CPU, disk, firmware, NIC, USB, perf mode, role, port forwards; no disk/password/token/MAC/path); export, read/preview, create from preset with fresh identity; Workbench and cached-cloud support. Verified live: preset export 435 B with no secrets; UI preview and Create machine from preset produced 8 GB / 8 vCPU / 64 GB Developer Workbench machine; deleted afterwards. Evidence `docs/media/v015-import-preset.jpg`. |
| 139 | Localhost-only token-protected automation API | `automation.rs`: off by default; Settings -> Automation card (enable, endpoint/token/example copy, rotate token, endpoints, recent calls); binds 127.0.0.1:38471 (fallback ephemeral); bearer token in `automation.json`; rejects bad/missing token 401 and non-localhost Host/browser Origin 403; endpoints GET /v1/health, /v1/status, /v1/vms, /v1/vms/{id}, POST /v1/vms/{id}/start|stop; token excluded from exports/diagnostics. Verified live: 401/403 matrix, health/status/vms/404, POST start already-running, POST stop in 1.9 s and API start again; enabled state/token persisted across restart; disabled after tests. Evidence `docs/media/v015-automation.jpg`. |
| 148 | Shareable setup recipes from URL with preview | Recipe preview from file or HTTP(S) URL: https or localhost only, 256 KB streaming cap, 15 s timeout, BOM-tolerant JSON, schema/kind/id validation, unknown ids listed and skipped, apply only selected known items. Verified live: local HTTP server recipe previewed 1 pack + 1 app + Developer role, applied with log; `http://example.com/...` rejected with https-only message; BOM file preview fixed. Evidence `docs/media/v015-recipe-preview.jpg`. |

### Honest notes / limits

- OVA import supports AnyOS-exported OVAs (`anyos-vm.json` + `machine.vmdk`); generic OVF descriptors from other hypervisors are not parsed.
- Machine archive/OVA exports contain the disk and login details (UI warns to keep private). Export/clone require the machine stopped; preset export works while running, but preset creation supports Workbench and cached cloud images only (ISO installer presets need installer media).
- My Linux PC export timings on this debug machine: archive 74 s / OVA 216 s (2.4 GB each); archive import 11.8 s, OVA import 64.4 s. These are heavy for multi-GB machines because qemu-img flattens and compresses the disk.
- Recipe URL import allows plain `http://` only for localhost; applying packs/apps still needs a running guest and its package repositories/internet.
- Role presets never overwrite existing starter files; switching roles leaves earlier role files in place and replaces `wallpaper.svg` and `role.json`.
- Shared-folder history is capped at 200 entries / 2 GB (200 MB file limit); conflict copies are normal synced files and also travel to Linux.
- Automation API is disabled by default; test server was disabled after verification and `automation.json` should be removed from `%LOCALAPPDATA%\AnyOS` during final cleanup.
- Sync robustness fix found during live testing: sync slot now uses generations so a new loop supersedes one stuck in a request after pause/stop, sync timeout 60 s, and suspended machines do no network I/O. Also matched guest wallpaper bytes/mtime to prevent false wallpaper conflicts.

### Gates and local artifacts (v0.15.0)

- `npm ci` (39 packages), `npm run build` (main JS 341.53 kB / 106.36 kB gzip), `npm audit` 0 vulnerabilities.
- `cargo fmt --check` pass; `cargo clippy --all-targets -- -D warnings` pass.
- `cargo test` 141 passed / 0 failed / 1 ignored; ignored live vendor-checksum test passed in 5.33 s.
- `cargo audit --file src-tauri/Cargo.lock`: exit 0, 0 vulnerabilities reported (528 crate dependencies, 1729 advisories).
- `python scripts/validate_catalog.py`: 16/16 URLs OK; schema valid.
- `python -m py_compile image/anyos-welcome.py image/anyos-tour.py src-tauri/agent/anyos-agent.py` pass; `python scripts/scan-secrets.py`: 433 files, no secret-like content.
- Local unsigned builds: `AnyOS_0.15.0_x64-setup.exe` 13,859,030 B (`6e802bdd14770a97566e3f469178c5f4cdf0843dfd2351d9391c6970c0d0c51a`), `AnyOS_0.15.0_x64_en-US.msi` 15,331,328 B (`42559ecd2a45a1e8001873d77b4033ee3d27fc4341fb6e8b0018eff49d380ee6`), `anyos-build.exe` 2,148,864 B (`54f8fe54dda04b01958ffc818cf02b87c09cd5a5a4b8c584b194415ae50ee100`), `anyos.exe` 16,214,528 B (`6bb1cc32f1cf463a8064bc910503627e85dcfccfefe3949de8e02cddc55416a7`).
- Release app 0.15.0 (embedded frontend) verified: What's New title `What is new in AnyOS 0.15.0` with 6 highlights and `lastSeenVersion` 0.15.0; Library showed Recipes/Import/Machine tools button; Machine tools tabs Machine / Role & starter kit / Starter project with 6 templates; Distros 16 of 16 cards; Settings showed AnyOS 0.15.0 twice and Local automation API Enable card; zero console errors.
- Helper `%LOCALAPPDATA%\AnyOS\bin\anyos-build.exe` updated to 0.15.0 (old 0.14.0 binary renamed `anyos-build-0.14.0.old.exe` while the MCP host held it); `doctor` ready; piped `build --project <temp node project> --json` returned exit 0 in 18.5 s (job `b-20270102-020026-0d4933`, artifact `dist/out.txt` 30 B, SHA-256 `3435e28acfffea1cf484c059bfcf775525292088821b6073039bde0db8d1b07c`); builder stopped via `env stop --wait 60`.

## Release publishing status (v0.15.0)

- **v0.15.0 is published.** Release workflow run `53196324813` passed for tag
  `v0.15.0` (Workbench image job 8m02s, installer/content job 11m51s).
- The draft release had all 8 assets. `bootstrap.json` (1,190 B, SHA-256
  `9baf865c0702e4d20eebb76b94b828b0b53ff9d39a7f9e735065bf4a23aa6704`) reported
  version 0.15.0 with engine SHA-256 `f1d64d79d5934cf4a8eb858838a2994626190c39cd3a44448aafbce29a865c94`
  (88,318,756 B) and workbench SHA-256 `98007012296d53c72e77cefd1b1df1c7eef3cfcef155313fe512375496ddcd84`
  (1,972,677,632 B), matching the GitHub asset digests. `latest.json` (1,789 B,
  SHA-256 `2a822a7db5950f210b83cca638bb625f33ba099d450f3484ac49dfbf08ba8200`)
  reported 0.15.0 with both signed updater platforms and the v0.15.0 notes.
- The release body was replaced with the v0.15.0 highlights and published with
  `gh release edit v0.15.0 --draft=false` on 2027-01-01T21:00:41Z. Published
  assets: signed NSIS setup `AnyOS_0.15.0_x64-setup.exe` (15,298,116 B) + `.sig`
  (436 B), MSI `AnyOS_0.15.0_x64_en-US.msi` (17,768,448 B) + `.sig` (436 B),
  `anyos-engine-0.15.0.zip` (88,318,756 B), `anyos-workbench-0.15.0.qcow2`
  (1,972,677,632 B), `bootstrap.json` and `latest.json`; hashes are in
  `docs/release.md`.
- Post-publish checks passed: `/releases/latest/download/latest.json` and
  `bootstrap.json` return HTTP 200 and report 0.15.0; HEAD requests for all
  eight assets under `/releases/download/v0.15.0/` return HTTP 200 with
  matching `Content-Length`.
- Honest note: the 0.15.0 Workbench image was built and published by CI and
  verified by manifest hash + asset size; it was not booted locally. Features
  were verified live on the existing 0.8.0 Workbench overlay.
- **Next version rule:** per `AGENTS.md`, the next milestone bumps to v0.16.0
  and must be tagged and published the same way.

## Previous release (v0.14.0)

- Published at <https://github.com/geethudinoyt/AnyOS/releases/tag/v0.14.0>
  on 2027-01-01T18:50:34Z; tag `v0.14.0` at commit `762629c`; Release workflow
  `53180677380`; 8 assets. Details in `docs/release.md`.

## Verification recipes used this session

- **Cargo/rustup env:** `RUSTUP_HOME=C:\Users\asus\.rustup`,
  `CARGO_HOME=C:\Users\asus\.cargo`,
  `PATH=C:\Users\asus\.cargo\bin;...` (default env points at a toolchain-less
  `D:\games\rih-dev`); call `npm.cmd` not `npm.ps1`. Stop Vite before `npm ci`
  or rolldown's native module is locked (EPERM).
- **Debug app:** `npm run dev -- --host 127.0.0.1` + `src-tauri\target\debug\anyos.exe`
  with `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9229`;
  Playwright over CDP at `http://127.0.0.1:9229`, page `contexts()[0].pages()[0]`;
  `window.__TAURI_INTERNALS__.invoke(cmd, args)` works for backend commands.
- **Auto-suspend trap:** when the app window is in the background more than
  `idle_suspend_minutes` (10), the power watcher immediately pauses newly
  started machines. During long test runs set `auto_suspend_idle: false` via
  `get_settings`/`save_settings` (restore true afterwards) or keep the window
  foreground.
- **Workbench guest access:** My Linux PC id `7e60c2ef-6c0f-4990-9eb7-54f9a2aca52f`,
  SSH port `54637`, key `%LOCALAPPDATA%\AnyOS\keys\id_ed25519`, user `anyos`.
  Use `ssh -i key -p 54637 -o StrictHostKeyChecking=no -o UserKnownHostsFile=NUL
  -o BatchMode=yes anyos@127.0.0.1 "cmd"` or `bash -s` with LF scripts.
  Workbench 0.8.0's session bus is in `/tmp/dbus-*`; read it from xfdesktop's
  `/proc/<pid>/environ` for `xfconf-query`. Monitor name is `Virtual-1`.
- **Sharing tests:** host share `C:\Users\asus\AnyOS\My-Linux-PC`; wait ~7 s
  for a sync tick; pause sync via `set_sync_controls` paused=true before editing
  both sides for a conflict then resume + `sync_now`; inspect via
  `list_share_conflicts`/`list_share_trash` or Sharing tab.
- **Automation tests:** enable via `set_automation_enabled` or Settings; token is
  in `%LOCALAPPDATA%\AnyOS\automation.json`; send raw Node HTTP requests
  (bearer header, Host/Origin checks) to 127.0.0.1:38471.
- **Exports:** archive/OVA take 74 s / 216 s for 2.4 GB with QEMU 11.2; use
  `%TEMP%\opencode\v015-export` as destination and delete afterwards. OVA is
  tar with `machine.ovf`, `machine.vmdk`, `anyos-vm.json`.

## Session log (2027-01-02, v0.15.0 milestone)

- Added `vmmgmt.rs`, `recipes.rs`, `templates.rs`, `automation.rs`; extended
  `agent.rs` (trash/conflicts/generation sync slots), `onboarding.rs` (five
  role presets + wallpaper), `settings.rs`, `lib.rs`, `tools.rs`; added
  `MachineToolsModal.tsx`, `RecipesModal.tsx`, `RolePresets.tsx`,
  `AutomationCard.tsx`; updated `SharingTab.tsx`, `Library.tsx`,
  `RoleWelcomeModal.tsx`, `Packs.tsx`, `Settings.tsx`, types/api/release data.
- Live-verified all nine items in the debug app and release app; added 11
  evidence JPGs under `docs/media/v015-*.jpg`.
- Gates and local release artifacts recorded above; commit/push/CI/tag/release
  and docs-follow-up recorded below.

## Docs follow-up

- Docs-only commit `d27c19e` ("docs(release): record published v0.15.0
  release, assets and verification") updated `README.md`, `docs/release.md`,
  `docs/PLAN.md` and this handoff with the published release record.
- CI run `53199075476` passed all three jobs on `d27c19e` (Rust tests/lints,
  Web build, Catalog/agent/secret checks).
- A final handoff-only commit updates this section with those references; its
  own CI is the latest run on `main` and does not change any code or the
  published `v0.15.0` tag/release (the tag remains at `a9b904f`).

## Machine state at pausing

- Debug app, Vite dev server, local HTTP test server, release app, test VMs
  and QEMU are stopped at pausing. Workspace clean after final commit.
- `My Linux PC` is stopped. Record has `role: developer`,
  `network_model: virtio`, `usb_enabled: true`, empty `mac_address` (QEMU
  default); `auto_suspend_idle: true` restored; `automation_enabled: false`.
  Shared folder `C:\Users\asus\AnyOS\My-Linux-PC` contains `Starter`
  (Developer README, hello.py, hello.sh, web/, role.json, wallpaper.svg);
  test files/projects/trash/conflicts were cleaned. Guest `Starter` matches;
  xfconf wallpaper points to `~/AnyOS/Starter/wallpaper.svg`; test markers
  `containers.list`/`git.list` were removed.
- `automation.json` (test token) removed from `%LOCALAPPDATA%\AnyOS` during
  final cleanup; the automation API stays disabled.
- Image cache unchanged: `workbench-0.8.0.qcow2`,
  `linuxmint-22-cinnamon-64bit.iso`, `Zorin-OS-18.2-Core-64-bit.iso`;
  `content-manifest.json` still 0.8.0; no fake disk file/update-history.
- `%LOCALAPPDATA%\AnyOS\bin\anyos-build.exe` is 0.15.0 (previous 0.14.0
  binary renamed `anyos-build-0.14.0.old.exe`; older 0.13/0.12 old files may
  remain). `doctor` ready; builder VM stopped.
