<div align="center">

# AnyOS

**Linux on Windows, without the setup homework.**

A small Windows app that prepares itself: it downloads, verifies and installs the engine and a complete Linux desktop the first time it runs, then opens a real Linux machine in one click.

[![CI](https://github.com/geethudinoyt/AnyOS/actions/workflows/ci.yml/badge.svg)](https://github.com/geethudinoyt/AnyOS/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-3fb950.svg)](LICENSE)
[![Platform](https://img.shields.io/badge/platform-Windows%2010%2F11-8a8a93.svg)](#requirements)

<img src="docs/media/workbench-preview.png" alt="AnyOS Workbench running inside AnyOS: Xfce desktop with a clean top panel and Start Here on the desktop" width="100%">

*Live preview from a verified AnyOS Workbench build inside the app.*

</div>

---

> Contributing? Start with [CONTRIBUTING.md](CONTRIBUTING.md). Security issues go through [private reporting](SECURITY.md), never a public issue. The implementation plan lives in [docs/PLAN.md](docs/PLAN.md).

## The idea

Most people who want to try Linux do not want a hypervisor lesson. They want a computer that works.

AnyOS is a small shell, like a game launcher: the installer stays tiny, and the first launch downloads the engine and a ready-made Linux Workbench with a clear **Getting AnyOS Ready** screen. Everything is checked before it is used, interrupted downloads resume, dead mirrors are skipped automatically, and nothing is installed system-wide or needs an administrator prompt.

Once setup finishes, the Linux desktop and its tools work offline. There is no terminal required — but the terminal is there when you want it, with full root access inside the machine.

## What happens on first launch

1. **Checking this PC** — disk space, hardware information.
2. **Downloading the AnyOS Engine** — a portable QEMU runtime stored inside the AnyOS data folder.
3. **Verifying and unpacking the engine** — SHA-256 checked, in-process zip extraction.
4. **Downloading AnyOS Workbench** — a prebuilt Debian 13 + Xfce desktop image with tools already installed.
5. **Verifying Workbench** — SHA-256 checked.
6. **Creating your first Linux machine** — a copy-on-write overlay, user account, SSH key, timezone and shared folder.
7. **Starting Linux** — the desktop opens fullscreen.

While this runs:

- **The app downloads everything itself.** No `winget`, no manual QEMU install, no browser downloads, no "missing dependency" banners.
- **Downloads are resumable and verified.** Parallel Range chunks, per-file SHA-256, automatic retries with backoff, mirror failover and persistent partial data across app restarts.
- **No internet is not treated as a crash.** Setup shows "Waiting for the internet connection" and continues automatically when the connection returns.
- **No admin rights are needed** for the engine or Linux content. Everything lives under `%LOCALAPPDATA%\AnyOS` unless `ANYOS_DATA_DIR` says otherwise.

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
- **Development:** Git, GCC/G++, make, CMake, GDB, Python 3 with pip/venv/numpy/matplotlib, Node.js + npm, Go, SQLite, vim, nano, tmux, ripgrep, jq.
- **Media and graphics:** GIMP, Inkscape, Krita, FFmpeg, VLC, Audacity, ImageMagick.
- **Learning and tinkering:** ARM and AVR cross-toolchains, avrdude, pyserial, networking tools, Wireshark CLI, Nmap.
- **Sound:** virtual Intel HDA sound card with PulseAudio; the mixer and default sink are unmuted at login (75%) so Firefox/YouTube, music and video play through Windows' default output. Existing 0.3.0 Workbench images get PulseAudio installed/started automatically on the next VM start.
- **Utilities:** KeePassXC, FileZilla, Remmina, GParted, Timeshift, archive tools, offline starting guide.
- **Guest agent:** health, notices, shared-folder sync and self-healing.

**Size headroom:** the build trims non-English translation catalogs and package docs (keeping every copyright file), clears APT caches, runs `fstrim` before flattening and compresses with 2 MiB zstd clusters. Measured against the published 0.3.0 image this cuts the asset by about 161 MiB to 1.78 GiB, leaving 240.5 MB below GitHub's 2 GiB limit.

Heavier specialist stacks (Jupyter, Godot, Blender, FreeCAD, KiCad, Arduino, OBS, Podman, PostgreSQL, security tools and study notes) are not forced into every download — most are available as optional Workbench Packs, and anything else remains installable inside Linux like on any Debian machine.

## Also included

- **A verified distro catalog** — 9 entries (7 cloud images and 2 desktop ISOs), all with official checksums and checked URLs in CI. Extra distributions can be added with an `https://` ISO link and checksum.
- **One-click machines for cloud images** — prepare an image, create an overlay disk, attach a cloud-init seed and boot. On Debian/Ubuntu families, an optional GNOME desktop install is offered with its download size shown first; other distros remain honest console images unless they are desktop ISOs or Workbench.
- **Workbench Packs** ? opt-in specialist toolkits installed inside a running Workbench/Ubuntu/Debian machine after confirming the measured download and disk sizes: Data & AI, Game development, 3D/CAD/PCB, Arduino & electronics, Video & streaming, Home server, Security lab and Study & notes. Installed state is read back from the machine and survives restarts; **Remove** uninstalls only packages the pack installed (never base-image tools or packages another pack still needs). Preview: `docs/media/packs-preview.png`.
- **Apps catalog** — 50+ apps install inside the running machine through apt, dnf, pacman, zypper, apk or xbps, with package-name translation and explicit confirmation before anything is downloaded.
- **Starter kits** — web, robotics, data, media, game development, server and CS basics for Debian/Ubuntu machines, with a clear warning that they download extra packages.
- **Shared folders** — `~/AnyOS` inside Linux mirrors a Windows folder. The agent syncs both ways every few seconds, propagates deletions, preserves timestamps and keeps a conflict copy instead of silently overwriting edits.
- **Terminal** ? a real login shell inside the machine with a genuinely resizable PTY: resizing the window sends an out-of-band `TIOCSWINSZ` so vim, htop and other full-screen programs get `SIGWINCH` instead of stray `stty` keystrokes.
- **Machine health** — CPU, memory, disk free and uptime come from inside the guest.
- **Suspend and resume** — closing AnyOS pauses running machines and resumes them next time.
- **Restore points** — disk snapshots taken while a machine is stopped.
- **Learn** — an offline-first guide with a goal-based chooser, first-hour tasks, a command reference, glossary and curated reading.
- **Settings** — account inside new machines, default RAM/CPU/disk, local data folder, update check.
- **No telemetry.**

## Security posture

- SSH and agent forwarders bind to `127.0.0.1` only; the guest is behind QEMU user-mode NAT.
- VNC is loopback-only and the WebSocket bridge requires a random per-machine token during the handshake.
- Each machine gets its own Linux account name stored in its record, its own generated password and agent token, and its own shared folder.
- Shared-folder paths are validated on both sides; guest paths with backslashes, traversal components, Windows device names or temporary suffixes are refused.
- Images and content are downloaded over HTTPS only, with SHA-256 or SHA-512 verification. Custom distro names and file names are sanitised; custom distro IDs cannot shadow built-ins.
- Tauri runs with a restrictive CSP and no opener plugin; the custom open command only opens web links and AnyOS-owned folders.
- QEMU startup errors are captured and WHPX failures fall back to progressively safer modes, then TCG with software rendering.
- Guest agent authentication uses a constant-time token comparison, with request timeouts and body limits; it binds the QEMU NAT address rather than every interface.
- Updates are verified with the Tauri minisign public key. The updater only checks when asked in Settings, and only downloads when **Install** is pressed.

## Requirements

| | |
|---|---|
| OS | Windows 10 1809+ / Windows 11, x86_64 |
| CPU | x86_64 with virtualisation enabled for fast WHPX acceleration (TCG software fallback works without it, but is slow) |
| RAM | 8 GB minimum, 16 GB recommended |
| Disk | Small installer; after first-run setup roughly 2.5 GB of engine + Workbench data, plus the Linux disk you create |
| Internet | Required for first-run setup and optional downloads; not required afterwards |
| WebView2 | Preinstalled on Windows 11 and most Windows 10 PCs; the installer embeds Microsoft's small bootstrapper if it is missing |

## Build from source

Tools: Node.js 20+, Rust (stable; 1.77+ declared, current stable recommended), WebView2.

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

### Content packs and the setup manifest

```powershell
# 1. Build the Workbench image (Linux host with qemu-system-x86, qemu-utils, cloud-image-utils, openssh-client)
VERSION=0.3.0 bash scripts/build-workbench.sh

# 2. Package a QEMU runtime + the Workbench image and write bootstrap.json.
#    -EngineDir points at a portable QEMU runtime folder (qemu-system-x86_64.exe,
#    qemu-img.exe, DLLs and the share\ firmware/keymap folder).
powershell -ExecutionPolicy Bypass -File scripts\build-content.ps1 `
  -Version 0.3.0 `
  -EngineDir "C:\Program Files\qemu" `
  -WorkbenchImage "dist\content-src\anyos-workbench-0.3.0.qcow2" `
  -BaseUrl "https://github.com/geethudinoyt/AnyOS/releases/download/v0.3.0" `
  -InstallManifest
```

Release builds also run `scripts/prepare-host-tools.ps1`, which downloads a pinned portable Win32-OpenSSH build into `src-tauri/resources/bin` so a clean Windows PC does not need OpenSSH preinstalled.

### Project layout

```
anyos/
├─ src/                    React UI (SetupScreen, Library, Catalog, Apps, Learn, Settings)
├─ src-tauri/
│  ├─ src/
│  │  ├─ bootstrap.rs      Automatic setup: manifest, chunked downloader, verify, extract
│  │  ├─ qemu.rs           Engine discovery, WHPX detection, tool resolver
│  │  ├─ vm.rs             Lifecycle, QEMU args, startup fallback, sharing, profiles
│  │  ├─ agent.rs          Guest agent install, sync loop, health, notices
│  │  ├─ vnc.rs            Token-authenticated WebSocket ↔ VNC bridge
│  │  ├─ catalog.rs        Verified distro catalog, image cache, download verification
│  │  ├─ apps.rs           Guest package-manager adapters and app catalog
│  │  ├─ packs.rs          Optional Workbench Packs (size-shown, confirmed installs)
│  │  └─ seed.rs           cloud-init NoCloud seed builder
│  ├─ agent/               Guest agent (Python stdlib, installed into Workbench/guests)
│  ├─ resources/           bootstrap.json template, optional bundled host helpers
│  ├─ catalog.json         Verified distro list
│  └─ apps.json            Curated app list
├─ image/                  Workbench guest files (first-login script, autostart, guide, autologin)
├─ scripts/                Content packing, Workbench build, catalog/secret checks, release helpers
├─ docs/                   PLAN.md, release.md, spike.md, screenshots
└─ .github/workflows/      CI and signed release pipeline
```

## Releasing

See [docs/release.md](docs/release.md). The release workflow builds the Workbench image, packages QEMU + Workbench into release assets, runs the signed Tauri build, generates `latest.json`, and opens a draft release with installers, signatures, content packs and the final manifest.

The app is MIT licensed. QEMU is GPLv2 and is downloaded as a separate runtime pack; third-party notices and the QEMU source offer must ship with the content pack.

## Verified

| Test | Result |
|---|---|
| Frontend typecheck + Vite production build | ✅ |
| Rust unit tests (36) | ✅ |
| Catalog URL + checksum validation (9 entries) | ✅ |
| Guest agent + PTY bridge Python compile | ✅ |
| Final Workbench 0.3.0 image build + SHA-256 verification | ✅ Debian 13 + Xfce, 1.93 GiB zstd qcow2, `qemu-img check` clean |
| Actual app: first-run setup of real engine pack + real Workbench | ✅ Ready screen reached |
| Actual app: Open my Linux PC → QEMU 11.2 (WHPX) → Xfce desktop on noVNC | ✅ verified with screenshots |
| Workbench Xfce panel layout fix (no clipped dock, no overflowing status area) | ✅ verified visually in `docs/media/workbench-preview.png` |
| Actual app: fresh user, autologin, offline guide files, agent `/health`, two-way shared-folder sync | ✅ |
| Actual app: self-check 100/100 and content update 1.0 → 2.0 (versioned base + engine rollback copy) | ✅ |
| Real QEMU 11.2 + Debian 13 cloud image under TCG: cloud-init, SSH, agent install, health | ✅ |
| Windows installer packaging: NSIS 13.05 MiB + MSI 14.86 MiB + `.sig` | ✅ production signing key verified locally and in CI |
| Workbench Packs (8 packs, categories, sizes, confirmation, streaming install log) | ✅ UI verified; real Study & notes install completed in Workbench and verified on PATH |
| Audio fixed end to end (QEMU HDA/DirectSound + PulseAudio + unmuted HDA/sink) | ? WAV capture non-silent (peak 24770); real app auto-installed PulseAudio on 0.3.0 Workbench, sink at 75% unmuted, `speaker-test` passed |
| Terminal real PTY resize (out-of-band resize frames + SIGWINCH) | ? guest harness: 24?80 ? 31?101, foreground process got SIGWINCH; shell opened live in the app |
| Workbench Packs persistence and uninstall in the real app | ? marker persists across navigation; Remove clears ownership and removes binaries; base tools kept |
| High-DPI / accessibility audit (900?560, 1024?640, 1280?720, 1440?900; 7 screens + Setup) | ? no horizontal overflow, unnamed controls or clipped setup components; window fits monitor work area |
| Workbench size headroom (trim locales/docs, clean APT caches, fstrim, 2 MiB clusters) | ? published v0.3.1 image is 1,911,539,200 bytes (1.78 GiB), 164.6 MB smaller than v0.3.0 and 235.9 MB under 2 GiB; trimmed image boots to Xfce |
| Tagged Release workflow: Workbench build, content packaging, signing, draft/publish | ✅ [run 52157450901](https://github.com/geethudinoyt/AnyOS/actions/runs/52157450901) |
| Published [v0.3.0 GitHub Release](https://github.com/geethudinoyt/AnyOS/releases/tag/v0.3.0): 8 assets, public URLs, SHA-256 digests and engine download | ✅ engine hash and Workbench/asset digests match `bootstrap.json` |
| Published [v0.3.1 GitHub Release](https://github.com/geethudinoyt/AnyOS/releases/tag/v0.3.1): 8 assets, public URLs and digests | ? Release workflow run `52170255905` succeeded; engine + Workbench HEAD/digests match `bootstrap.json`; `latest.json` reports 0.3.1 |
| Released v0.3.1 Workbench audio check | ? published image booted with HDA card, preinstalled PulseAudio, sink unmuted at 75%, `speaker-test -D pulse` passed |
| Clean secondary Windows PC installation test | ⏳ needs a separate test PC |
| Auto-update round-trip from v0.3.0 to a future release | ⏳ needs a newer release to exist; v0.1.0 installs upgrade manually once because v0.3.0 rotated the updater key |

## Published release

[AnyOS 0.3.1](https://github.com/geethudinoyt/AnyOS/releases/tag/v0.3.1) was published on
2026-12-27 (with the previous [v0.3.0](https://github.com/geethudinoyt/AnyOS/releases/tag/v0.3.0)
kept as history). Installers and large content assets are gitignored build outputs produced by the
tagged Release workflow; they are not stored in git.

| Asset (v0.3.1) | Size | SHA-256 |
|---|---:|---|
| `AnyOS_0.3.1_x64-setup.exe` | 13,699,858 bytes | `bbbb529a34e442e98bb09d8606b72f9dc8e6ffa718b08f616bb08113fbeee9c5` |
| `AnyOS_0.3.1_x64_en-US.msi` | 15,597,568 bytes | `e1f4b4152e8aa6888ed6f89befea6273faddc66146b43785b0939f73f32a054d` |
| `anyos-engine-0.3.1.zip` | 88,318,756 bytes | `cb572193b084cbf87b25ab2205f0f2fcaeba2baf6c6f1ef761e004356e530afa` |
| `anyos-workbench-0.3.1.qcow2` | 1,911,539,200 bytes (1.78 GiB) | `a5e0137496c3cd353471b4b2bfbd023a455edead8b37ea5471c3117d91bac94a` |

`latest.json` and updater `.sig` files are signed by the repository's production Tauri key. The
manifest is reachable at
[`/releases/latest/download/bootstrap.json`](https://github.com/geethudinoyt/AnyOS/releases/latest/download/bootstrap.json),
and the engine/workbench URLs in it resolve publicly. Rebuild locally with
`scripts/build-workbench.sh` + `scripts/build-content.ps1` + `npm run tauri build`, or push a new
`v*` tag to let the Release workflow build and publish the next version. Installs of v0.3.0 can
update to v0.3.1 in Settings because both use the production signing key; v0.1.0 installs still need
one manual v0.3.0+ install because of the earlier key rotation.

## Known limits

- Downloads cannot complete with no internet connection or a full disk; both states are explained clearly and resume automatically when fixed.
- Hardware virtualisation (WHPX) is a Windows feature. AnyOS explains how to enable it and can fall back to software emulation, which is slow.
- 3D inside Virtual machines still uses software rendering until the native GL presenter is finished and verified; Blender/CAD are best on real hardware or with a future GPU mode.
- The installer is not code-signed with Authenticode yet, so SmartScreen may warn on first install. Update artifacts are signed with the project's minisign key.
