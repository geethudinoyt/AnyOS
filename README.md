<div align="center">

# AnyOS

**Run any Linux. Beautifully.**

A fast, native, one-click Linux machine for Windows — built on QEMU, wrapped in an interface that feels like it belongs on your desktop.

<img src="docs/media/desktop.png" alt="A GNOME desktop running inside AnyOS" width="100%">

</div>

---

## Why

Running Linux on Windows has always meant a compromise:

- **VirtualBox** — free, but clunky and dated.
- **Hyper-V** — Windows Pro only, and buried in admin tools.
- **WSL** — brilliant, but not a real operating system.
- **Parallels / VMware** — polished, paid, and not really for this.

AnyOS is the missing piece: **pick a distro, click once, get a desktop.** No installers. No config files. No terminal.

## What it does

- **19 distros** in a searchable catalog — Ubuntu, Debian, Fedora, Arch, Alpine, Mint, Kali and more
- **One-click boot** — download, verify, create and start in a single flow
- **Hardware acceleration** via WHPX (Windows Hypervisor Platform)
- **Cloud images** that boot to a login prompt in about 26 seconds
- **ISO support** — bring any Linux ISO you like
- **A real desktop**, embedded in the app — no floating windows, no letterboxing
- **Straight into the session** — cloud-init creates the user, installs the SSH key, and pre-configures GNOME autologin and no-blank, so a desktop image lands you in the desktop instead of a login prompt
- **1920×1080 guest display** through a QEMU EDID, not an upscaled 1280×800
- **Keyboard and clipboard that behave** — Ctrl, Alt, Shift and Super reach the guest, and cut text goes both ways
- **No telemetry. Ever.**

## Screens

| Library | Distros | Settings |
|---|---|---|
| ![Library](docs/media/library.png) | ![Distros](docs/media/catalog.png) | ![Settings](docs/media/settings.png) |

## How it works

```
┌─────────────────────────────────────────────┐
│  AnyOS UI            Tauri + React + TS     │
├─────────────────────────────────────────────┤
│  AnyOS Engine        Rust                   │
│  lifecycle · args · downloads · seed · VNC  │
├─────────────────────────────────────────────┤
│  QEMU                whpx + virtio          │
├─────────────────────────────────────────────┤
│  Windows 11          WHPX hypervisor        │
└─────────────────────────────────────────────┘
```

- **QEMU** runs the guest, accelerated by **WHPX** (`-accel whpx`)
- **VNC** carries the framebuffer; a Rust WebSocket↔TCP bridge feeds **noVNC** in the webview
- **cloud-init** seeds (a tiny FAT disk labelled `CIDATA`) create the login user automatically
- **qemu-img** manages growing `qcow2` disks

## Requirements

| | |
|---|---|
| OS | Windows 10 1803+ / Windows 11 |
| CPU | x86_64 with virtualization enabled |
| RAM | 8 GB minimum, 16 GB recommended |
| Disk | ~2 GB for the app, plus 10–40 GB per machine |
| QEMU | `winget install SoftwareFreedomConservancy.QEMU`, or place it on `PATH` |

> WHPX must be available. Check with `qemu-system-x86_64 -accel help`.

## Build from source

```powershell
git clone https://github.com/your-org/anyos
cd anyos
npm install
npm run tauri dev
```

Release build:

```powershell
npm run tauri build
```

### Toolchain

- Node.js 20+
- Rust 1.77+
- WebView2 (preinstalled on Windows 11)

## Project layout

```
anyos/
├─ src/                    React UI
│  ├─ components/          Titlebar, sidebar, shared pieces
│  ├─ screens/             Library, Catalog, Create, Display, Settings
│  └─ styles/              Design tokens and global styles
├─ src-tauri/
│  ├─ src/
│  │  ├─ qemu.rs           Binary discovery, acceleration detection
│  │  ├─ vm.rs             Lifecycle, QEMU arguments
│  │  ├─ store.rs          On-disk machine records
│  │  ├─ seed.rs           cloud-init FAT seed builder
│  │  ├─ vnc.rs            WebSocket ↔ TCP VNC bridge
│  │  └─ catalog.rs        Distro catalog + resumable downloads
│  └─ catalog.json         The distro list
├─ docs/                   Measurements and screenshots
└─ spike/                  Engine validation notes and scripts
```

## Verified

| Test | Result |
|---|---|
| QEMU 11.1.0 on Windows 11 Home | ✅ |
| WHPX acceleration | ✅ |
| Ubuntu 24.04.5 cloud image boot | ✅ 26 s to login |
| cloud-init NoCloud seed | ✅ user, key, hostname |
| SSH into the guest | ✅ key-based, passwordless sudo |
| GNOME 46 desktop inside the app | ✅ autologin, 1920×1080, 1:1 pixels |
| Keyboard modifiers (Ctrl/Alt/Shift/Super) | ✅ after disabling QEMU's extended key events |
| `-cpu host` under WHPX | ⚠️ faults — use `Skylake-Client-v4` |
| 3D acceleration through VNC | ❌ VNC cannot carry virgl |

Full measurements and the traps behind them: [`docs/spike.md`](docs/spike.md).

## Roadmap

- [x] Engine spike (WHPX, cloud images, seeds, VNC)
- [x] Tauri app shell and design system
- [x] Catalog, downloads, machine lifecycle
- [x] Embedded VNC display at native resolution
- [x] Two-way clipboard
- [x] Guest desktop out of the box (autologin, no blanking, host timezone)
- [ ] First-class desktop images (no terminal, desktop on first boot)
- [ ] Instant resume (auto-snapshot + pause on close)
- [ ] Shared folders
- [ ] Custom Rust RFB decoder + WebGL renderer
- [ ] GPU acceleration past VNC (virgl/venus, or a native presenter)
- [ ] Managed catalog for organisations
- [ ] Signed installer and auto-update

## License

AnyOS is **MIT** licensed. It bundles **QEMU**, which is **GPLv2** — see [NOTICE](NOTICE).

---

<div align="center">
<sub>Built with QEMU, Tauri and an unreasonable amount of care about pixels.</sub>
</div>
