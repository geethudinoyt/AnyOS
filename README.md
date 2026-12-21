<div align="center">

# AnyOS

**Run any Linux. Beautifully.**

A fast, native, one-click Linux machine for Windows â€” built on QEMU, wrapped in an interface that feels like it belongs on your desktop.

[![CI](https://github.com/geethudinoyt/AnyOS/actions/workflows/ci.yml/badge.svg)](https://github.com/geethudinoyt/AnyOS/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-3fb950.svg)](LICENSE)
[![Platform](https://img.shields.io/badge/platform-Windows%2010%2F11-8a8a93.svg)](#requirements)

<img src="docs/media/desktop.png" alt="A GNOME desktop running inside AnyOS" width="100%">

</div>

---

> Contributing? Start with [CONTRIBUTING.md](CONTRIBUTING.md). Security issues go
> through [private reporting](SECURITY.md), never a public issue.

## Why

Running Linux on Windows has always meant a compromise:

- **VirtualBox** â€” free, but clunky and dated.
- **Hyper-V** â€” Windows Pro only, and buried in admin tools.
- **WSL** â€” brilliant, but not a real operating system.
- **Parallels / VMware** â€” polished, paid, and not really for this.

AnyOS is the missing piece: **pick a distro, click once, get a desktop.** No installers. No config files. No terminal.

## What it does

- **19 distros** in a searchable catalog â€” Ubuntu, Debian, Fedora, Arch, Alpine, Mint, Kali and more
- **Add any distro** â€” paste an ISO link (CachyOS, Bazzite, Nobara, Qubes, next month's release) and it joins your catalog
- **A page per distro** â€” screenshots, licence-attributed images, package manager, release model, highlights and links, scraped and bundled so it works offline
- **Starter kits** â€” choose "Robotics and drones", "Web development", "Data and AI" or "CS basics" and the machine installs the toolchain and a START-HERE guide for you
- **Learn** â€” a reason-based distro chooser, the ten commands that cover most days, a glossary and reading that carries across every distro
- **One-click boot** â€” download, verify, create and start in a single flow
- **A desktop that opens like a PC** â€” full screen, screen-matched resolution, toolbar out of the way, `Ctrl+Alt+Shift+Q` back to AnyOS
- **An honest exit** â€” shut the Linux machine down and AnyOS closes the desktop, returns to the library and says so, instead of leaving a black screen
- **One-click desktop** â€” turn a server image into a GNOME desktop from inside the running machine
- **Suspend instead of shutting down** â€” close AnyOS and your machines come back in a second, not after a cold boot
- **Shared folders** â€” every machine gets `~/AnyOS` and a matching folder on Windows; a small guest agent keeps both sides in step automatically, with send/collect as a fallback
- **A real terminal** â€” open a shell inside the machine with a proper PTY; vim, htop and less all behave
- **Machine health** â€” CPU, memory and free disk straight from inside the guest, not guessed from the host
- **Fullscreen by default** â€” opening a machine takes the whole screen, like switching to a PC; the toolbar slides away and returns when the pointer rests at the top edge
- **Presets that fit your PC** â€” Everyday, Work and 3D & CAD are sized from your real cores and memory, so a 3D machine gets 20 GB on a 32 GB laptop and 8 GB on a 16 GB one
- **Tuned for heavy work** â€” one socket of real cores, Hyper-V paravirtual clocks and spinlocks, kernel-side interrupt handling, a write-back disk with discard, above-normal QEMU priority, and a guest that keeps its shader cache and page cache
- **Self-healing** â€” if the guest agent stops answering, AnyOS reinstalls and restarts it on its own, with one quiet notice instead of a dead panel
- **Settings that matter** â€” the account created inside new machines, default RAM/CPU/disk, and where files live
- **A native desktop resolution** â€” the guest's preferred mode comes from this screen, so a fullscreen desktop fills it exactly instead of being letterboxed
- **Keyboard and clipboard that behave** â€” Ctrl, Alt, Shift and Super reach the guest, and cut text goes both ways
- **No telemetry. Ever.**

## Screens

| Library | Distros | Learn |
|---|---|---|
| ![Library](docs/media/library.png) | ![Distros](docs/media/catalog.png) | ![Learn](docs/media/learn.png) |

| Terminal | Desktop (fullscreen) |
|---|---|
| ![A shell inside the machine](docs/media/terminal.png) | ![A fullscreen desktop](docs/media/desktop.png) |

## Built for students

Most VM managers hand you a login prompt and wish you luck. AnyOS tries to
answer the two questions that actually stop people: *which distro* and *what do
I do now*.

- **Learn** ranks distros against what you came to do â€” learn, code, run servers,
  build robots, study security, revive old hardware â€” and says why.
- **Starter kits** install a real toolchain inside the machine (compiler, git,
  Python, CMake, ARM cross-compiler, Jupyterâ€¦), then drop a `START-HERE.md` in
  your shared folder with the next three things to try and where to read more.
- Everything you write lands in the shared folder, so it is on Windows even if
  the machine is deleted.

## The guest agent

Talking to a machine by shelling out to `ssh`/`scp` and parsing text only goes so
far. AnyOS installs a small, dependency-free agent (Python 3, standard library)
inside the guest on first boot:

```
AnyOS  --HTTP on a forwarded loopback port-->  agent (as the normal user)
        JSON, bearer-token authenticated        /health  /sync  /file
```

- **Live shared folder**: the agent lists `~/AnyOS`; AnyOS mirrors it both ways
  every three seconds, newest file wins, atomic writes. **Deletions propagate**
  (a file removed on either side is removed on the other), and timestamps are
  preserved in both directions so the two sides settle instead of re-copying
  forever.
- **Real machine facts**: CPU load, memory, disk free and uptime come from the
  guest itself and appear on the machine card.
- **Notices**: pending package updates, `/var/run/reboot-required`, failed systemd
  units and low disk are computed inside the guest and exposed at `/notices`,
  ready for the notification centre. A low-disk condition still raises a toast.
- **Tuning on every boot**: the same install pass writes the sysctls, the Mesa
  shader-cache location and the disk scheduler, so machines created before a
  tuning change get it too instead of only new ones.
- **No privilege**: the agent runs as the user, has no command endpoint, and
  cannot read outside `~/AnyOS`.
- **Safe by construction**: it listens on the guest's QEMU NAT interface only
  (there is no route from your LAN) and every request needs a 128-bit token that
  is generated per machine and stored `0600` inside the guest.
- **Degrades**: a machine without the agent still works through the manual
  send/collect buttons.

## Security posture

- VNC and SSH bind to `127.0.0.1` only.
- One Ed25519 key per install; no shared credentials between machines.
- **A unique console password per machine**, generated at creation, visible by
  hovering the machine name. No shipped default password.
- The shared folder is a dedicated directory, not your home directory.
- The agent is token-authenticated and unprivileged.
- Downloads go to a cache and are checksum-verified when a hash is known.

Not done yet, and worth being explicit about: the installer is **not code-signed**
(Windows SmartScreen will warn), the updater is not wired, and a few catalog
entries still have an empty `sha256`. Those are the next release-engineering
tasks, not features.

## Instant resume

Closing AnyOS pauses every running machine (`stop` over the QEMU monitor) and
leaves the process alive. The next launch adopts the same process and sends
`cont`, so a desktop that took 40 seconds to boot is back in about one. The
machine card shows **Suspended** with a **Resume** button, and the pause button
in the display bar does the same thing without closing the app.

Liveness never asks the monitor socket, because it accepts one client at a
time: the emulator's pid is stored when it starts and checked with a process
handle. Pause and resume are *verified* â€” the app reads `info status` after
sending the command and only then updates the record, so the UI can never claim
a state the machine is not in.

## How it works

```
â”Œâ”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”
â”‚  AnyOS UI            Tauri + React + TS     â”‚
â”œâ”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”¤
â”‚  AnyOS Engine        Rust                   â”‚
â”‚  lifecycle Â· args Â· downloads Â· seed Â· VNC  â”‚
â”œâ”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”¤
â”‚  QEMU                whpx + virtio          â”‚
â”œâ”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”¤
â”‚  Windows 11          WHPX hypervisor        â”‚
â””â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”˜
```

- **QEMU** runs the guest, accelerated by **WHPX** with kernel-side interrupt
  handling and Hyper-V enlightenments (`-accel whpx,kernel-irqchip=on`)
- **VNC** carries the framebuffer; a Rust WebSocketâ†”TCP bridge feeds **noVNC** in the webview
- **cloud-init** seeds (a tiny FAT disk labelled `CIDATA`) create the login user automatically
- **SSH** is the second channel: it installs the desktop, mounts the shared folder and moves files
- **qemu-img** manages growing `qcow2` disks

## Requirements

| | |
|---|---|
| OS | Windows 10 1803+ / Windows 11 |
| CPU | x86_64 with virtualization enabled |
| RAM | 8 GB minimum, 16 GB recommended |
| Disk | ~2 GB for the app, plus 10â€“40 GB per machine |
| QEMU | Not needed up front: AnyOS installs it in one click (winget). A release can also bundle it, and `ANYOS_QEMU` overrides the copy that is used |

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
â”œâ”€ src/                    React UI
â”‚  â”œâ”€ components/          Titlebar, sidebar, distro tiles
â”‚  â”œâ”€ data/                Curated facts + scraped media manifest
â”‚  â”œâ”€ lib/                 Store, API, router, media helpers
â”‚  â”œâ”€ screens/             Library, Catalog, Distro, Create, Display, Settings
â”‚  â””â”€ styles/              Design tokens and global styles
â”œâ”€ src-tauri/
â”‚  â”œâ”€ src/
â”‚  â”‚  â”œâ”€ qemu.rs           Binary discovery, acceleration detection
â”‚  â”‚  â”œâ”€ vm.rs             Lifecycle, QEMU arguments, desktop install, share sync
â”‚  â”‚  â”œâ”€ store.rs          On-disk machine records
â”‚  â”‚  â”œâ”€ settings.rs       Account, defaults, folders
â”‚  â”‚  â”œâ”€ seed.rs           cloud-init FAT seed builder
â”‚  â”‚  â”œâ”€ vnc.rs            WebSocket â†” TCP VNC bridge
â”‚  â”‚  â””â”€ catalog.rs        Distro catalog + resumable downloads
â”‚  â””â”€ catalog.json         The distro list
â”œâ”€ public/distros/         Downloaded logos + screenshots (offline)
â”œâ”€ scripts/                Scraper, media optimiser, automation helpers
â”œâ”€ docs/                   Measurements, traps and screenshots
â””â”€ spike/                  Engine validation notes and scripts
```

## How shared folders work

Windows QEMU builds ship without 9p (`-virtfs` is disabled) and virtiofs needs a
Linux daemon, so AnyOS does not pretend to have a filesystem driver:

- Every machine gets a folder at `C:\Users\<you>\AnyOS\<machine>` and a real
  `~/AnyOS` directory inside the guest.
- **Collect** pulls the guest folder onto the PC, **Send** pushes the PC folder
  into the machine, both over the machine's SSH channel.
- Stopping a machine collects its folder automatically, so work saved in the
  guest is on Windows even if you never press a button.

Files are ordinary files on both sides â€” no image, no cache, no driver to break.

## Verified

| Test | Result |
|---|---|
| QEMU 11.1.0 on Windows 11 Home | âœ… |
| WHPX acceleration | âœ… |
| Ubuntu 24.04.5 cloud image boot | âœ… 26 s to login |
| cloud-init NoCloud seed | âœ… user, key, hostname |
| SSH into the guest | âœ… key-based, passwordless sudo |
| GNOME 46 desktop inside the app | âœ… autologin, full-screen, 1:1 pixels |
| Fullscreen on open | âœ… window is exactly the screen at 0,0; toolbar auto-hides |
| Guest resolution matches the screen | âœ… EDID preferred mode 1704Ã—1064 on a 1706Ã—1066 display |
| Host-aware presets | âœ… 3D preset reads 20 GB / 8 vCPU on a 32 GB host |
| Hyper-V clock and spinlocks | âœ… guest runs on `hyperv_clocksource_tsc_page` |
| Self-healing agent | âœ… stopped inside the guest, back online within 12 s |
| Leave the desktop | âœ… Ctrl+Alt+Shift+Q returns to the library (real key event) |
| Guest poweroff | âœ… desktop closes, library returns with a notice |
| Recycled pid | âœ… liveness compares process creation time, not just the number |
| virgl vs llvmpipe | âœ… glmark2 129 vs 63 (2.05Ã—), terrain 3 â†’ 57 FPS |
| GL presenter (owned overlay) | âœ… GPU-rendered console inside AnyOS, hides on back, QEMU keeps running |
| 400 MB SHA-256 inside the guest | âœ… 1.87 s on 4 vCPU |
| One-click desktop install | âœ… live progress over SSH |
| Shared folders (both directions) | âœ… live via the agent, send/collect as fallback |
| Folder deletions | âœ… removed on one side, gone on the other within a tick |
| Timestamp stability | âœ… identical mtimes on both sides, so copies settle |
| Guest agent health | âœ… CPU/RAM/disk reported from inside the guest |
| Terminal | âœ… real PTY; `uname`, `whoami` and full-screen apps work |
| Per-machine console password | âœ… generated at creation, no shared default |
| Suspend / resume | âœ… `VM status: paused`, resume back to running |
| Suspend with a busy monitor | âœ… pid check replaces the racy probe; resume is verified with `info status` |
| Starter kits | âœ… every package resolves in Ubuntu 24.04 |
| Custom distro by ISO URL | âœ… added, listed, own page, removable |
| Keyboard modifiers (Ctrl/Alt/Shift/Super) | âœ… after disabling QEMU's extended key events |
| Second app launch | âœ… focuses the existing window |
| `-cpu host` under WHPX | âš ï¸ faults â€” use `Skylake-Client-v4` |
| 3D acceleration through VNC | âŒ see below |
| vvfat shared folder | âŒ aborts the VM on bulk writes |

### Why 3D is still software-rendered

`virtio-vga-gl` plus `-display egl-headless` does start on this build and the
guest does report `+virgl`, but every GL command fails
(`virtio_gpu_virgl_process_cmd: ctrl 0x103, error 0x1203`) and QEMU can no longer
even `screendump` the framebuffer â€” so neither VNC nor the guest gets usable 3D.

**Update:** a native GL presenter is proven *faster and working* on this
machine. With `-device virtio-vga-gl -display sdl,gl=on`, the guest runs on
`+virgl` and glmark2 scores **129 against 63 on llvmpipe (2.05Ã—)** â€” terrain
alone goes from 3 FPS to 57. The guest window is presented as a borderless
top-level window owned by AnyOS (a child window kills D3D presentation), so it
keeps rendering while sitting exactly where the desktop should be. It stays
behind `ANYOS_GL_PRESENTER=1` until the keyboard and clipboard bridges exist;
the shipped default is VNC. See `docs/spike.md` Â§14.

Until then, AnyOS makes software rendering as fast as the hardware allows:
every core in one socket, Hyper-V paravirtual clocks, spinlocks and time,
kernel-side interrupt delivery, an above-normal QEMU process, llvmpipe told to
use all cores, and a persistent Mesa shader cache so the second launch of a
renderer does not recompile every shader.

Full measurements and the traps behind them: [`docs/spike.md`](docs/spike.md).

## Roadmap

- [x] Engine spike (WHPX, cloud images, seeds, VNC)
- [x] Tauri app shell and design system
- [x] Catalog, downloads, machine lifecycle
- [x] Embedded VNC display at native resolution
- [x] Two-way clipboard
- [x] Guest desktop out of the box (autologin, no blanking, host timezone)
- [x] Distro pages with bundled, licenced media
- [x] Shared folders with send/collect and auto-collect on stop
- [x] One-click desktop install, single-instance app, real settings
- [x] Suspend on close with instant resume
- [x] Starter kits, Learn page and custom distros by ISO URL
- [x] Fullscreen desktop on open, screen-matched resolution, heavy-3D presets
- [x] Self-healing guest agent and engine tuning for software rendering
- [x] Signed update artifacts and an in-app updater
- [x] CI for checks and signed releases
- [ ] Native GL presenter (real 3D for CAD and Blender)
- [ ] Custom Rust RFB decoder + WebGL renderer
- [ ] Managed catalog for organisations
- [ ] Authenticode certificate for the installer

## License

AnyOS is **MIT** licensed. It bundles **QEMU**, which is **GPLv2** â€” see [NOTICE](NOTICE).

---

<div align="center">
<sub>Built with QEMU, Tauri and an unreasonable amount of care about pixels.</sub>
</div>
