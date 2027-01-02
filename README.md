<div align="center">

# AnyOS

**Linux on Windows, without the setup homework.**

A small Windows app that prepares itself: it downloads the engine and only the Linux you choose, opens it in one click, and doubles as a local Linux build worker for coding agents.

[![CI](https://github.com/geethudinoyt/AnyOS/actions/workflows/ci.yml/badge.svg)](https://github.com/geethudinoyt/AnyOS/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-3fb950.svg)](LICENSE)
[![Platform](https://img.shields.io/badge/platform-Windows%2010%2F11-8a8a93.svg)](#requirements)

<img src="docs/media/workbench-preview.png" alt="AnyOS Workbench running inside AnyOS: Xfce desktop with a clean top panel and Start Here on the desktop" width="100%">

*Live preview from a verified AnyOS Workbench build inside the app.*

</div>

---

> Contributing? Start with [CONTRIBUTING.md](CONTRIBUTING.md). Security issues go through [private reporting](SECURITY.md), never a public issue. The implementation plan lives in [docs/PLAN.md](docs/PLAN.md); the full 168-item working checklist (150 core + 18 extension) is [BUILD_LIST.md](BUILD_LIST.md).

## The idea

Most people who want to try Linux do not want a hypervisor lesson. They want a computer that works.

AnyOS is a small shell, like a game launcher: the installer stays tiny, and the first launch installs only the small engine and opens the Library, where you pick the Linux you want. Only that distro is downloaded. You are not forced through the 1.8 GB Workbench image - it stays an option in the Library for a ready-made Xfce desktop, and AnyOS Build fetches it once on demand if an agent later needs it. Everything is checked before it is used, interrupted downloads resume, dead mirrors are skipped automatically, and nothing is installed system-wide or needs an administrator prompt.

Once setup finishes, the Linux desktop and its tools work offline. There is no terminal required — but the terminal is there when you want it, with full root access inside the machine.

## What happens on first launch

1. **Installing only the AnyOS Engine** - the setup screen downloads and verifies the small portable QEMU runtime (84 MB) and nothing else. No distro or Workbench image is downloaded from the setup page.
2. **The Library opens automatically** - when the engine is ready, setup hands off to the Library. There is no second setup wizard and no forced 1.8 GB download.
3. **Choose the Linux you want in the Library** - the empty Library shows a picker with AnyOS Workbench plus every catalog distro and its real size (Alpine 159 MB, Debian 13 326 MB, Ubuntu 24.04 580 MB, Fedora 45 579 MB, Ubuntu 26.04 807 MB, Rocky 9, AlmaLinux 9, Ubuntu Desktop ISO, Linux Mint ISO - 10 options).
4. **Pick a machine size** - for catalog distros, Light / Balanced / Performance chooses RAM, vCPU and disk without changing the download size.
5. **Only the chosen download runs** - the distro image (or Workbench, about 1.8 GB, if you pick it) is downloaded with a progress bar in the Library and verified by its published SHA-256 or SHA-512. Rolling cloud images also consult the vendor's current `SHA256SUMS` / `SHA512SUMS` if a pinned hash moved on.
6. **Create and start** - AnyOS creates a copy-on-write overlay, cloud-init account, SSH key and shared folder; the new machine appears in the Library with a Start button. The choice is saved in `setup-choice.json`, so restarts keep going straight to the Library.
7. **Only if you want them later** - Workbench, packs, apps and starter kits are installed on demand from the Library or Settings. Picking a distro never silently downloads the desktop image, and nothing is installed system-wide or requires an administrator prompt.

## Distro-first setup and AnyOS Build

Shipped in v0.9.0 and verified end to end in this checkout:

### Engine-only setup, Library distro picker

- **Setup is tiny.** `bootstrap_prepare_engine` installs only the 84 MB QEMU runtime; `SetupScreen` shows its progress and automatically dismisses itself into the Library. It never asks for a distro and never downloads Workbench.
- **The Library is the chooser.** When there are no personal machines, the Library renders **Choose the Linux you want**: a 10-option card grid with sizes and badges, Light / Balanced / Performance machine sizes, a download estimate, inline progress and a Download & create button. Workbench and each distro show their real download size; Workbench shows "Already installed" when it is on disk.
- **Distro downloads finish into a machine.** Only the selected image is fetched (via `prepare_image`, hash verified); a machine is created with the chosen resources, `setup-choice.json` records `mode: distro`, and the card appears in the Library with Start.
- **Choosing Workbench is explicit.** Selecting AnyOS Workbench in the Library either creates "My Linux PC" from the installed image or downloads Workbench once with progress (`mode: workbench`). Both paths were verified: an installed image created the machine instantly, and a Workbench-less data dir downloaded and verified the 1.8 GB image, then created "My Linux PC". There is no longer any hidden Workbench download in first-run setup.
- **The AI build worker stays out of the person's way.** AnyOS Builder is hidden from the Library's machine list and counts; the header only notes "AI build worker running" while it is active. Doctor and self-test treat Workbench as optional unless it is the chosen desktop.
- **Rolling cloud image hashes fixed.** Debian 13's pinned SHA-512 was updated to the vendor's current value and `prepare_image` checks the vendor's `SHA512SUMS` next to the URL when a pinned SHA-512 moves on. All 9 catalog entries were audited against vendor checksum files and match.
- **Fresh-dir E2E:** empty `ANYOS_DATA_DIR` -> engine-only setup (84.2 MB) -> Library picker -> Debian 13 (326 MB only) -> "Debian 13 Trixie" machine (4 GB / 4 vCPU / 40 GB) in the Library. A second run with Workbench already installed verified the Workbench card creates "My Linux PC" without downloading anything.

### AnyOS Build: the local Linux build worker for agents

- **What it is.** `anyos-build` (`src-tauri/src/bin/anyos-build.rs`, `src-tauri/src/builder.rs`) turns the installed AnyOS into an on-demand Linux build box for coding agents. It creates a dedicated headless **AnyOS Builder** VM from the Workbench base image and runs independently of the desktop window (auto-pause and `suspend_all` skip builder machines).
- **Connect any agent with one command.** `anyos-build connect --write` installs the helper to `%LOCALAPPDATA%\AnyOS\bin`, detects installed agents and merges the AnyOS Build MCP entry with a timestamped backup. Supported: **OpenCode, Google Antigravity (`~/.gemini/config/mcp_config.json`), Gemini CLI, Claude Code, Claude Desktop, Cursor, VS Code, Windsurf, Codex CLI**, plus `--client generic` snippets for anything else. Re-running is idempotent; a running helper on Windows is renamed aside and replaced without breaking live sessions. `anyos-build doctor` reports engine, WHPX, Workbench, helper, builder and last build.
- **No second Linux download.** It reuses the installed Workbench image; if the person has not installed Workbench yet, the first build fetches it once (1.84 GB, SHA-256 verified). Verified against a Workbench-less data dir.
- **Real builds.** Source streams over SSH (`tar`) into `~/anyos-builds/<project>/work`; Cargo `target/` and the Python venv persist in a per-project in-VM cache; auto recipes cover **Rust, Node, Go and Python**; custom recipes live in `anyos.build.yaml`; outputs are copied to `<project>/dist/linux` with SHA-256 hashes and `anyos-artifacts.json`.
- **MCP tools:** `anyos_env_status`, `anyos_env_ensure`, `anyos_env_stop`, `anyos_env_reset`, `anyos_build`, `anyos_exec`, with tool annotations, structuredContent and output tails on errors. Verified live through OpenCode after `connect --write`: status and exec calls succeeded from this session.
- **Verified builds:** Rust first build 12.1 s (incl. one-time rustc/cargo apt install) and warm 0.8 s; ELF ran in the builder. Node build produced `dist/hello.js` that ran in the builder. Go build produced an ELF that printed `hello from Go build on linux/amd64`. Python built a wheel + sdist in 4.6 s (fixing a venv-symlink bug found during this test). Custom YAML `gcc` recipe built in 0.7 s. Exit codes 7/3 propagate; two concurrent jobs queue correctly.
- **Hardening from the bug hunt:** fixed a Windows pipe-inheritance bug where QEMU started by a short-lived CLI kept the caller's stdout/stderr pipes open (agent harnesses capturing `--json` output could hang); the builder now launches with `bInheritHandles = FALSE`. YAML recipes reject unknown fields and wrong versions, atomic agent-config writes use `MoveFileExW` with unique backup names, rolling-image checksum fallback handles BSD lists, sidecars and versioned checksum files, and `zip` was upgraded to 9.9.0 (all three Dependabot alerts) alongside patched `serde_json`, `serde`, `zbus`, `zvariant` and `field-offset` locks; `cargo audit` reports 0 vulnerabilities.
- **Docs:** [docs/AGENT_BUILD.md](docs/AGENT_BUILD.md) has CLI, agent connection paths, MCP tools, recipe schema, security model, honest limits and verification notes.

## Roadmap: 168 features (150 core + 18 extension)

The original 150-feature roadmap stands at **117 done / 0 partial / 33 planned** (AnyOS v0.16.0). On 2027-01-02, 18 additional ideas were adopted as extension items **151-168** after confirming none duplicates items 1-150. All 18 are **Planned** - none is implemented yet - so the full roadmap is **168 total: 117 done / 0 partial / 51 planned**. The 33 remaining core items stay on the main track.

- **Make Linux feel like part of Windows:** #151 seamless Linux app windows, #152 Linux home as a Windows drive letter, #153 open a Linux file with a Windows app, #154 print from Linux to the Windows printer, #155 open Linux from a phone or tablet.
- **Machine lifecycle:** #156 hibernate a machine to disk, #157 "Fix my Linux" first aid, #158 rescue boot, #159 restore one file from a snapshot, #160 visual labs with several machines.
- **Migration & onboarding:** #161 Windows-to-Linux migration wizard, #162 recipe drift check, #163 accessibility pack, #164 more UI languages.
- **Safe AI & developer extras:** #165 agent sandbox with a review gate, #166 `.anyos.toml` project environment profile, #167 clean `.test` sites with trusted certificates, #168 local CI on every commit.

See [BUILD_LIST.md](BUILD_LIST.md) and [docs/ROADMAP.md](docs/ROADMAP.md) for all 168 items with effort tags, dependencies and honest feasibility notes (notably #156 needs a spike because WHPX cannot save running RAM today, and #159 pairs with #158 rescue boot).

## What is new in v0.16.0

A daily-care and integration release: seven more Planned roadmap items are shipped and verified, leaving **117 done, 0 partial and 33 planned** of the core 150 (168 total including the 18 extension items above).

- **Built-in resettable tutorial VM (item #7).** **Library -> Tutorial** creates or opens *Try Linux - Tutorial*: a 4 GB / 4 vCPU / 40 GB AnyOS Workbench machine with Student starter files that is ephemeral (resets to a clean disk on every shutdown) and has a **Reset tutorial** button on its card. Verified live: created from the Library header, booted with the guest agent healthy, showed the Tutorial badge and reset button, reset to a fresh 40 GB disk, and was deleted. Evidence `docs/media/v016-library-tutorial.jpg`.
- **Scheduled restore points and pre-action prompts (item #54).** **Settings -> Care & schedules** saves restore points labelled `scheduled` on stopped machines every N minutes (0 = off, 1 = try now), shows the last/next status and has **Run now** buttons. In Tune, applying resource or hardware changes to a stopped machine now asks **Save a restore point first?**; Yes creates a `before changes` snapshot before applying, No applies without one. Verified live: a 1-minute schedule automatically produced `anyos-...-scheduled`; the Tune prompt created `anyos-...-before-changes` on Yes while turning USB off and applied USB back on with No (no extra point).
- **Scheduled project and machine-config backups (item #138).** Every N minutes (or **Back up now**) AnyOS writes `anyos-scheduled-<stamp>.zip` into `AnyOS\Backups\scheduled` containing `manifest.json`, a sanitized config export (blank `guest_password`, no agent tokens or keys) and shared-folder project files; heavy churn folders (`.git`, `node_modules`, `target`, caches), files over 100 MB and anything past 2 GB are skipped, and `backup_keep` controls retention. Verified live: a 1-minute schedule produced a 4.4 KB zip with 10 entries (1 machine, 8 project files); the config was checked to contain blank password, no token, no private key.
- **Auto-export guest screenshots (item #68).** Guest extras install an autostart watcher (`~/.local/bin/anyos-screenshot-sync`) that copies new images from `~/Pictures` into `~/AnyOS/Screenshots`. The sync loop then copies new or changed images from `<share>/Screenshots` into Windows **`Pictures\AnyOS`**; Settings has a toggle, folder button and link to the scheduler status. Verified live end to end: a PNG saved in guest `~/Pictures` appeared in guest `~/AnyOS/Screenshots`, the Windows shared folder, and `Pictures\AnyOS` (69 B).
- **Shared-folder permission review (item #121).** **Sharing -> Permissions review** switches a machine between **Two-way sync**, **Windows read-only (Linux writer)** and **Linux read-only (Windows writer)**, with a plain-language review of current access. The sync loop enforces the writer's copy: edits and deletes on the read-only side are reverted (older copies kept in Trash & versions), and new files created only on the read-only side are not sent. Verified live in both read-only modes (host edit/delete reverted; Linux edits/deletes applied; and the reverse), plus UI mode switching and restoring two-way sync. Evidence `docs/media/v016-share-permissions.jpg`.
- **VS Code / Cursor / Zed Remote-SSH (item #129).** **Machine tools -> Editors** detects installed VS Code, Cursor and Zed, writes an idempotent managed block into `~/.ssh/config` (other hosts kept; one-time `config.anyos.bak` backup), installs `ms-vscode-remote.remote-ssh` through the editor's own CLI, and opens the machine's Linux home, `~/AnyOS` or `~/AnyOS/Projects` over Remote-SSH. Verified live with VS Code: alias `anyos-my-linux-pc` on port 54637 with the AnyOS key written, extension installed, and **Open in VS Code** launched an "AnyOS - Visual Studio Code" window. Evidence `docs/media/v016-editors.jpg`.
- **Offline natural-language action planner (item #143).** **Library -> Plan** turns plain-English requests into a numbered list of concrete steps with warnings and a privacy badge; nothing runs until **Run plan** is confirmed. It is deterministic and local (no AI service or network) and executes only fixed validated steps: create machine, apply role, create project, install app/pack, create restore point, back up now or create tutorial. Verified live: *Set up a Python web-server machine* created *Python Web Server* (4 GB / 4 vCPU / 40 GB), the Developer role and the FastAPI project; *Make a 4 GB Ubuntu machine* warned the image is not downloaded; *Install Git and Meld on My Linux PC* installed both; an unknown request listed examples. Evidence `docs/media/v016-planner.jpg`.
- **Version 0.16.0 everywhere:** `package.json`, `package-lock.json`, `src-tauri/Cargo.toml`, `Cargo.lock`, `src-tauri/tauri.conf.json`, in-app fallbacks, `scripts/build-workbench.sh` and `.github/workflows/release.yml` defaults and updater notes.

**Honest notes:** Scheduled restore points only cover stopped machines because WHPX cannot save a running machine's CPU/RAM state; running machines are skipped and caught up after shutdown. Scheduled backups skip heavy dependency/build folders and files over 100 MB (2 GB cap) and keep the newest `backup_keep` zips. On this test PC Windows Controlled Folder Access (enabled) blocked direct writes to `Pictures`, so the screenshot exporter falls back to a PowerShell copy that preserves timestamps; if both are blocked it explains how to allow AnyOS, and CFA also blocks the app from deleting files in `Pictures` (test files were cleaned with PowerShell). Read-only shared-folder modes revert edits/deletes on the read-only side and ignore brand-new files created there rather than mirroring them. The planner is keyword-based and handles the documented intents only; created machines start stopped. Zed was not installed on the test PC (VS Code was verified live; Cursor/Zed detection and launch paths are implemented but not exercised with those apps). Role/tutorial starter files never overwrite existing ones.

**Verification for v0.16.0:** 154 Rust tests pass (+1 ignored live vendor-checksum test passing in 5.40 s), including new planner, scheduler, editors-config and screenshot-export tests; `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `npm ci`, `npm run build` (main JS 346.20 kB / 107.92 kB gzip), `npm audit` 0, `cargo audit` 0, catalog validation 16/16 URLs, helper `py_compile` and secret scan (439 files) all pass. Live checks ran in the real debug app on the Workbench VM with QEMU 11.2 + WHPX; the release app is verified too (What's New 0.16.0, Library Tutorial/Plan buttons, Settings Care & schedules, zero console errors). Local unsigned and published v0.16.0 artifacts with hashes are in `docs/release.md`.

## What is new in v0.15.0

A tools-and-safety release: nine more Planned roadmap items are shipped and verified, leaving **110 done, 0 partial and 40 planned** of 150.

- **Role presets (item #3).** **Student, Developer, Creator, Tinkerer and Office** presets now create matching starter files plus `wallpaper.svg` and `role.json` in `~/AnyOS/Starter`, apply the wallpaper on a running Xfce desktop (`xfconf-query`, creating monitor/workspace properties on fresh images and finding the session bus even on older images), and highlight recommended Workbench packs in **Packs** (`For Developer`, etc.). Available in the first-open welcome dialog and **Machine tools -> Role & starter kit**. Verified live on Workbench: fresh wallpaper channel -> Student preset wrote files and set the wallpaper property, Packs showed three Developer recommendations, and applying Student/Developer in sequence kept the wallpaper and files byte-identical with no sync conflicts (`docs/media/v015-role-tools.jpg`, `docs/media/v015-role-student.jpg`).
- **Machine tools: rename, clone, export and import (items #43, #134).** Every Library card has a **Machine tools** dialog: rename, clone a stopped machine (compressed standalone disk, seed, shared files, fresh ports/token/MAC/share folder), export a portable **`.anyosvm` archive** (flattened compressed qcow2 + record + seed), export an **OVA** (OVF + stream-optimized VMDK + record), or export a **shareable preset JSON** (machine shape/settings only, no disk, passwords, tokens, MAC or paths). **Library -> Import** creates a new stopped machine from an archive, an AnyOS-exported OVA or a preset (with preview). Verified live on Workbench: rename there/back; clone; 2.4 GB archive export and 11.8 s UI import with standalone zstd qcow2; 2.4 GB OVA export and 64 s UI import whose disk booted to LightDM/SSH; preset preview and creation (`docs/media/v015-import-preset.jpg`).
- **Setup recipes and URL preview (items #33, #148).** **Save setup recipe** records a running machine's installed packs, apps and role as safe JSON with no credentials. **Library -> Recipes** previews a recipe from a local file or an HTTP(S) URL (HTTPS only except localhost, 256 KB cap, BOM tolerant, schema/id validation, unknown ids listed) before anything runs, then applies the selected known items to a running machine with a live progress log. Verified live: a local HTTP recipe offering *containers* + *git* + Developer applied all 3 steps with streamed output, markers appeared in the guest, and the exported recipe contained no secrets (`docs/media/v015-recipe-preview.jpg`, `docs/media/v015-recipe-applied.jpg`).
- **Conflict resolver (item #65).** When Windows and Linux edit the same file between syncs, AnyOS now records the pair. **Sharing -> Resolve conflicts** lists it, compares both copies side by side (text or binary flag) and offers **Keep both**, **Keep Windows** or **Keep Linux** (which saves the old Windows copy to history). Verified live: side-by-side compare showed the two edits, Keep both synced both files, and Keep Linux / Keep Windows were verified on fresh conflicts (`docs/media/v015-conflict-compare.jpg`).
- **Shared-folder trash and version history (item #66).** Deleted files and replaced versions from either side are saved per machine (origin, kind, time, size; capped at 200 entries / 2 GB). **Sharing -> Trash & versions** restores them (timestamped name if occupied) or removes/clears entries. Verified live: an edit saved the older version, deleting on Windows snapshotted and removed the Linux copy, and Restore recreated the file and synced it back into Linux (`docs/media/v015-share-care.jpg`).
- **Starter project templates (item #131).** **Machine tools -> Starter project** writes **React + Vite, Python + FastAPI, Rust, Go, Embedded (PlatformIO)** or **Data notebook** starter folders into `Projects/` in the shared folder, so they appear at `~/AnyOS/Projects` inside Linux. Verified live: the FastAPI template was created from the UI, synced into Workbench and passed `python3 -m py_compile` (`docs/media/v015-project-template.jpg`).
- **Local automation API (item #139).** **Settings -> Automation** enables an off-by-default, localhost-only HTTP API for scripts, with a bearer token stored in `automation.json` (never included in exports or diagnostics), token rotation, copy buttons, endpoint list and recent calls. `GET /v1/health`, `/v1/status`, `/v1/vms`, `/v1/vms/{id}` and `POST /v1/vms/{id}/start|stop` require the token; non-localhost Host headers and browser Origins get 403. Verified live: 401 without/bad token, 403 for evil Host/Origin, 200 health/status/vms, start/stop worked (stop 1.9 s) and the enabled state/token persisted across restart (`docs/media/v015-automation.jpg`).
- **Version 0.15.0 everywhere:** `package.json`, `package-lock.json`, `src-tauri/Cargo.toml`, `Cargo.lock`, `src-tauri/tauri.conf.json`, in-app fallbacks, `scripts/build-workbench.sh` and `.github/workflows/release.yml` defaults and updater notes.

**Honest notes:** OVA import supports OVAs exported by AnyOS (with `anyos-vm.json` + `machine.vmdk`); generic third-party OVA descriptors are not parsed. Large machine exports (2.4 GB for My Linux PC) took 74 s for the archive and about 3.6 minutes for OVA conversion; imports took 11.8 s (archive) and 64 s (OVA). Recipe URL import allows plain `http://` only for localhost. The automation API is disabled by default. Applying a role preset replaces `Starter/wallpaper.svg` and `role.json` but never overwrites existing starter files; switching roles leaves earlier role files in place.

**Verification for v0.15.0:** 141 Rust tests pass (+1 ignored live vendor-checksum test); `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `npm ci`, `npm run build`, `npm audit`, `cargo audit`, catalog validation (16/16 URLs), helper `py_compile` and secret scan all pass. The debug app was verified on the real Workbench VM with the bundled QEMU 11.2 engine and WHPX; the release app is verified too (What's New 0.15.0, new Library tools/Recipes/Import, Settings automation, zero console errors). Local unsigned and published v0.15.0 artifacts with hashes are in `docs/release.md`.

## What is new in v0.14.0

The release that **finishes every partial roadmap item** and adds two storage features. The checklist is now **101 done, 0 partial and 49 planned** of 150: all five Partial items (#12, #36, #44, #97, #100) are complete and two Planned items (#41, #107) shipped.

- **First-login desktop tour (item #12, completed).** On the first Xfce login, `anyos-welcome --once` now opens the checklist and, 650 ms later, a dismissible four-step **Desktop tour** window. Steps 1-3 outline the Applications menu (where Terminal and Files live) and step 4 outlines the **Start Here.txt** icon on the desktop, using always-on-top blue highlight strips. **Next/Finish** or **Skip tour** (also Escape) saves `tour.json`, so `--once` never repeats; the checklist has a **Take the desktop tour** button and a Desktop/Applications **AnyOS Desktop Tour** launcher reopens it any time. Verified live on Workbench: automatic launch, all four steps, highlight on the menu and Start Here icon, Finish (`finished_as: done`), Escape skip (`finished_as: skipped`), and a third `--once` run exited immediately. New Workbench builds also bake the script and launcher into `/etc/skel` (`docs/media/v014-tour-step1.jpg`, `docs/media/v014-tour-step4.jpg`).
- **Zorin OS 18.2 Core completes the eight verified distros (item #36, completed).** With the owner's approval, **elementary OS was replaced by Zorin OS 18.2 Core** after elementary's official site switched to expiring token download links and no stable direct HTTPS ISO URL could be found. Zorin OS 18.2 Core (`zorin-18`, 4,227,858,432 bytes, SHA-256 `af074bb908490b31a9ccb0ae728b77a0928c8b53b35d0a527e772c94b01bbeac`) comes from the official kernel.org Zorin mirror and was downloaded, checksum-verified and booted in AnyOS to its live desktop and **Install / Try Zorin OS** welcome window (`docs/media/v014-zorin-18.jpg`). The eight verified distros are now Linux Mint 22, openSUSE Tumbleweed GNOME, Fedora Workstation 45 (installer), Pop!_OS 24.04, CachyOS, Bazzite (UEFI), Kali 2026.4 (installer) and Zorin OS 18.2. The catalog has 16 entries.
- **VM hardware editor completed (item #44, completed).** Tune now edits the **Network adapter** model (**Virtio (recommended)** or **Intel e1000e (compatibility)**) and the **USB controller** (xHCI + tablet on/off) alongside RAM, vCPU, disk, display and performance mode; changes apply the next time the machine starts. New machines receive their own 52:54:00:xx:xx:xx MAC address while existing machines keep working. Verified live on Workbench: turning USB off removed the `QEMU XHCI Host Controller` from `lspci` while networking stayed up; switching the adapter to Intel e1000e showed `Intel Corporation 82574L Gigabit Network Connection` with SSH and the guest agent healthy; restoring Virtio + USB brought the xHCI controller back. Unit tests cover MAC normalization, e1000e/virtio selection, legacy defaults and QEMU device arguments. (`docs/media/v014-tune-hardware.jpg`)
- **Content-update progress dialog and rollback (item #97, completed).** Installing Engine/Workbench content now shows a modal **Content update progress** dialog (phase title, message, progress bar, bytes, speed) and snapshots the previous content state before touching files. Settings then shows **Roll back last content update** with a confirmation dialog listing the Engine/Workbench versions to restore. Rollback swaps the engine directory, Workbench pointer, markers and cached manifest back, removes the newer engine copy and records a history entry; newer Workbench images stay on disk for machines that reference them. Verified with a real local content update in the debug app (0.8.0 -> 0.14.0-test): progress dialog captured, rollback row showed Workbench 0.8.0, confirm + rollback progress captured, pointer/marker/manifest restored to 0.8.0, previous companions removed, test image kept and update re-offered; Workbench and engine rollback unit tests pass.
- **Crash recovery with logs (item #100, completed).** A machine whose record still carries an emulator pid that is no longer alive is reported as `crashed`. AnyOS keeps the disk and opens a **Crash recovery** dialog with the machine name, disk-intact status, error summary, **Show logs** (Emulator and Console log tails with Copy logs), **Restart & reopen display**, and **Dismiss** (Escape dismisses through the audited path). Verified live: killed the QEMU process of My Linux PC, the dialog appeared with 1.3 KB emulator and 4.2 KB console logs, and **Restart & reopen display** started the same disk and reopened the display; a unit test covers stale-pid detection and the builder exclusion. (`docs/media/v014-crash-logs.jpg`)
- **Image library manager (item #41).** **Settings -> Storage -> Manage images** and **Distros -> Image library** open a manager that shows total cache usage, free space, each cached image's size, catalog name/version and owning machines, with **Verify** (published SHA-256/SHA-512 or a recorded SHA-256), **Rename** and **Delete** for unused files, **Re-download** for unused catalog images, and a lock on images used by a machine or the Workbench base. Verified live: a fake `alpine-3.23-cloud.qcow2` was caught as a **Checksum mismatch**, a test image was renamed and deleted, **Re-download** fetched the real 159.4 MB Alpine image from its catalog URL into the row, a genuine Zorin OS ISO verified as **matches the published SHA-256 checksum** (72.9 s for 4 GiB), and the Workbench base stayed locked while in use. (`docs/media/v014-image-library.jpg`)
- **Storage alerts before downloads (item #107).** Pressing **Get** on an uncached distro now checks that the image plus 1 GB of headroom fits on the data drive before asking to download. When it does not, a **Not enough free space** dialog shows the exact shortfall, lists safe cleanup candidates (unused images, old downloads, previous engine copy), and offers **Free X & continue**: the selected items are deleted, the check runs again, and when there is room the normal download confirmation opens automatically. Verified live using the debug-only simulated free-space hook: 500 MB free -> alert said Fedora Workstation 45 needs about 3.7 GB, cleanup freed 8 MB and explained 3.24 GB was still missing; with simulated 20 GB, freeing a 4 MB item closed the alert and reached the native download confirmation (answered No, no image downloaded).
- **Version 0.14.0 everywhere:** `package.json`, `package-lock.json`, `src-tauri/Cargo.toml`, `Cargo.lock`, `src-tauri/tauri.conf.json`, in-app fallbacks, `scripts/build-workbench.sh` and `.github/workflows/release.yml` defaults and updater notes.

**Honest notes:** content rollback is available after the next content update installed by 0.14.0 or later (older installs have no snapshot files); image verification reads the whole file, so multi-gigabyte images take seconds to a minute; the disk-free override (`fake-disk-free-mb.txt`) exists only in debug builds for testing; crash recovery restarts the machine after an emulator exit (the disk is preserved, but a dead process cannot keep running), while renderer reloads still leave the separate QEMU process running and the existing display reconnect handles transient display loss.

**Verification for v0.14.0:** 130 Rust tests pass (+1 ignored live vendor-checksum test), plus rollback, MAC/network-model, crash-detection and image-library unit tests; `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `npm ci`, `npm run build`, `npm audit`, `cargo audit`, online catalog validation (16 URLs), helper `py_compile` (welcome/tour/agent) and secret scan (414 files) all pass. The real debug-app checks above used the bundled QEMU 11.2 engine and WHPX on My Linux PC; the release app was verified too (What's New 0.14.0 with 6 highlights, 16-distro catalog, Image library 3 images, Settings 0.14.0, zero console errors). Local unsigned and published v0.14.0 artifacts with hashes are in `docs/release.md`.

## What is new in v0.13.0

Another roadmap pass on **#36 More verified desktop distros**, plus the UEFI boot support needed to run modern installer images. The checklist is now **94 done, 5 partial and 51 planned** of 150: #36 moved from Planned to **Partial** because **7 of the 8 named distros are now verified**, while elementary OS still has no stable direct download URL.

- **Six more distros, each downloaded, checksum-matched and booted in AnyOS (item #36, 7 of 8).** The catalog grows from 9 to **15** entries:
  - **openSUSE Tumbleweed GNOME Live** (1,315,579,904 bytes, SHA-256 `72648445ac3a33143b42792a3648ed328f4caf045bb0f21e162eab23fd41419d`) booted to the GNOME desktop with the “Ahoy, this is openSUSE” welcome tour and dock.
  - **Fedora Workstation 45** (2,925,092,864 bytes, SHA-256 `68338c6bfe4f0d64151f2e47efe9f44a8855ad05b460e56b844fb3fa2c9a3beb`) booted through GRUB into the Fedora Linux 45 Anaconda installer, which auto-installed: storage and software installation completed and it reached “Installing boot loader”. The test window ended before the installed desktop appeared.
  - **Pop!_OS 24.04 build 29** (3,265,167,360 bytes, SHA-256 `49567ae95aedbfc0fd238893447df9b2dde3bc6eb7f28653257785a4a067d0b7`) booted to the COSMIC live desktop with the “Install Pop!_OS 24.04 LTS” welcome window and dock.
  - **CachyOS desktop 261123** (3,230,695,424 bytes, SHA-256 `bb9d4c4091ef6445e78f1a67052d9d3f22bdff2608f3b2e226bac99bb0b708ec`) booted to the KDE Plasma live desktop with CachyOS Hello and taskbar.
  - **Bazzite Stable** (8,075,264,000 bytes, SHA-256 `d09e9db8d3feb1979b5ebd32ece460960033ff7672c4023d1215ef6ee37a7cc5`) booted to the KDE Plasma live desktop with Bazzite Portal, the “Install to Hard Drive” icon and the wallpaper’s “UEFI: YES” line.
  - **Kali Linux 2026.4 installer** (4,912,717,824 bytes, SHA-256 `d5adef136e9d94ab207dd4d12418907b839692ceb759516cd2eeb65bef7da56e`) booted into the text-mode Debian installer at its language-selection prompt.
  - Earlier in the same roadmap item, **Linux Mint 22 Cinnamon** (2,907,832,320 bytes, SHA-256 `7a04b54830004e945c1eda6ed6ec8c57ff4b249de4b331bd021a849694f29b8f`) was already live-boot verified. Evidence screenshots for the six new distros are in `docs/media/v013-*.jpg`.
- **Automatic UEFI (OVMF) boot for UEFI-only ISOs.** Bazzite initially failed under SeaBIOS with “Could not read from CDROM (code 0003)” and “No bootable device” because its ISO has no BIOS boot entry. Catalog entries can now set `"firmware": "uefi"`; the New virtual machine dialog passes it to `create_vm`, the machine record stores it, and `start_vm` maps the engine’s `share/edk2-x86_64-code.fd` read-only as QEMU pflash instead of SeaBIOS (with a clear repair message if the firmware file is missing). Older records default to SeaBIOS, and a unit test covers the normalization, legacy default and Bazzite catalog entry. Bazzite re-ran in the same UI flow and reached the desktop. Catalog cards and detail pages show a **UEFI** badge.
- **Gaming and Security discovery.** Distro purposes now include **Gaming** and **Security**, and categories include **Performance**, **Gaming** and **Security**. Filters verified in the UI: Purpose Gaming -> Pop!_OS, CachyOS, Bazzite (3); Purpose Security -> Kali (1); categories Performance -> CachyOS, Gaming -> Bazzite, Security -> Kali. Catalog cards, fact panels, docs links and media (CachyOS Simple Icons logo, Bazzite icon, Fedora/openSUSE aliases) were added for every new entry.
- **Honest boot hints.** The New virtual machine dialog now says whether an ISO boots a live desktop, an installer (Kali and Fedora Workstation) or a live desktop in UEFI mode (Bazzite) instead of the old one-size-fits-all “Boots the live desktop” line. Fedora’s catalog description matches its observed installer-first behaviour.

**Honest gaps:** elementary OS remains unresolved (its official site only returns expiring token links, and no stable direct HTTPS ISO URL was found); Fedora Workstation 45 reached the installer’s boot-loader step but its installed desktop and post-install distro were not observed in this test window; installer/live ISO sessions still show “Guest agent is not answering yet” until an OS is installed inside the VM.

Also included: version **0.13.0** across the app, Cargo, Tauri, package files, in-app fallbacks, release workflow notes and What’s New / release notes data.

**Verification for v0.13.0:** 124 Rust tests pass (+1 ignored live vendor-checksum test passes), `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `npm ci`, `npm run build`, `npm audit` 0, `cargo audit` 0 vulnerabilities / 0 unignored warnings, online catalog validation 15/15 URLs OK, guest helper `py_compile` and secret scan (399 files) all pass. Real debug-app Playwright/CDP checks covered the catalog (15 of 15 cards, UEFI badge, Gaming/Security purpose and category filters, Bazzite detail page with UEFI boot badge), reuse-cached image confirmation and Create & Start for all six new distros, and zero console errors. CI run `53163579962` passed on commit `3f86661`; Release workflow `53164341010` built and published all 8 signed v0.13.0 assets, with public manifests and asset HEAD checks passing. Local unsigned release artifacts are recorded in `docs/release.md` and `docs/PLAN.md`.

## What is new in v0.12.0

Another roadmap pass: **5 more items shipped** (3 partial items completed plus 2 planned items) - the checklist is now **94 done, 4 partial and 52 planned** of 150:

- **Exact size before installing an app (item 29, completed).** Apps now checks a real apt resolve first (`preview_app_install` using `sudo apt-get install --assume-no`, because newer apt 3.x hides the size summary in `--simulate`) and shows exactly how much will be downloaded and installed: “This needs about 89 MB to download. This needs about 390 MB inside Linux; 51.9 GB free.” Already-installed packages say no download is needed, and packages missing from the machine's repositories stop before install with a clear error toast. Packs confirmations and cards use the same “This needs about X inside Linux; Y free.” wording.
- **App catalog check (item 34).** **Apps → Check catalog** refreshes the machine's package lists with `apt-get update` and checks every catalog package name with `apt-cache show`, showing a dismissible result banner and toast. On Workbench (Debian 13) it reported the one package name not in the repositories (`anki`), so broken installs are caught before you try.
- **“What does this mean?” glossary (item 5, completed).** A new offline plain-language glossary explains 17 technical terms with an **In plain words** definition and a highlighted **Why this matters** sentence. Small `?` buttons sit beside key labels in Tune and Settings; the glossary also opens from the command palette. Nested dialogs now close one at a time with Escape.
- **This PC's update history (item 101, completed).** Settings → Release notes has a **This PC's update history** tab. Installed app updates and Engine/Workbench content updates are recorded locally in `update-history.json` (newest first, max 50) with version, date, channel, verified signature and release notes.
- **Reuse images you already downloaded (item 42).** Distros cards and detail pages show an **On this PC** badge and a **Reuse cached** action when the image is already in the shared cache; confirming creates another machine from the cached copy with no download. The Library picker shows the same state and drops the download from its size estimate.
- **Fixes found while verifying.** A Packs space-warning unit bug could flag a Pack as too big when plenty of room was free; Packs and Apps now compare MB to MB correctly. Apps also shows the missing-package reason instead of proceeding when preview says a package is unavailable.

Also included: version **0.12.0** across the app, Cargo, Tauri, package files, in-app fallbacks, release workflow notes and What's New / release notes data.

**Verification for v0.12.0:** 123 Rust tests pass (+1 ignored live vendor-checksum test), `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `npm run build`, `npm audit` 0, `cargo audit` 0 vulnerabilities / 0 unignored warnings, catalog validation, guest helper `py_compile` and secret scan all pass. Live Playwright/CDP checks covered the tailored What's New 0.12.0, glossary from Tune/Settings/palette with nested-dialog Escape, Release notes history empty and seeded states, Check catalog live on Workbench, Blender and Anki install confirmations, cached-image badges/confirmation in Distros and detail pages, Packs Containers confirmation with no false warnings, VM stop, and release app checks with zero console errors. Release artifacts and helper were rebuilt for 0.12.0.

## What is new in v0.11.0

Another roadmap pass: **9 more items shipped** (4 partial items completed plus 5 planned items) - the checklist is now **89 done, 7 partial and 54 planned** of 150:

- **Guided shared-folder demo (item 11).** Learn → **Try the shared folder** writes `hello-from-windows.txt` into the Windows AnyOS folder and pushes it into `~/AnyOS` inside the running Linux machine, then writes `hello-from-linux.txt` inside Linux and collects it back to Windows. Verified live on Workbench in both directions.
- **Did you know? tips everywhere (item 14, completed).** Tips now appear in loading states (splash, page loading, setup progress), empty search/filter results (Apps, Packs, Catalog) and Learn as well as the existing Apps/Packs tips.
- **Update pack (item 18).** Installed Packs have an **Update** button (`update_pack`): refreshes package lists, upgrades only the pack's already-installed packages with `apt-get install --only-upgrade`, and streams output. Confirmation states that only changed packages download and shows the pack's full download/disk size. Verified live: Starter essentials update finished with “pack is up to date”.
- **Per-pack uninstall options (item 20).** Remove opens a modal with **Keep shared dependencies** (safe default, no `autoremove`) or **Deep clean** (also runs `apt-get autoremove`); audit records which mode was used. Verified live: Starter essentials removed keeping shared dependencies (marker gone, pre-existing packages kept) and reinstalled; both script modes and marker cleanup are unit tested.
- **Hardware-aware Pack recommendations (item 26, completed).** Suggestions now combine this PC's RAM, CPU threads and host free disk with the machine's memory, free space inside Linux and installed packs - e.g. `Good fit for this 32-thread / 32 GB PC` - and still suggest Lite when needed. An inline warning also appears if the selected variant needs more space than is free.
- **Library app shortcuts (item 27).** Running machine cards show shortcuts for GUI apps installed through AnyOS; clicking launches the app on the Linux desktop and opens the display. Verified live with Meld (`/usr/bin/meld` running).
- **Offline Help Center (item 106).** New **Help Center** button in the sidebar and command palette: 12 bundled, searchable guides with grouped categories and an article reader covering setup, machines, shared folders, apps, packs, ports, terminal, backups, GPU, AnyOS Build, troubleshooting and privacy. Verified search, article navigation and Escape close.
- **First-command milestone (item 149, completed).** **Shell starter** now unlocks when you actually type a first command in a terminal (`terminal.command` recorded on the first newline per session), not merely when the terminal opens. Verified live.
- **Personalised What's New (item 150, completed).** The update tour is filtered to what this PC has installed/running, with a **Tailored to this PC** banner and a pointer to full Release notes; new users see a beginner-focused highlight instead. Verified live.

Also included: **Packs** inline disk warning, **Help Center** CSS/responsive layout, version **0.11.0** across the app, Cargo, Tauri, package files, in-app fallbacks and release workflow, and updated What's New / release notes data.

**Verification for v0.11.0:** 120 Rust tests pass (+1 ignored live vendor-checksum test), `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `npm run build`, `npm audit` 0, `cargo audit` 0 vulnerabilities / 0 unignored warnings, catalog validation, guest helper `py_compile` and secret scan all pass. Live Playwright/CDP checks covered Help Center, tailored What's New, Catalog empty tip, Learn share demo round-trip files in guest and host, Library Meld shortcut, Pack update, Remove modal + keep path + reinstall, hardware-specific recommendation and the first-command milestone with zero console errors. Release artifacts and helper were rebuilt for 0.11.0.

## What is new in v0.10.0

The next batch from the 150-item roadmap - **15 more items shipped and verified**, bringing the checklist to **80 done, 11 partial and 59 planned**:

- **Contextual help (item 6).** Every main screen header has a **Help** button that opens the matching section of the offline Learn page (`#/learn/<topic>`) and briefly highlights it.
- **First-run PC check (item 8).** A four-step wizard automatically opens once on a new install (and reopens from **Check this PC** in the Library picker). It explains this PC's RAM, processor threads and free disk with live values, then shows the recommended machine size (8 GB / 8 vCPU / 64 GB on this laptop) without changing anything.
- **Find a Linux alternative (item 23).** Apps → **Linux alternatives** searches an offline guide of 22 Windows apps and aliases (Office, Photoshop, Chrome, Outlook, Teams, Docker, WSL, Steam, Task Manager, …) and lists native Apps-catalog, Flatpak, Pack, built-in or web options, with **Show in Apps** shortcuts where relevant.
- **Flatpak + Flathub in one click (item 30).** On apt-based running machines, Apps shows a Flatpak strip that checks status (`flatpak_status`) and installs Flatpak plus the public Flathub remote (`setup_flatpak`). Verified live on Workbench: Flatpak 1.16.6, flathub remote present, UI showed **Flatpak + Flathub ready**.
- **Starter essentials pack (item 32).** A curated first toolbox (git, curl, wget, vim, nano, htop, tree, unzip, zip, jq, build-essential, Python pip/venv) at the top of Packs, suggested first for new machines; installed and marked on Workbench.
- **Open the app you just installed (item 35).** After installing a GUI app, the success toast gains an **Open &lt;app&gt;** action (`launch_app`) that finds the live desktop's DISPLAY/XAUTHORITY/D-Bus environment and launches the app. Verified with Meld: toast action reported “Meld is opening on the My Linux PC desktop.” and `pgrep` found `/usr/bin/meld` running.
- **Distro filters and sorting (item 37).** Distros now has Family, Desktop, Difficulty, Purpose and Sort (featured, name, size ascending/descending, difficulty) controls, a visible result count and Clear filters.
- **Best for beginners + compatibility badges (items 38, 39).** Cards and distro pages show difficulty, **Best for beginners** badges and five compatibility pills (Agent, Files, Clipboard, Resize, Snapshots) driven by honest local metadata for cloud images versus installer ISOs.
- **Custom ISO auto-detection (item 40).** Pasting an ISO URL makes Add a distro suggest name, version, family and desktop (Ubuntu, Mint, Pop!_OS, Debian, Fedora, Nobara, Bazzite, Alpine, Rocky, AlmaLinux, CachyOS, Arch, Kali, openSUSE, Manjaro, MX) with one **Use suggestions** click; verified with an Ubuntu 24.04.2 desktop URL.
- **Release notes viewer and signing details (items 109, 119).** Settings → Updates now links to an in-app **Release notes & update history** viewer (v0.10.0 back to v0.5.0 plus Engine/Workbench content notes, also in the command palette) and shows the verified **Minisign Ed25519** updater key ID `AD8CB2CB55CC8F1D` from `tauri.conf.json` (`update_signing_info`, unit tested).
- **Guest port auto-preview (item 132).** While a machine runs, AnyOS polls listening guest ports and offers common dev servers (3000, 3001, 4173, 4321, 5000, 5173, 5500, 8000, 8080, 8888) in a toast with **Open preview**, which adds a loopback forward and opens the browser. Verified with `python3 -m http.server 8000`: toast appeared, forwarding rule added, `http://127.0.0.1:8000` returned 200.
- **Interactive lessons (item 144).** Learn → **Your first hour** steps are checkable, persisted locally, with a progress bar, count and **First hour complete** badge.
- **Explain commands and errors (item 145).** The terminal toolbar has an **Explain** button that sends selected text to Linux Coach, and every error toast automatically gets an **Explain** action that prefills Coach's input and explains the message.

**Verification for v0.10.0:** 119 Rust tests pass (+1 ignored live vendor-checksum test), `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `npm run build`, `cargo audit` 0 vulnerabilities / 0 unignored warnings, `npm audit` 0, catalog validation, guest helper `py_compile` and secret scan all pass. Playwright over WebView2 CDP verified the first-run PC wizard, Help navigation/highlight, interactive lesson progress, catalog filtering/sorting/badges, ISO auto-detection, Linux alternatives, release notes, signing panel, Flatpak setup, Starter essentials install, Meld install + Open action, port auto-preview, terminal Explain, toast Explain and the v0.10.0 build. Repo docs: [docs/ROADMAP.md](docs/ROADMAP.md) and [BUILD_LIST.md](BUILD_LIST.md) are updated with the new statuses.

## What is new in v0.9.0

A reliability, security and polish release on top of the Library-first setup and AnyOS Build work above:

- **Dependency security clean-up.** `zip` 2.6.1 -> 9.9.0 closes all three GitHub Dependabot alerts (GHSA-m665-v7pm-7grj critical, GHSA-q7v9-x93c-xqv3 high, GHSA-8hxf-qr8p-62x4 moderate); `serde_json` 1.0.157, `serde` 1.0.230, `zbus` 5.19.3, `zvariant` 5.15.2 and `field-offset` 0.3.8 were refreshed; deprecated `serde_yaml` was replaced with the maintained pure-Rust `serde-saphyr` 3.2.0; and the declared Rust version now matches the dependency MSRV (1.94). `npm audit` reports 0 vulnerabilities and `cargo audit` reports 0 vulnerabilities and 0 unignored warnings (see `.cargo/audit.toml` for the one documented Tauri optional-dependency note).
- **Builder can no longer hang a capturing caller.** On Windows, QEMU started by `anyos-build` used to inherit the caller's stdout/stderr pipes, so `subprocess.run(..., capture_output=True)` or an agent harness could wait forever after the CLI exited. The builder now starts the engine with `CreateProcessW` and `bInheritHandles = FALSE`; a piped `build --json` from a stopped builder returns exit 0 in about 16 s.
- **Simpler dependency graph.** The single-instance guard is now built in (`src-tauri/src/single_instance.rs`), removing `tauri-plugin-single-instance` and its Linux D-Bus stack from the dependency graph. Dates use the maintained `time` crate, and `fatfs` no longer enables its unused `chrono` feature. A second launch still exits in under a second and focuses the running window.
- **Hardening from real failure modes.** YAML build recipes reject unknown fields and wrong versions; rolling distro checksum fallback handles BSD lists, bare-hash sidecars and versioned `*-CHECKSUM` files from mirror listings; agent config writes are atomic with unique backups; `anyos-build doctor` separates blockers from warnings; the Library picker clears stale setup progress and blocks double-clicks; MCP `initialize` only negotiates supported protocol versions.
- **Latest interface stack, smaller startup.** React 19.3, Vite 8.4 (Rolldown/Oxc), TypeScript 7.1, `@vitejs/plugin-react` 6.4, framer-motion 15.1, lucide-react 1.98 and Tauri CLI 2.13.1. Screens, the terminal (xterm) and the desktop viewer (noVNC) load on demand: the initial JS bundle dropped from 1,164.89 kB (324.53 kB gzip) to 278.86 kB (86.61 kB gzip), with Terminal (90 kB gzip) and Display (62 kB gzip) fetched only when opened.
- **Native-feeling dialogs and keyboard accessibility.** Escape closes Backups, Tune, Ports, Add a distro, New virtual machine, What's New, the role picker and the reset confirmation; the command palette is a proper combobox/listbox with `aria-activedescendant` and returns focus to where you were; Settings wraps account fields in a real form (no more browser password warning); native controls follow the dark `color-scheme`.
- **Crash guard.** A renderer error now shows a calm panel with the error, a Copy button and a Reload button instead of a blank window. Verified live while developing this release.
- **Version 0.9.0 everywhere:** `package.json`, `package-lock.json`, `Cargo.toml`, `Cargo.lock`, `tauri.conf.json`, in-app fallbacks and release workflow defaults.

The v0.15.0, v0.14.0, v0.13.0, v0.12.0, v0.11.0, v0.10.0 and v0.9.0 release notes remain here as history. The current release is v0.16.0 (see above and [Published release](#published-release)).

## Beyond the old VM limits (v0.4.0)

These are the upgrades for the things a small Linux VM used to be bad at:

- **Storage safety net (v0.4.1).** A background watcher checks each running machine's free space every 8 seconds through the guest agent. When Linux has less than 2 GB or 6% free, AnyOS checks free space on the Windows drive holding machine data and computes an extension. Known tasks (Workbench Packs, Apps, starter kits, desktop installs) name themselves and contribute their disk estimate, with an 8 GB minimum and even-GB rounding (an 8 GB task with almost no free space asks for 10 GB); unknown tasks or downloads ask for 10 GB. A persistent dialog appears above the desktop showing the task name, free space inside Linux, free space on this PC, the suggested extension and **Extend by N GB** / **Not now** (snoozes 15 minutes). Approving runs QEMU `block_resize disk0` and grows the guest partition and filesystem online over SSH, so the task keeps running without a reboot. Stopped machines use `qemu-img resize` and finish expanding on the next boot. Host space is checked first (keeping 4 GB free for Windows), disks stop at 512 GB, and Settings has an optional **Automatic storage extension** switch (off by default) for silent extension when the host has room.
- **Resources you control.** Every machine card has a **Tune** button to change memory, processors and disk. RAM/vCPU apply on the next stop/start; disks grow (never shrink) while stopped and Linux expands the partition and filesystem on the next boot. New machines default to host-aware sizes, existing untouched installs migrate their legacy 4 GB / 4 vCPU / 20 GB defaults once, and the default Workbench machine auto-tunes once on its next start. Workbench machines get a **2 GB swap file** automatically so a burst of compilation or browser tabs does not trigger the OOM killer.
- **Containers without nested virtualization.** New Workbench images include **Podman + podman-compose + uidmap + passt + nftables + aardvark-dns**, and rootless containers run as your normal user (verified: `podman run hello-world` and a Compose file). Existing machines can install the confirm-first **Containers (Podman + Compose)** pack. A separate **Docker Engine & Compose** pack installs the real Docker daemon, CLI, Compose v2 and adds your Linux account to the `docker` group (verified: `docker run hello-world`, `docker compose version`). KVM/QEMU nested inside the Windows-accelerated VM is not supported by WHPX; containers do not need it.
- **Port forwarding.** Every machine card has a **Ports** button. Forward a Linux TCP/UDP port to this PC at `127.0.0.1:<port>`; rules apply live through QEMU's monitor (`hostfwd_add`/`hostfwd_remove`) while running and are saved for every future start (verified: a guest HTTP server on 8080 reachable from Windows, rule survives restart, removing closes it). Forwarders bind loopback only and reject internal ports, collisions and other machines' reserved ports.
- **Real backups.** Restore points are now multiple named offline snapshots (create/list/restore/delete) for quick rollback. **Full backups** write a compact standalone copy of the whole disk, seed and settings to the visible `AnyOS\Backups` folder — they survive deleting or resetting the machine and **Restore** creates a new machine from them (verified end to end: backed up 2.4 GB, deleted the original machine, restored as a new running machine with files kept). The old single `anyos-restore` snapshot is still recognized.
- **GPU & CUDA.** A new **GPU & CUDA** screen detects your NVIDIA GPU (name, free/total VRAM, driver, CUDA version), installs a private CUDA Python environment on request (pinned + SHA-256-verified `uv`, Python 3.12, CuPy and minimal CUDA runtime libraries — about 300 MB download / 600 MB on disk, no admin), runs a real GPU computation check, and runs `.py` scripts from AnyOS shared folders on the GPU. Verified on an RTX 4060 Laptop GPU: CuPy result matched the exact answer. Windows does not allow passing the NVIDIA GPU into AnyOS's QEMU VM, so CUDA runs natively on Windows; the same page explains the supported **WSL2** route for Linux+CUDA and opens Windows features.
- **Missing dev tools.** New Workbench images include `pkg-config`; the **Rust & native builds** pack installs `rustc`, `cargo` and `pkg-config` (verified compiling and running a Rust program inside Workbench), and the container packs above add Docker/Podman.
- **Shared-folder hardening.** The Windows↔Linux mirror now skips heavy churn folders (`.git`, `node_modules`, `target`, `__pycache__`, `.venv`, `venv`, `.cache`, `.pytest_cache`) on both sides, so build trees and virtual environments stay in fast Linux storage. It remains a live two-way mirror, not a filesystem mount: the Windows QEMU engine has no virtiofs/9p support, so native mounting is not available.

## What is new in v0.8.0

A fifth batch of roadmap items about files, sharing and privacy — 13 items verified end to end in the debug app:

- **Offline practice machines (items 53, 111).** **Tune → Practice & privacy → Offline practice machine** puts a per-machine network kill switch inside Linux: an nftables `inet anyos_offline` table drops guest-originated traffic to the internet and LAN while allowing loopback, established/related traffic, SSH replies (so the AnyOS terminal keeps working) and IPv6 neighbour discovery. Toggling it applies immediately on a running machine (about 0.1 s) and it is re-applied on every start; the Library card shows an **Offline** chip. The Windows-side terminal, guest agent and shared-folder sync keep working, so you can still type commands and move files while Linux itself is cut off.
- **Files browser (item 62).** Machine insights has a new **Files** tab: browse the Linux filesystem over SSH (starts in the home folder), preview text files up to 64 KB (binary files are flagged instead of shown as garbage), create a folder, upload a Windows file, download to a path you pick, rename and delete (confirm-first). Writes are limited to the Linux account's home folder.
- **Sharing controls, activity, health and transfers (items 63, 64, 74, 75).** The new **Sharing** tab (and per-machine `sync_*` fields) adds Pause/Resume, a 2–60 s check interval, a skip list of extra folder/file names, and **Sync now** (which nudges the loop immediately). Each sync that changed something is logged (`sync-log.jsonl`, newest 200 kept: sent, received, deleted, conflicts, bytes, errors, duration) and the last 20 show newest-first. **Shared-folder health** checks the Windows folder is writable and, while Linux runs, that SSH, the guest helper and `~/AnyOS` inside Linux all answer, with a one-click **Repair folder**. **Send files to another machine** lists this machine's shared files and copies the chosen ones into another machine's shared folder under `from-<machine>/` — they appear in its `~/AnyOS/from-<machine>/` on the next sync.
- **Send to PC (item 67).** At boot AnyOS installs `/usr/local/bin/anyos-send-to-pc` and a **Send to PC (AnyOS)** Thunar right-click action: select files in Xfce's file manager and choose it, and they are copied into `~/AnyOS/From Linux` (with a timestamp if a name exists) where folder sync carries them to Windows, with a desktop notification.
- **Clipboard history with privacy rules (items 70, 118).** Text copied through the AnyOS clipboard bridge is remembered in a local history (newest 30, `clipboard-history.json`) shown in Settings → **Clipboard & privacy** with age, copy-back and Clear history. Entries are forgotten after 5 minutes by default (1/5/15/30/60 minutes or never), and text that looks like a password, token, API key or private key is never written to history at all.
- **Ephemeral machines and secure delete (items 112, 120).** An **Ephemeral machine** resets to a fresh copy-on-write overlay from the base image on every shutdown (and via **Reset disk now** while stopped); shared-folder files are kept on Windows and re-synced into Linux. Deleting a machine can tick **Securely erase the disk** to overwrite its disk files with random bytes before removal (audit-logged).
- **Secret warnings (item 125).** Backups now state clearly that full-disk backups and home-folder archives are not encrypted and can contain saved passwords, browser logins, SSH/GPG keys and tokens; Settings → Maintenance Center explains that exported config is cleaned (passwords, tokens, keys removed) and that full-disk copies belong to Backups.
- **Honest notes.** Offline mode is an in-guest nftables policy (AnyOS Workbench includes nftables); the SSH session that turns it on is kept alive with a source-port-22 allow rule so the terminal is never cut off. The Send to PC Thunar action was verified through the installed helper and the generated `uca.xml` rather than clicking the menu in Xfce. Secure erase is a single overwrite pass on the host-side disk files; SSD wear-levelling is outside AnyOS's control. The sync activity log records per-tick counts, not per-file history.

The [roadmap](docs/ROADMAP.md) now records **13 shipped in v0.8.0, 11 in v0.7.0, 10 in v0.6.0, 15 in v0.5.1, 11 in v0.5.0, 5 earlier, 13 partial, 72 planned** (150 total).

Screenshots from the verified debug build: [Library chips](docs/media/v08-library-chips.png), [Practice & privacy in Tune](docs/media/v08-tune-privacy.png), [Files tab](docs/media/v08-insight-files.png), [Sharing tab](docs/media/v08-insight-sharing.png), [sync activity](docs/media/v08-insight-sharing-activity.png), [Clipboard history](docs/media/v08-settings-clipboard.png), [secret warnings in Backups](docs/media/v08-backups-secret-warning.png) and [in Maintenance Center](docs/media/v08-settings-secret-warning.png).

## What is new in v0.7.0

A fourth batch of roadmap items focused on graphics, power and responsiveness — 11 items verified end to end in the debug app:

- **Performance modes (item 78).** **Tune** now offers three performance modes that fill in a CPU/RAM preset for this PC and set the graphics policy: **Low** (up to 2 vCPU and 4 GB, software VNC, guest compositing off, auto-fit capped at a 1280x800 pixel budget), **Balanced** (the host-recommended CPU/RAM on software VNC with compositing off — the default) and **High** (more cores and memory, up to 8 vCPU and 12 GB, Xfce desktop compositing on, and **Hardware 3D** when Display & 3D is Auto, with automatic VNC fallback).
- **Hardware 3D made reliable (item 76).** The opt-in GL presenter (virtio-vga-gl + virgl) had been unstable because AnyOS could embed the wrong SDL window after the first-open dialog, the SDL window was sized in logical pixels under display scaling, and SDL re-sized it after a guest resolution change. AnyOS now always selects the real `QEMU (<machine>-0)` window, runs SDL in physical pixels, re-asserts the window geometry every 600 ms (`gl_fit`) and hides QEMU's helper console windows. On the test RTX 4060 laptop the desktop filled the whole 2560x1535 display area at 1704x1016, survived a modeset to 1280x800 and focus-away/back cycles, and kept repainting. Hardware 3D stays opt-in (Tune → Hardware 3D, or High performance mode with Auto); software VNC remains the default and the automatic fallback.
- **What can this PC run? (item 77).** The **GPU & CUDA** page now gives per-app guidance built from the detected GPU, its VRAM, the driver's CUDA version and the host CPU count: AI/ML with CUDA, Blender, FreeCAD/KiCad/OpenSCAD, 3D games/Steam, video editing and everyday work each get a verdict, where to run it (Windows, WSL2 or AnyOS Linux), a plain explanation and numbered steps.
- **Power-aware pausing (items 82, 83, 95, 93).** Settings → **Power & performance** shows the live power source and adds: **Pause machines while I'm away** (on by default, 10 minutes, 1–120) — running machines pause when the AnyOS window has been minimised or in the background and resume the moment AnyOS is back in front, while a manual pause stays paused and **Keep running while I'm away** turns the automatic pause off; **Pause on battery power** (off by default) — machines pause while Windows runs on battery with a notice and resume when the charger is connected (desktops without a battery are unaffected); **Quiet mode** (off by default) — engines run at below-normal priority, automatically too while Windows Battery Saver is on; and **Host-load guard** (on by default) — when other Windows apps hold the PC above 85% CPU for about 12 seconds, engines drop to below-normal priority with a notice and return to above-normal once load falls below 65%.
- **Everyday polish (items 85, 48, 51, 89).** **Preload Workbench when AnyOS starts** (off by default) starts the default Workbench in the background so Open attaches in under a second. The desktop toolbar has a **Machine sound** popover to mute or set the Linux volume (PulseAudio over SSH). The AnyOS window remembers its size and position between launches (clamped to the current monitor). **Restore points to keep** keeps only the newest N restore points when a new one is saved, so the disk does not keep growing.
- **Honest notes.** Battery transitions were verified with the debug-only fake power source (`fake-power.txt` / `ANYOS_FAKE_POWER`) plus the real Windows power status; the load guard was verified with a deliberate host CPU hog, and quiet-mode/Battery Saver priority changes on the real engine process. Hardware 3D was verified on this RTX 4060 laptop; other GPUs may still fall back to VNC, which is automatic and recorded in Tune. High performance mode simply follows the live Windows display arrangement when Display & 3D is `Auto`; Low and Balanced always use VNC. Hardware 3D ignores clipboard paste from the AnyOS toolbar (the VNC presenter carries it).

The [roadmap](docs/ROADMAP.md) now records **11 shipped in v0.7.0, 10 in v0.6.0, 15 in v0.5.1, 11 in v0.5.0, 5 earlier, 13 partial, 85 planned** (150 total).

Screenshots from the verified debug build: [GPU guidance](docs/media/v07-gpu-guidance.png), [Performance modes](docs/media/v07-tune-performance-modes.png), [Hardware 3D in High mode](docs/media/v07-hardware3d-high-mode.png), [Machine sound popover](docs/media/v07-audio-volume-mute.png), [Power & performance settings](docs/media/v07-settings-power.png) and [restore-point retention](docs/media/v07-backups-retention.png).

## What is new in v0.6.0

A third batch of roadmap items about seeing what a machine is doing, proving it works, and fixing it safely — verified end to end in the debug app:

- **Machine insights (items 79, 80, 94, 108).** Every running machine card now shows a health badge — **Healthy**, **Needs attention** or **Problem** with the first reason — and a new insights button opens four tabs. **Performance** draws live history sparklines for Linux CPU, memory, swap, disk and network (from the guest agent's new `/metrics` endpoint, agent v3) and for Windows CPU/RAM plus the emulator process CPU and RAM (Windows APIs, no PowerShell or WMI). **Why is this slow?** samples those figures and explains what could be slowing things down in plain words — hardware acceleration and software fallback, the software-rendered display, vCPU/RAM compared with this PC, guest CPU load, low memory or swap use, disk headroom and Windows pressure — with buttons for Windows features, Tune, Processes or Storage. **Run benchmark** measures one core, all cores (up to 8 workers), disk write and disk read inside Linux, scores each out of 25 with an Excellent/Good/Fair/Slow rating, and suggests tuning changes for this PC. The **Processes** tab lists the 40 busiest Linux processes (PID, CPU, memory, RAM, running time, arguments) and stops one after an inline confirmation (`SIGTERM`); systemd, sshd, Xorg, the panel and the agent are protected.
- **Storage dashboard and virtual disk health (items 87, 90).** The **Storage & disk** tab shows the Windows drive's used/free space, every machine's on-disk size versus its virtual size (from `qemu-img info`), its backing image and shared-folder size, every image with current/in-use/unused badges, and the engine, previous engine, downloads and backups sizes. **Check disk** runs `qemu-img check` on a stopped machine's overlay, reports errors, leaked clusters and corruptions, and **Repair disk** runs `qemu-img check -r all` after confirmation (audit-logged). Running machines show live usage and ask to stop before a full check.
- **Self-test, Fix/Re-run and component repairs (items 98, 103, 105).** **Run self-test** (in insights → Self-test or Settings → Self-check) checks the engine, Workbench image, setup content, WHPX, Windows disk space, the machine disk and backing chain, the display stream, the guest agent, a real shared-folder round-trip (Windows → Linux and Linux → Windows probe files, always cleaned up), Linux networking (DNS/UDP probe to the QEMU gateway plus default route) and configured port forwards, with a clear pass/warn/fail/skip result per step; the last report is saved to `selftest-last.json`. Settings → Self-check now has **Re-run** on every row and **Fix** on repairable rows (data folder, engine, Workbench, setup content, machines, shared folders) plus a new **Shared folders** check. **Repair a component** repairs one thing at a time: engine or Workbench (re-downloaded, SHA-256 verified and reinstalled; refused while a machine runs), the guest agent (reinstalled over SSH and waited for on `/health`), or shared folders (recreated on Windows, permissions fixed in Linux, probe file written).
- **Safe mode (item 104).** A stopped machine can start in **Safe mode** from its card: shared-folder sync, port forwards, audio, the agent install/sync and starter extras are skipped, the software display is used, and a Safe mode pill shows on the card and desktop toolbar. Everything returns on the next normal start.
- **Honest notes.** Disk repair was verified on a healthy disk and its parser is unit-tested, but it was not exercised against a deliberately corrupted overlay. The Workbench and engine repair paths were exercised live; the "no agent yet" and "memory pressure" health states were observed live. If the window reloads while a repair is re-downloading content, AnyOS keeps an existing installation in the Library (it does not fall back to first-run setup) and repair runs are exclusive so two downloads never share the same chunks.

The [roadmap](docs/ROADMAP.md) now records **10 shipped in v0.6.0, 15 in v0.5.1, 11 in v0.5.0, 5 earlier, 16 partial, 93 planned** (150 total).

Screenshots from the verified debug build: [machine insights](docs/media/v06-machine-insights.png), [processes](docs/media/v06-insights-processes.png), [storage & disk](docs/media/v06-insights-storage.png), [self-test](docs/media/v06-insights-selftest.png), [self-check Fix/Re-run](docs/media/v06-selfcare-fix.png), [component repairs](docs/media/v06-repair-components.png), [health badge on the card](docs/media/v06-library-health.png), [Safe mode desktop](docs/media/v06-safe-mode.png) and [what's new](docs/media/v06-whats-new.png).

## What is new in v0.5.1

A second batch of roadmap items, verified end to end in the debug app:

- **Keyboard shortcut sheet (item 13).** Press **F1** or **Ctrl+?** anywhere in the app shell (or pick it from the command palette) for a two-column cheat sheet covering AnyOS and the Linux desktop inside it.
- **Terminal power tools (items 57, 58, 59).** The terminal toolbar now has **Search** with a match counter and F3 / Shift+F3 navigation, **Copy**, **Copy all**, **Paste** (through a native Windows clipboard bridge, so no browser permission prompt appears), font zoom (Ctrl++ / Ctrl+- / Ctrl+0, 9-28 px) and four persisted themes (Dark, Midnight blue, Light, High contrast). **Snippets** stores safe reusable commands with five built-in examples plus custom ones; every **Run?** first explains the command and only sends it to the active shell after confirmation. Ctrl+Shift+T / Ctrl+Shift+W add and close tabs.
- **Ports that find themselves (items 60, 61).** The Ports dialog lists TCP servers listening inside Linux (from `ss`, filtered to your own services) and gives each a **Forward & open** button that adds the forward live and opens `http://127.0.0.1:<port>` in the Windows browser. Common dev ports now include 3000, 3001, 5173, 4173, 5000, 8000, 8080, 8888, 5432 and 6379.
- **Home folder archive and disk compaction (items 73, 86).** The Backups dialog can archive the Linux home folder to `AnyOS\Backups\home-<machine>-<stamp>.tar.gz` while running (skipping `~/AnyOS`, caches and heavy build trees), and **Compact disk** on a stopped machine rewrites the overlay with compression, keeps its backing file, passes `qemu-img check` and reports the reclaimed space (verified: 140.9 MB to 7.9 MB, machine rebooted cleanly).
- **Cleanup assistant, diagnostics bundle and problem report (items 88, 99, 110).** Settings scans for old downloads, unused images (protecting the current Workbench image and every overlay backing chain), orphan machine folders and a previous engine copy, then deletes only what you tick and confirm. **Create diagnostics bundle** writes a local zip (`summary.json`, `diagnostics.txt`, recent QEMU start lines) with a privacy preview listing every item and excluding passwords and agent tokens; **Report a problem** gives an editable report with Copy report / Copy bundle path / Open GitHub issue.
- **Settings and machine-config export/import (item 102).** Export writes JSON containing preferences (password blanked) and each machine's configuration (resources, display mode, port forwards, profile); Import restores settings and applies matching stopped machines, reporting skipped or unmatched ones.
- **Privacy report, activity and update history, token rotation (items 117, 123, 124).** A local `audit.log` records machine power actions, terminal opens, Pack/App installs and updates, restore points and backups, update installs, cleanup, compaction, diagnostics, config changes and token rotation; Settings shows it newest first with Clear history. The **Privacy report** lists AnyOS network destinations and every local data path with sizes and confirms there is no telemetry. **Rotate token** replaces a running machine's guest agent secret and restarts the agent and folder sync (old token returns HTTP 401, new token returns 200).
- **Polish (items 14, 26, 101, 149, 150 - partial where noted).** Empty search states in Apps and Packs show "Did you know?" tips; Packs shows up to two **Suggested** badges based on free space inside Linux and installed packs and auto-selects Lite when Full does not fit; a **What's new** dialog appears once after a version change (and from Settings or the palette); Learn shows six local achievement milestones (first machine, desktop, terminal, shared file, pack, restore point/backup). Update history records install events; milestones and tips are not yet exhaustive.

The [roadmap](docs/ROADMAP.md) now records **15 shipped in v0.5.1, 11 shipped in v0.5.0, 5 earlier, 16 partial, 103 planned** (150 total).

## What is new in v0.5.0

Ten highlighted upgrades from the 150-item roadmap (the full list and honest status of every item live in [docs/ROADMAP.md](docs/ROADMAP.md)):

- **Guided onboarding (items 1, 2, 4).** The first time a machine's desktop opens, a short "What do you want to do?" launcher offers **Learn Linux, Code, Write, Study, Build** and **Tinker**. Picking one writes starter files into the shared folder (`~/AnyOS/Starter` inside Linux: cheat sheet, Python/Bash/HTML, letter template, study plan and flashcards, C/Makefile/Arduino sketch, tinker projects) without overwriting existing files, and remembers the role. Inside Workbench, a dark Tkinter **AnyOS First Steps** checklist opens once on first login (and from the Desktop / Applications menu any time): open Firefox, open Terminal, open Files, share a file with Windows, and save a restore point. Progress is saved in `~/.config/anyos/checklist.json`; the shared-file and restore-point steps tick themselves when a file appears in `~/AnyOS` or a restore point/backup is saved in AnyOS. New Workbench builds bundle `python3-tk`; older machines get it installed over SSH the first time they start with v0.5.0.
- **Apps catalog lifecycle (items 16, 17).** **Apps** now has **Install**, **Update** (`apt-get install --only-upgrade`) and **Uninstall** on every card, matching Packs. Install records live inside the guest (`~/.local/share/anyos/apps/<id>.list`) and record only packages that were missing before the install, so installed state survives restarts and Uninstall removes only what AnyOS added - base-image tools are always kept. Confirmations show the packages and the machine's current free space before anything is downloaded.
- **Pack Lite and Full variants (item 25).** Seven large packs - Data & AI, Game development, 3D/CAD/PCB design, Arduino & electronics, Video & streaming, Home server and Study & notes - now offer a **Lite** edition with fewer packages, lower download and smaller disk footprint alongside **Full** (for example Data & AI Lite is Jupyter + pandas at 105 MB instead of 155 MB; Video & streaming Lite is HandBrake at 25 MB instead of OBS + Kdenlive + HandBrake at 275 MB). Choose the variant on the card; sizes and package chips update before install, and the confirmation names the variant and warns when free space is below its disk estimate.
- **Auto-fit guest resolution (item 50).** When the AnyOS display area changes size or enters fullscreen, AnyOS debounces the new size and asks the guest to switch its XRandR mode to match: it finds the desktop's DISPLAY/XAUTHORITY from the session, picks the connected output, reuses an existing mode or adds a modeline (guest `cvt` if present, otherwise a safe 60 Hz modeline generated in Rust), sets it, and reports the result. Sizes are clamped to 2560x1440 and rounded to multiples of 8. A Settings toggle controls it; guests without XRandR keep their own resolution. Verified live: VNC canvas 1704x1064 with the guest at 1704x1064, and GL display 1704x1016 with the guest at 1704x1016.
- **Terminal tabs and split panes (item 56).** The terminal is now a workspace: up to **8 tabs**, each with up to **4 panes** split right (side by side) or down (stacked). Every pane is its own SSH PTY shell, with its own status dot, reconnect and close buttons; hidden tabs stay alive, each pane fits its own size (verified: 222 columns single -> 110 columns side by side -> 222x15 when stacked) and closing a tab closes only its shells. Ctrl+K stays reserved for the shell while the terminal is focused.
- **Per-machine display & 3D mode (item 76, preview).** **Tune** on every machine now has **Display & 3D**: **Auto (software-safe)** (the default, reliable VNC display with clipboard sharing), **Hardware 3D** (native GL window: `virtio-vga-gl` + `sdl,gl=on` with virgl, embedded as an owned top-level window) and **Compatible (VNC only)**. Startup checks that the SDL presenter window actually appears and automatically falls back to VNC if GL cannot start, recording the reason on the machine. Hardware 3D is an opt-in preview: on the test RTX 4060 host it started, showed the Xfce desktop and reported `glamor X acceleration enabled on virgl` in the guest, but the SDL/GL window could go black or stop updating after focus/modeset changes. It is therefore not the default; see [docs/ROADMAP.md](docs/ROADMAP.md) item 76.
- **Update channels and preferences (item 96).** **Settings -> Updates** has a **Stable / Beta** selector. Stable reads the signed `latest.json` from the latest stable GitHub release; Beta looks for the newest published prerelease that ships a `latest.json` manifest and falls back to Stable with a clear note when no beta exists. Preferences control checking when AnyOS starts (at most every 6 hours, manifest only), notifying when an update is available, and opt-in automatic download/install (off by default; when off nothing is downloaded until **Install** is pressed). Everything is verified with the production updater public key before installation.
- **Command palette (item 126).** Press **Ctrl+K** anywhere in the app shell (or click **Quick actions** in the sidebar) to search screens and per-machine actions - open desktop, open terminal, start, pause, stop, open shared folder. Arrow keys move, Enter runs, Esc closes; the palette stays out of the way while a terminal or VM desktop owns Ctrl+K.
- **Offline Linux Coach (item 141).** A new **Linux Coach** screen (sidebar, command palette and Learn) explains pasted errors and everyday questions using a local knowledge base of 22 topics: permission denied, command not found, apt/dpkg locks, package not found, disk full, port in use, connection refused, missing files, OOM kills, Python modules, DNS/network, Docker socket permissions, read-only filesystem, display errors, shell syntax errors, segmentation faults, text file busy, and how-tos for installing software, sharing files, updating, sudo, editing files and freeing space. Each answer gives a plain-language meaning, numbered next steps, copyable commands, cautions and a link to Learn. Nothing is sent over the network.
- **Roadmap for the remaining 140 items.** All 150 upgrades are tracked in [docs/ROADMAP.md](docs/ROADMAP.md) with status (11 shipped in v0.5.0, 5 shipped earlier, 13 partial, 121 planned).

Screenshots from the verified debug build: [first-steps checklist](docs/media/v05-onboarding-checklist.png), [terminal splits](docs/media/v05-terminal-splits.png), [command palette](docs/media/v05-command-palette.png), [Linux Coach](docs/media/v05-linux-coach.png), [Pack variants](docs/media/v05-pack-variants.png), [update settings](docs/media/v05-update-settings.png) and [display mode picker](docs/media/v05-tune-display.png).

## Self-check, self-repair and content updates

AnyOS is built to keep improving safely after it is installed:

- **Doctor** (`Settings → Self-check & improvement`) checks the data folder, engine, Workbench image,
  setup content, WHPX acceleration, helper tools, free disk space and every machine record.
- **Automatic repair** re-downloads and verifies missing or broken engine/Workbench content through
  the same setup pipeline, and recreates the default Workbench machine when needed. It never edits
  the app's code and never downloads in the background.
- **Independent content updates** — `bootstrap_check_updates` reads the latest published
  `bootstrap.json`. When a newer engine or Workbench is published, Settings shows what will change
  and its size; **Install update** downloads, verifies and activates it while machines are stopped.
- **Rollback-safe updates** — the previous engine runtime is kept in `runtime/qemu.previous`, and
  Workbench images use versioned filenames (`images/workbench-<version>.qcow2`) plus a
  `workbench.current` pointer. Existing machines keep their original backing file, so updating
  Workbench never corrupts a machine you already have.
- **Crash-safe downloads** — partial chunks survive restarts; SHA-256 is verified before anything is
  unpacked; corrupt staging files are discarded and fetched again automatically. Workbench images
  also pass `qemu-img check` before they are activated.
- **Engine rollback** — if an updated engine fails to start after a content update, AnyOS
  automatically tries the previous runtime kept at `runtime/qemu.previous` before reporting a failure.
- **Guest self-healing** — the in-guest agent is reinstalled automatically if it stops answering,
  and start-up mode falls back through WHPX variants to software emulation if hardware
  acceleration is unavailable.

## What is in AnyOS Workbench

Workbench is a prebuilt Linux image hosted as a content pack — not assembled by running package managers on the user's first boot. The build script is [`scripts/build-workbench.sh`](scripts/build-workbench.sh).

- **Desktop:** Debian 13 (Trixie), Xfce, LightDM autologin, a single clean full-width top panel (Applications menu, window buttons, status tray, clock, session controls, show desktop), desktop icons, file manager, terminal.
- **Internet and office:** Firefox ESR, Thunderbird, LibreOffice, Evince, archive manager.
- **Development:** Git, GCC/G++, make, CMake, GDB, Python 3 with pip/venv/numpy/matplotlib, Node.js + npm, Go, SQLite, pkg-config, Podman + podman-compose (rootless containers with uidmap and passt), vim, nano, tmux, ripgrep, jq.
- **Media and graphics:** GIMP, Inkscape, Krita, FFmpeg, VLC, Audacity, ImageMagick.
- **Learning and tinkering:** ARM and AVR cross-toolchains, avrdude, pyserial, networking tools, Wireshark CLI, Nmap.
- **Sound:** virtual Intel HDA sound card with PulseAudio; the mixer and default sink are unmuted at login (75%) so Firefox/YouTube, music and video play through Windows' default output. Existing 0.3.0 Workbench images get PulseAudio installed/started automatically on the next VM start.
- **Utilities:** KeePassXC, FileZilla, Remmina, GParted, Timeshift, archive tools, offline starting guide.
- **Guest agent:** health, notices, shared-folder sync and self-healing.

**Packages in the image are curated for size.** The build trims non-English translation catalogs and package docs (keeping every copyright file), clears APT caches, runs `fstrim` before flattening and compresses with 2 MiB zstd clusters. v0.3.1 measured 1.78 GiB; v0.4.0 adds Podman/podman-compose/uidmap/passt/nftables/aardvark-dns/pkg-config while staying under GitHub's 2 GiB asset limit (checked by the build script). v0.5.0 adds `python3-tk` and the First Steps checklist helper/autostart files: 1,976,901,632 bytes (1.84 GiB), SHA-256 `bd9f744196ef4f91069c4df638cbe55156802a49201933f7faa04aca2443a1c0`.

**Workbench Packs** are confirm-first optional toolkits installed inside a running Workbench/Ubuntu/Debian machine, with measured download/disk sizes and a streaming log:

| Pack | Download | Inside Linux | Highlights |
|---|---:|---:|---|
| Data & AI | 155 MB | 1.0 GB | Jupyter, pandas, scikit-learn, seaborn |
| Containers (Podman + Compose) | 37 MB | 160 MB | Podman, podman-compose, uidmap, passt — for 0.3.x images and other apt machines |
| Docker Engine & Compose | 77 MB | 290 MB | docker.io, docker CLI, Compose v2, nftables; adds your account to `docker` |
| Rust & native builds | 67 MB | 299 MB | rustc, cargo, pkg-config + needed libs |
| Game development | 50 MB | 190 MB | Godot 3, SDL2, OpenAL, GL/Vulkan headers |
| 3D, CAD & PCB design | 480 MB | 2.2 GB | Blender, FreeCAD, OpenSCAD, KiCad |
| Arduino & electronics | 225 MB | 1.2 GB | Arduino IDE, KiCad, AVR/ARM toolchains, avrdude |
| Video & streaming | 275 MB | 880 MB | OBS Studio, Kdenlive, HandBrake |
| Home server | 105 MB | 390 MB | Podman, nginx, PostgreSQL, Redis |
| Security lab | 35 MB | 95 MB | Wireshark, Aircrack-ng, John, Hydra, sqlmap |
| Study & notes | 190 MB | 550 MB | Granule, GoldenDict-ng, Zim, Xournal++ |

Installed pack state is read back from the machine and survives restarts; **Remove** uninstalls only packages the pack installed (never base-image tools or packages another pack still needs). Since v0.5.0 the seven large packs also offer a **Lite** variant with fewer packages and a smaller download/disk footprint (chosen on the card before install; preview: `docs/media/v05-pack-variants.png`).

## Also included

- **A verified distro catalog** — 9 entries (7 cloud images and 2 desktop ISOs), all with official checksums and checked URLs in CI. Extra distributions can be added with an `https://` ISO link and checksum.
- **One-click machines for cloud images** — prepare an image, create an overlay disk, attach a cloud-init seed and boot. On Debian/Ubuntu families, an optional GNOME desktop install is offered with its download size shown first; other distros remain honest console images unless they are desktop ISOs or Workbench.
- **Apps catalog** — 50+ apps install inside the running machine through apt, dnf, pacman, zypper, apk or xbps, with package-name translation and explicit confirmation before anything is downloaded.
- **Apps lifecycle (v0.5.0)** - install, update and uninstall from the Apps page; install records live inside the guest, so installed state survives restarts and uninstall removes only packages AnyOS added.
- **Starter kits** — web, robotics, data, media, game development, server and CS basics for Debian/Ubuntu machines, with a clear warning that they download extra packages.
- **Shared folders** — `~/AnyOS` inside Linux mirrors a Windows folder. The agent syncs both ways every few seconds, propagates deletions, preserves timestamps and keeps a conflict copy instead of silently overwriting edits. Heavy churn folders are skipped on both sides.
- **Terminal** - real login shells with tabs and split panes (v0.5.0); each pane is its own resizable PTY with out-of-band `TIOCSWINSZ` resizing so vim/htop get `SIGWINCH`.
- **Machine health** — CPU, memory, disk free and uptime come from inside the guest.
- **Suspend and resume** — closing AnyOS pauses running machines and resumes them next time.
- **Ports** — per-machine TCP/UDP forwarding from Windows loopback to Linux, live-applied and persistent.
- **Restore points and full backups** — named in-disk snapshots plus standalone compressed backups in `AnyOS\Backups`, restorable as a new machine.
- **Machine insights (v0.6.0)** — health badges on machine cards, live CPU/memory/disk/network graphs for Windows and Linux, "Why is this slow?" diagnostics, an in-guest benchmark with tuning advice, and a guest process monitor with confirm-first Stop.
- **Storage, disk health, self-test and repairs (v0.6.0)** — storage dashboard (actual vs virtual disk use, images, caches, backups), `qemu-img` virtual-disk check and repair, end-to-end self-test, per-check Fix/Re-run in Self-check, per-component repair for engine, Workbench, agent and shared folders, and a Safe-mode start.
- **GPU & CUDA** — native Windows GPU detection, managed CUDA Python environment, GPU test and shared-folder script runner; per-app "What can this PC run?" guidance (v0.7.0); honest WSL2 guidance for Linux CUDA.
- **Performance modes, Hardware 3D and power tools (v0.7.0)** — Low/Balanced/High performance modes in Tune; a reliable opt-in Hardware 3D (virgl) presenter with VNC fallback; automatic idle pause/resume, pause on battery, quiet mode and host-load guard; optional Workbench preload at launch; Linux volume/mute popover; remembered window size and position; restore-point retention.
- **Files, sharing and privacy (v0.8.0)** — per-machine offline practice network kill switch; built-in Files browser over SSH (preview, upload, download, new folder, rename, delete); shared-folder sync controls (pause/resume, Sync now, interval, skip names), sync activity log, shared-folder health check with repair and sending files to another machine; Send to PC right-click action in Xfce Thunar; clipboard history with an auto-clear timer and a never-remember-secrets rule; ephemeral machines that reset to a clean disk on shutdown; secure-wipe disk option on delete; and clear secret warnings on backups and config export.
- **Learn** — an offline-first guide with a goal-based chooser, first-hour tasks, a command reference, glossary and curated reading.
- **Linux Coach (v0.5.0)** - offline plain-language explanations for common Linux errors and how-to questions, with copyable commands and safe next steps.
- **Settings** - account inside new machines, host-aware default RAM/CPU/disk, shared folder, auto-fit resolution, engine, and update channel/preferences (Stable/Beta, check on start, notify, opt-in automatic install).
- **No telemetry.**

## Security posture

- SSH, agent and port forwarders bind to `127.0.0.1` only; the guest is behind QEMU user-mode NAT.
- VNC is loopback-only and the WebSocket bridge requires a random per-machine token during the handshake.
- Each machine gets its own Linux account name stored in its record, its own generated password and agent token, and its own shared folder.
- Shared-folder paths are validated on both sides; guest paths with backslashes, traversal components, ignored churn folders, Windows device names or temporary suffixes are refused.
- Images and content are downloaded over HTTPS only, with SHA-256 or SHA-512 verification. The optional CUDA runtime installer downloads a pinned `uv` release and verifies its SHA-256 before extraction; it runs only on explicit confirmation.
- Backups validate IDs and metadata, stay inside `AnyOS\Backups`, and restored machines get fresh ports and tokens.
- Tauri runs with a restrictive CSP and no opener plugin; the custom open command only opens web links and AnyOS-owned folders.
- QEMU startup errors are captured and WHPX failures fall back to progressively safer modes, then TCG with software rendering.
- Guest agent authentication uses a constant-time token comparison, with request timeouts and body limits; it binds the QEMU NAT address rather than every interface.
- Updates are verified with the Tauri minisign public key. Update checks (Stable or Beta) read only signed release manifests; payloads are downloaded only when Install is pressed or when the person enables the explicit automatic-install preference.

## Requirements and honest limits

| | |
|---|---|
| OS | Windows 10 1809+ / Windows 11, x86_64 |
| CPU | x86_64 with virtualisation enabled for fast WHPX acceleration (TCG software fallback works without it, but is slow) |
| RAM | 8 GB minimum, 16 GB+ recommended; machines default to a host-aware size and can be tuned |
| Disk | Small installer; after first-run setup roughly 2.5 GB of engine + Workbench data, plus the Linux disk you create (thin-provisioned) |
| Internet | Required for first-run setup and optional downloads; not required afterwards |
| WebView2 | Preinstalled on Windows 11 and most Windows 10 PCs; the installer embeds Microsoft's small bootstrapper if it is missing |

- **GPU/CUDA inside the Linux VM** is not possible through Windows QEMU: the NVIDIA GPU is not passed through. The default display is reliable software-rendered VNC; Hardware 3D (virgl over the host GPU) is an opt-in preview in Tune (see docs/ROADMAP.md item 76). CUDA work runs on the host GPU through the GPU & CUDA page, or in WSL2 for Linux+CUDA.
- **Nested KVM** is not available inside the WHPX-accelerated VM. Containers (Podman/Docker) work and are the recommended path; Docker Compose works out of the box via the Docker pack.
- **Shared folder is a mirror, not a mount.** virtiofs/9p is not available in the Windows QEMU engine; large or churning trees should stay in Linux storage.
- **Hardware virtualisation (WHPX)** is a Windows feature; AnyOS explains how to enable it and falls back to software emulation if it is unavailable.
- The installer is not code-signed with Authenticode yet, so SmartScreen may warn on first install. Update artifacts are signed with the project's minisign key.

## Build from source

Tools: Node.js 22+ (Vite 8 also supports 20.19+), Rust (1.94+; current stable recommended), WebView2.

```powershell
git clone https://github.com/geethudinoyt/AnyOS
cd anyos
npm ci
npm run build
npm run tauri dev
```

A source checkout ships with an **empty setup manifest** (`src-tauri/resources/bootstrap.json`), because content packs are release artifacts. To run the first-run setup locally, build content packs and a manifest (see below), then point the app at the manifest:

```powershell
$env:ANYOS_BOOTSTRAP_MANIFEST = "D:\path\to\bootstrap.json"
npm run tauri dev
```

`file://` URLs in a manifest are accepted only in development builds or when `ANYOS_BOOTSTRAP_MANIFEST` is set; release builds require HTTPS.

To build and connect the agent helper too:

```powershell
cargo build --manifest-path src-tauri/Cargo.toml --release --bin anyos-build
# Installs the helper to %LOCALAPPDATA%\AnyOS\bin, detects OpenCode, Antigravity,
# Claude, Cursor, VS Code, Gemini CLI, Windsurf and Codex CLI, backs up configs
# and adds the AnyOS Build MCP server.
.\src-tauri\target\release\anyos-build.exe connect --write
# Optional health check:
.\src-tauri\target\release\anyos-build.exe doctor
```

See [docs/AGENT_BUILD.md](docs/AGENT_BUILD.md) for `anyos-build` usage, `connect`, the MCP config snippets for every client and `anyos.build.yaml` recipes.

### Content packs and the setup manifest

```powershell
# 1. Build the Workbench image (Linux host with qemu-system-x86, qemu-utils, cloud-image-utils, openssh-client)
VERSION=0.5.0 bash scripts/build-workbench.sh

# 2. Package a QEMU runtime + the Workbench image and write bootstrap.json.
#    -EngineDir points at a portable QEMU runtime folder (qemu-system-x86_64.exe,
#    qemu-img.exe, DLLs and the share\ firmware/keymap folder).
powershell -ExecutionPolicy Bypass -File scripts\build-content.ps1 `
  -Version 0.5.0 `
  -EngineDir "C:\Program Files\qemu" `
  -WorkbenchImage "dist\content-src\anyos-workbench-0.5.0.qcow2" `
  -BaseUrl "https://github.com/geethudinoyt/AnyOS/releases/download/v0.5.0" `
  -InstallManifest
```

Release builds also run `scripts/prepare-host-tools.ps1`, which downloads a pinned portable Win32-OpenSSH build into `src-tauri/resources/bin` so a clean Windows PC does not need OpenSSH preinstalled.

### Project layout

```
anyos/
├─ src/                    React UI (Library, Catalog, Apps, Packs, GPU, Learn, Settings, modals)
├─ src-tauri/
│  ├─ src/
│  │  ├─ bootstrap.rs      Automatic setup: manifest, chunked downloader, verify, extract
│  │  ├─ qemu.rs           Engine discovery, WHPX detection, host capacity, recommended defaults
│  │  ├─ vm.rs             Lifecycle, QEMU args, audio, swap, disk growth, port forwards, sharing
│  │  ├─ agent.rs          Guest agent install, sync loop (ignore rules), health, notices
│  │  ├─ backups.rs        Full standalone VM backup/restore/list/delete
│  │  ├─ safety.rs         Multiple restore points + settings reset
│  │  ├─ gpu.rs            GPU detection, pinned uv/CUDA runtime install, GPU test and scripts
│  │  ├─ packs.rs          Workbench Packs (measured sizes, confirm-first, safe uninstall)
│  │  ├─ apps.rs           Guest package-manager adapters and app catalog
│  │  ├─ display.rs        Guest XRandR auto-fit resolution
│  │  ├─ onboarding.rs     Role starter files and guest checklist install
│  │  ├─ updates.rs        Stable/Beta app update checks and installs
│  │  └─ seed.rs           cloud-init NoCloud seed builder
│  ├─ agent/               Guest agent (Python stdlib, installed into guests)
│  ├─ catalog.json         Verified distro list
│  └─ apps.json            Curated app list
├─ image/                  Workbench guest files (first-login, autostart, guide, autologin)
├─ scripts/                Content packing, Workbench build, catalog/secret checks, release helpers
├─ docs/                   PLAN.md, release.md, spike.md, screenshots
└─ .github/workflows/      CI and signed release pipeline
```

## Verified

| Test | Result |
|---|---|
| Frontend typecheck + Vite production build | ✅ |
| Rust unit tests (65) + `clippy --all-targets -- -D warnings` | ✅ |
| Catalog URL + checksum validation (9 entries) | ✅ |
| Guest agent + PTY bridge Python compile | ✅ |
| Workbench image build + SHA-256 verification | ✅ v0.3.1: Debian 13 + Xfce, 1.78 GiB zstd qcow2, `qemu-img check` clean; v0.4.0 build gated under 2 GiB |
| Actual app: first-run setup of real engine pack + real Workbench | ✅ Ready screen reached |
| Actual app: Open my Linux PC → QEMU 11.2 (WHPX) → Xfce desktop on noVNC | ✅ verified with screenshots |
| Audio fixed end to end (QEMU HDA/DirectSound + PulseAudio + unmuted HDA/sink) | ✅ WAV capture non-silent (peak 24770); real app auto-installed PulseAudio on 0.3.0 Workbench, sink at 75% unmuted, `speaker-test` passed |
| Terminal real PTY resize (out-of-band resize frames + SIGWINCH) | ✅ guest harness: 24×80 → 31×101, foreground process got SIGWINCH; shell opened live in the app |
| Workbench Packs persistence and uninstall in the real app | ✅ marker persists across navigation; Remove clears ownership and removes binaries; base tools kept |
| High-DPI / accessibility audit (900×560, 1024×640, 1280×720, 1440×900; 7 screens + Setup) | ✅ no horizontal overflow, unnamed controls or clipped setup components; window fits monitor work area |
| Resource tuning + swap + disk growth E2E | ✅ legacy 4 GB/4 vCPU migrated; Tune modal set 10 GB / 6 vCPU / 80 GB; guest reported 6 vCPU, 9.7 GiB RAM, 79G root; 2 GB `/swapfile` active |
| Containers E2E on Workbench 0.3.1 | ✅ Containers pack installed in 86 s; rootless `podman run hello-world` OK, `podman-compose -f compose.yaml up` OK; Docker pack installed in 40 s; `docker run hello-world` OK as `anyos`, `docker compose version` 2.26.1; Docker daemon active |
| Rust pack E2E | ✅ Rust pack installed in 44 s; `rustc 1.85.1`, `cargo 1.85.1`, `pkg-config 1.8.1`; compiled and ran a Rust program |
| Port forwarding E2E | ✅ added 8080 via Ports modal while running; host curl returned guest HTTP content; rule survived VM restart; removed → port closed; reserved-port error shown |
| Restore points E2E | ✅ created two named restore points on Workbench; restored older one → later file gone, earlier files kept; deleted the newer snapshot |
| Full backup + restore E2E | ✅ 2.4 GB zstd backup in 67 s under `AnyOS\Backups`; deleted original VM; restored as new machine in 3 s; guest kept `/home/anyos/backup-probe.txt`, `~/AnyOS/share-probe.txt`, 6 vCPU, 9.7 GiB RAM, 79G root, swap |
| GPU & CUDA E2E | ✅ RTX 4060 Laptop GPU detected (8 GB, driver 621.47, CUDA 13.5); app installed uv + CuPy runtime (601 MB); GPU test passed with relative error 0.0; `cuda_demo.py` from guest `~/AnyOS` ran on GPU |
| Shared-folder ignore hardening | ✅ ignored `.git`, `node_modules`, `target`, `__pycache__`, `.venv` in both directions; normal files still mirror |
| Storage alert + live extension E2E | ✅ filled Linux to 1.3 GB free; watcher alerted for My Linux PC; Extend by 10 GB closed the modal in 2 s; guest disk/root grew 64->74 GB / 63->73 GB live with no reboot and free rose to 10.8 GB; Library updated to 74 GB |
| Task-aware storage alert during a real Pack install | ✅ with Data & AI installing and Linux filled to 2.3 GB free, alert read "Installing Data & AI needs more room (about 1.0 GB inside Linux)" and suggested +8 GB; approving grew 74->82 GB live and the Pack finished Installed (Jupyter binaries + pack marker confirmed) |
| Auto-extend, Not now snooze and stopped-VM growth | ✅ Settings toggle saved `auto_extend_storage=true`; final code auto-extended 94->104 GB with no dialog; Not now stayed closed for 12 s; stopped VM extended 90->94 GB via `qemu-img` and grew root to 93 GB on next start |
| Tagged Release workflow and published assets | ✅ Run `52184798774` succeeded (Workbench 7m43s, Windows installer 11m54s); v0.4.0 published with 8 assets; public `latest.json`/`bootstrap.json` return 200 and asset sizes match |
| v0.5.0 Release workflow and published assets | Done: run `52214880789` succeeded (Workbench image + Windows installers + content pack); v0.5.0 published 2026-12-28T03:34:49Z with 8 assets; `bootstrap.json` reports 0.5.0 and component hashes match; HEAD requests to installers/engine/Workbench/manifests return 200; updater manifest notes updated to the v0.5.0 highlights |
| v0.5.1 Release workflow and published assets | Done: first run 52230821384 built the Workbench image but failed in the notes step (PowerShell `$version:` delimiter); fixed in 58c5f14 and tag re-pushed. Run 52234006449 succeeded; v0.5.1 published 2026-12-28T06:07:25Z with 8 assets; public bootstrap/latest report 0.5.1 with updated notes; HEAD 200 for all assets |
| Final v0.4.0 Workbench image E2E | ✅ 1,979,891,712 bytes (1.84 GiB, 167.6 MB under 2 GiB), SHA-256 matches `bootstrap.json`; fresh debug-app VM booted WHPX with 8 vCPU / 7.8 GiB RAM / 2 GB swap; Podman, podman-compose, pkg-config, PulseAudio/HDA present; `podman run hello-world` and `podman-compose -f compose.yaml up` both returned "Hello from Docker!" out of the box |
| Final v0.4.1 Workbench image E2E | ✅ 1,977,226,752 bytes (1.84 GiB, 170.3 MB under 2 GiB), SHA-256 matches `bootstrap.json`; booted through the debug app: Start Here includes the storage note, Podman/podman-compose/pkg-config, PulseAudio + HDA card, 2 GB swap; filling Linux to 2.3 GB free raised the alert and Extend by 10 GB grew 64->74 GB live in 1 s with free rising to 11.7 GB |
| v0.5.1 terminal tools E2E | Done: F1 opened 19-row shortcut sheet; search found both marker lines (1/2) and Esc closed; zoom changed pane 171x33 -> 159x31; theme Light persisted; Copy all + Paste worked through the native clipboard bridge with no permission prompt; custom snippet showed explanation and only ran after "Run in active shell" |
| v0.5.1 ports E2E | Done: guest `python3 -m http.server 8123` appeared under Listening inside Linux as python3:8123; Forward & open added tcp 8123->8123 live and Windows fetched the directory listing; ten dev-port presets shown |
| v0.5.1 home archive + compact E2E | Done: Backups archived home to AnyOS/Backups (14 KB tar.gz containing b2-home-marker.txt); after writing/removing 60 MB random data and stopping, Compact disk reclaimed 133.1 MB (140.9 -> 7.9 MB), qemu-img info kept the Workbench backing file, and the machine restarted with agent health OK |
| v0.5.1 cleanup + diagnostics + privacy E2E | Done: scan listed exactly 3 test items (6.0 MB) and protected the real Workbench image; Delete selected freed 6.0 MB; diagnostics zip contained summary.json, diagnostics.txt and QEMU start log with no agent token or guest password; Copy report reached clipboard; privacy report showed telemetry none; history listed 10 events |
| v0.5.1 config export/import + token rotation E2E | Done: export wrote sanitized JSON (no password/token); import restored changed settings (notify true -> false) and applied machine config (gpu auto -> native) with "Machines updated: My Linux PC"; token rotation made the old token 401 and the new token 200 |
| v0.5.1 milestones, what's-new, Packs suggestions E2E | Done: What's new 0.5.1 modal appeared once on simulated upgrade from 0.5.0 and closed saving the version; Learn showed 6 milestones (4 achieved on the test machine); Packs showed Suggested badges + free-space reason; empty search showed Did you know tip |
| v0.6.0 live metrics, processes, benchmark and slow diagnostics (items 79, 80, 94, 108) E2E | Done in the debug app (fresh data dir, downloaded v0.5.1 Workbench, WHPX, VNC): Performance tab showed guest CPU 0.1% idle / 30.5% busy, QEMU 0.78% idle to 245.7% (2.46 cores) after a benchmark, RSS 1.4 GB and host CPU/RAM; benchmark scored 67–83/100 Good (single 9–17M ops/s, 8 workers 67–107M ops/s, write 452–505 MB/s, read 4.3–9.2 GB/s); Processes listed 40 rows, stopped a `python3` busy loop ("Asked python3 (PID 2417) to stop.") and refused PID 1 and Xorg (PID 883); "Why is this slow?" reported healthy and, under a real 7% memory-pressure test, "Some slowdowns found — Linux is almost out of memory (7% free)" while the card badge turned Needs attention and back to Healthy |
| v0.6.0 storage dashboard, disk check and self-test (items 87, 90, 103) E2E | Done: Storage tab showed 48 MB on disk vs 64.0 GB virtual, backing workbench-0.5.1.qcow2 present, image 1.8 GB current + used by My Linux PC, engine 446 MB and host drive 160 GB free; disk check reported info while running and "No errors were found — the virtual disk is healthy." when stopped; self-test passed 10/1 skipped running (share round-trip 3.8–4.5 s, network DNS probe, agent 1–2 ms), 6 passed/5 skipped stopped, 9 passed/2 skipped in Safe mode |
| v0.6.0 Fix/Re-run and component repairs (items 98, 105) E2E | Done: after renaming the host share folder away, Re-run Shared folders showed the warning with a Fix button; Fix recreated the folder, repaired permissions inside Linux and returned the row to ok; Repair shared folders and Repair guest agent succeeded while running (each followed by a passing self-test); Repair engine while running was refused with "Stop My Linux PC first…"; Repair engine while stopped took 16.1 s ("AnyOS Engine was downloaded, verified and reinstalled (version 0.5.1)."); Repair Workbench result recorded in docs/PLAN.md |
| v0.6.0 Safe mode (item 104) E2E | Done: from the card, Safe mode started with `safe_mode=true`, `use_gl=false`, a Safe mode pill on the desktop toolbar and no startup warnings; configured forward 8123→18123 was not listening; a probe file written on Windows did not appear in Linux; after stopping (flag cleared) and a normal start the forward listened and folder sync worked |
| v0.6.0 checks | Done: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` 75 passed, `npm run build` (tsc + Vite), agent + PTY bridge `py_compile` and a live `metrics()` call |
| v0.7.0 performance modes and Hardware 3D (items 76, 78) E2E | Done: Low saved 3 GB/2 vCPU → VNC, guest compositing false, 1900x1080 auto-fit capped to 1336x760; High saved 12 GB/8 vCPU → Hardware 3D started (`use_gl=true`, styles fallback false), Xfce compositing true, fitted 1896x1080; Balanced 8 GB/8 vCPU → VNC, compositing false, fitted 1896x1080. Hardware 3D filled the full 2560x1535 display area after the first-open dialog, stayed filled through a modeset to 1280x800 and two focus-away/back cycles, and repainted live (magenta Tk window appeared) |
| v0.7.0 GPU guidance (item 77) E2E | Done: detected RTX 4060 Laptop GPU, 8188 MB VRAM, CUDA 13.5, 32 host threads; six app cards in the UI — AI/ML great, Blender good, CAD good, games not recommended (play on Windows), video good, everyday great |
| v0.7.0 idle, battery, quiet mode and load guard (items 82, 83, 93, 95) E2E | Done: minimised → machine paused with reason idle and came back on return (agent health OK); keep-running-while-away stayed running 80 s away; manual pause stayed paused; fake battery → paused in 2.0 s (battery toast) → AC resumed in 2.0 s (charger toast); quiet mode toggled QEMU priority below/above normal in 0.8 s / 2.4 s; fake Battery Saver lowered priority in 2.4 s without pausing; a 27-worker host CPU hog lowered priority at 14.4 s (86% CPU toast) and restored 12 s after it ended (restore toast) |
| v0.7.0 preload, audio, window bounds and retention (items 85, 48, 51, 89) E2E | Done: preload started Workbench with no click and Open attached in 0.6 s (Live); audio 75% read, 40% set, mute/unmute, UI slider 60% confirmed by backend, restored to 75%; window moved to 1500x900@(160,110) reopened at (161,110,1500,900), off-screen bounds clamped on-screen; four restore points with keep-newest-2 left two in UI and `qemu-img snapshot -l` with two `restore.prune` audit entries, Backups dialog shows the retention note |
| v0.7.0 checks | Done: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` 84 passed, `npm run build` (tsc + Vite), catalog validation, secret scan, agent + PTY `py_compile`, workflow YAML parse |
| v0.8.0 offline practice kill switch (items 53, 111) E2E | Done: toggled on in 0.1 s, guest internet (1.1.1.1:443) and LAN (10.0.2.2) timed out while SSH and guest→host sync still worked; toggled off in 0.2 s, network returned; restarting with the flag on re-applied the nftables table at boot; Tune checkbox and Library Offline chip verified live |
| v0.8.0 Files browser (item 62) E2E | Done: listed home, created folder, uploaded 30 B from Windows, previewed text, renamed, downloaded identical 30 B, detected `/bin/ls` as binary, truncated a 70 KB file to 65,536 chars, deleted folder, rejected `/etc` mkdir, `/tmp` rename and `~/..` delete, missing path error; UI browsed `~/AnyOS` and previewed a file |
| v0.8.0 sharing controls, activity, health and transfers (items 63, 64, 74, 75) E2E | Done: `skipme` exclude kept files out of Linux; pause stopped sync and Sync now refused with a message; resume at 2 s delivered the queued file; interval 999 clamped to 60; invalid excludes dropped; activity log recorded transfers (counts, bytes, ms) and UI listed 9 events; health check showed all five pills green (4 files, 70 B) and Sync paused; 4 files sent from My Linux PC to stopped Test Box landed in `from-my-linux-pc/` and synced into `~/AnyOS/from-my-linux-pc` after booting Test Box; `../evil.txt`, same-machine and empty transfers rejected |
| v0.8.0 Send to PC (item 67) E2E | Done: helper `/usr/local/bin/anyos-send-to-pc` and Thunar `uca.xml` action installed on boot; running the helper copied `/tmp/send-test.txt` to `~/AnyOS/From Linux` (`ok=1 fail=0`) and it synced to `C:\Users\asus\AnyOS\My-Linux-PC\From Linux\send-test.txt`; right-click menu itself not clicked |
| v0.8.0 clipboard history and auto-clear (items 70, 118) E2E | Done: plain text + URL stored, `password=hunter2` and `ghp_…` token skipped, duplicate moved to top, copy-back via UI, Clear history emptied UI and file; timer changed 5 → 15 in UI saved with toast, restored to 5; unit tests for secret heuristic and pruning |
| v0.8.0 ephemeral reset and secure delete (items 112, 120) E2E | Done: marker file gone after ephemeral stop/start, shared files kept and pushed back into fresh Linux, overlay recreated (197,632 B → ~70 MB after boot), `vm.ephemeral_reset` audit entries; 71 MB Test Box overlay wiped and removed in 2.7 s (audit "Deleted Test Box with a secure wipe"), UI checkbox flow removed a second machine in 2.8 s, shred unit test passes |
| v0.8.0 secret warnings (item 125) E2E | Done: two amber warnings rendered in the Backups dialog and one in Maintenance Center; exported config JSON had `guest_password: ""`, no agent token, no key material, machine entries limited to resources/display/ports/profile |
| v0.8.0 checks | Done: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` 92 passed, `npm run build` (tsc + Vite) |
| v0.5.1 release + final Workbench base | Done: verified during this batch against the published v0.5.0 Workbench image downloaded fresh (1,976,901,632 bytes): boot, role launcher (Tinker), terminal, agent and auto-fit all worked; v0.5.1 release rebuilt the same Workbench script |
| Clean secondary Windows PC installation test | ⏳ needs a separate test PC |
| v0.5.0 onboarding checklist E2E | Done: checklist helper installed on Workbench, Desktop icon created, `anyos-welcome` ran in the Xfce session; progress file persisted `share:true` (files in ~/AnyOS) and `restore:true` after a restore point was saved in AnyOS; screenshot `docs/media/v05-onboarding-checklist.png` |
| v0.5.0 first-open role launcher | Done: first desktop open showed "What do you want to do?"; choosing Code closed the modal, showed a success toast and created hello.py, hello.sh, web/index.html and README.md in the host shared folder (visible to the guest as ~/AnyOS/Starter) |
| v0.5.0 Apps lifecycle E2E | Done: installed Meld from the Apps page (dialog confirmed, apt output streamed, card Installed, marker `meld.list` = `meld`); Update ran and completed; Uninstall removed meld, its dependencies and the marker, returning the card to Install. Uninstalling base-image Nmap kept `/usr/bin/nmap` and removed only the marker |
| v0.5.0 Pack Lite/Full variants E2E | Done: 7 large packs show Full/Lite selectors with package chips, sizes and "Install Lite/Full"; selecting Video & streaming Lite showed HandBrake only at 25 MB / 70 MB and installed ghb (`video.list` = `handbrake`, obs-studio and kdenlive absent); Remove removed ghb and the marker |
| v0.5.0 auto-fit resolution E2E | Done: VNC session fitted guest to 1704x1064 matching the display canvas, and Hardware 3D session fitted guest to 1704x1016; `fit_guest_display` worked without `cvt` using the generated modeline; Settings toggle present |
| v0.5.0 Terminal tabs and splits E2E | Done: 1 pane -> 2 tabs -> side-by-side split -> stacked panes; 4 independent sessions were created; per-pane cols/rows resized (222 -> 110 side-by-side; 110x15 stacked); each pane printed its own command output; closing a pane and a tab left the other tab's shell and output intact |
| v0.5.0 command palette E2E | Done: Ctrl+K opened the palette, typing "coach" showed Linux Coach and Enter navigated there; "terminal" showed the running machine action; Quick actions button opens the same palette; Escape/backdrop close works |
| v0.5.0 Linux Coach E2E | Done: "Permission denied" returned the best-match topic with meaning, 5 steps, 5 copyable commands; apt-lock chip matched the apt lock topic; unknown text returned the no-exact-match guidance; 22 topics available in the browse list |
| v0.5.0 update channel/preferences E2E | Done: Beta selected + Check returned "latest version (0.5.0). No beta build is published right now, so the Stable channel is checked instead."; Save wrote `update_channel=beta`; after reload Beta stayed selected and the startup check ran (lastCheck timestamp updated); switching to Stable and Check returned "latest version (0.5.0)"; all three preference toggles saved |
| v0.5.0 display modes (item 76, preview) | Partial: Tune modal shows Auto / Hardware 3D / Compatible; set_vm_gpu_mode persists; Auto starts VNC Live at 1704x1064; Hardware 3D started `virtio-vga-gl` + SDL GL owned window, showed the Xfce desktop and `glamor X acceleration enabled on virgl` in Xorg, but the GL presentation went black/froze after focus/modeset changes, so Auto stays on VNC and Hardware 3D is opt-in with automatic fallback |
| Auto-update round-trip | ⏳ needs the next release to exist; v0.3.0/v0.3.1 installs can update to v0.4.0 in Settings (same production key) |

## Published release

AnyOS 0.16.0 is the current release on `main` and the latest published GitHub release:
[AnyOS 0.16.0](https://github.com/geethudinoyt/AnyOS/releases/tag/v0.16.0) was published on
2027-01-02T05:40:01Z from tag `v0.16.0` (commit `4da2840`, Release workflow `53252888606`) with
signed NSIS and MSI installers, updater signatures, `anyos-engine-0.16.0.zip`,
`anyos-workbench-0.16.0.qcow2`, `bootstrap.json` and `latest.json` (see
[docs/release.md](docs/release.md) for sizes and hashes). The previous release,
[AnyOS 0.15.0](https://github.com/geethudinoyt/AnyOS/releases/tag/v0.15.0), was published on
2027-01-01T21:00:41Z. The notes below cover earlier releases. Session delivery rules and the
current resume point live in [AGENTS.md](AGENTS.md) and [docs/HANDOFF.md](docs/HANDOFF.md).

[AnyOS 0.8.0](https://github.com/geethudinoyt/AnyOS/releases/tag/v0.8.0) was published on
2026-12-29T04:41:25Z (previous releases
[v0.7.0](https://github.com/geethudinoyt/AnyOS/releases/tag/v0.7.0),
[v0.6.0](https://github.com/geethudinoyt/AnyOS/releases/tag/v0.6.0),
[v0.5.1](https://github.com/geethudinoyt/AnyOS/releases/tag/v0.5.1),
[v0.5.0](https://github.com/geethudinoyt/AnyOS/releases/tag/v0.5.0),
[v0.4.1](https://github.com/geethudinoyt/AnyOS/releases/tag/v0.4.1),
[v0.4.0](https://github.com/geethudinoyt/AnyOS/releases/tag/v0.4.0),
[v0.3.1](https://github.com/geethudinoyt/AnyOS/releases/tag/v0.3.1) and
[v0.3.0](https://github.com/geethudinoyt/AnyOS/releases/tag/v0.3.0) are kept as history).
Installers and large content assets are gitignored build outputs produced by the tagged Release
workflow; they are not stored in git.

| Asset (v0.8.0) | Size | SHA-256 |
|---|---:|---|
| `AnyOS_0.8.0_x64-setup.exe` | 14,143,940 bytes | `7ff90038824713e9b8bb715aa82f4e1ba39f402c5b059aa8cbfade4dca5e4d3a` |
| `AnyOS_0.8.0_x64_en-US.msi` | 16,191,488 bytes | `b006e09be66fbb794d22cdbbeb5d8c9c1c362ad53646f1d563571c156d696d54` |
| `anyos-engine-0.8.0.zip` | 88,318,756 bytes | `88a6cc3fc13cf7278cba33933e3d2a9d13c413d0ef528a2d680ca5ba4782d28b` |
| `anyos-workbench-0.8.0.qcow2` | 1,977,318,912 bytes (1.84 GiB) | `27f911b915615d22ca33402a9498901e70d3d384436c2d4dcd3aeff5085a4863` |

`latest.json` and updater `.sig` files are signed by the repository's production Tauri key. The
manifest is reachable at
[`/releases/latest/download/bootstrap.json`](https://github.com/geethudinoyt/AnyOS/releases/latest/download/bootstrap.json),
and the engine/workbench URLs in it resolve publicly (HEAD 200; component sizes/hashes match the manifest). Release
workflow run `52447519663` built and published 8 assets for v0.8.0 (Workbench image job 9m09s, installer and content
job 13m16s); CI run `52447507719` passed. Manifests report version `0.8.0`. Rebuild locally with
`scripts/build-workbench.sh` + `scripts/build-content.ps1` + `npm run tauri build`, or push a new `v*` tag to let the
Release workflow build and publish the next version. Installs of v0.7.0, v0.6.0, v0.5.1, v0.5.0, v0.4.1, v0.4.0, v0.3.1 and
v0.3.0 update to v0.8.0 in Settings because all use the production signing key; v0.1.0 installs still need one manual
v0.3.0+ install because of the earlier key rotation.
