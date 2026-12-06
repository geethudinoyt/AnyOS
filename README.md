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
- **Add any distro** — paste an ISO link (CachyOS, Bazzite, Nobara, Qubes, next month's release) and it joins your catalog
- **A page per distro** — screenshots, licence-attributed images, package manager, release model, highlights and links, scraped and bundled so it works offline
- **Starter kits** — choose "Robotics and drones", "Web development", "Data and AI" or "CS basics" and the machine installs the toolchain and a START-HERE guide for you
- **Learn** — a reason-based distro chooser, the ten commands that cover most days, a glossary and reading that carries across every distro
- **One-click boot** — download, verify, create and start in a single flow
- **One-click desktop** — turn a server image into a GNOME desktop from inside the running machine
- **Suspend instead of shutting down** — close AnyOS and your machines come back in a second, not after a cold boot
- **Shared folders** — every machine gets `~/AnyOS` and a matching folder on Windows; a small guest agent keeps both sides in step automatically, with send/collect as a fallback
- **A real terminal** — open a shell inside the machine with a proper PTY; vim, htop and less all behave
- **Machine health** — CPU, memory and free disk straight from inside the guest, not guessed from the host
- **Guest notices** — pending updates, a required restart, failed services and low disk, shown on the machine card
- **Settings that matter** — the account created inside new machines, default RAM/CPU/disk, and where files live
- **1920×1080 guest display** through a QEMU EDID, not an upscaled 1280×800
- **Keyboard and clipboard that behave** — Ctrl, Alt, Shift and Super reach the guest, and cut text goes both ways
- **No telemetry. Ever.**

## Screens

| Library | Distros | Learn |
|---|---|---|
| ![Library](docs/media/library.png) | ![Distros](docs/media/catalog.png) | ![Learn](docs/media/learn.png) |

| Terminal |
|---|
| ![A shell inside the machine](docs/media/terminal.png) |

## Built for students

Most VM managers hand you a login prompt and wish you luck. AnyOS tries to
answer the two questions that actually stop people: *which distro* and *what do
I do now*.

- **Learn** ranks distros against what you came to do — learn, code, run servers,
  build robots, study security, revive old hardware — and says why.
- **Starter kits** install a real toolchain inside the machine (compiler, git,
  Python, CMake, ARM cross-compiler, Jupyter…), then drop a `START-HERE.md` in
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
  units and low disk, computed inside the guest (cached a minute) and surfaced on
  the card instead of being buried in a terminal.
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
- **SSH** is the second channel: it installs the desktop, mounts the shared folder and moves files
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
│  ├─ components/          Titlebar, sidebar, distro tiles
│  ├─ data/                Curated facts + scraped media manifest
│  ├─ lib/                 Store, API, router, media helpers
│  ├─ screens/             Library, Catalog, Distro, Create, Display, Settings
│  └─ styles/              Design tokens and global styles
├─ src-tauri/
│  ├─ src/
│  │  ├─ qemu.rs           Binary discovery, acceleration detection
│  │  ├─ vm.rs             Lifecycle, QEMU arguments, desktop install, share sync
│  │  ├─ store.rs          On-disk machine records
│  │  ├─ settings.rs       Account, defaults, folders
│  │  ├─ seed.rs           cloud-init FAT seed builder
│  │  ├─ vnc.rs            WebSocket ↔ TCP VNC bridge
│  │  └─ catalog.rs        Distro catalog + resumable downloads
│  └─ catalog.json         The distro list
├─ public/distros/         Downloaded logos + screenshots (offline)
├─ scripts/                Scraper, media optimiser, automation helpers
├─ docs/                   Measurements, traps and screenshots
└─ spike/                  Engine validation notes and scripts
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

Files are ordinary files on both sides — no image, no cache, no driver to break.

## Verified

| Test | Result |
|---|---|
| QEMU 11.1.0 on Windows 11 Home | ✅ |
| WHPX acceleration | ✅ |
| Ubuntu 24.04.5 cloud image boot | ✅ 26 s to login |
| cloud-init NoCloud seed | ✅ user, key, hostname |
| SSH into the guest | ✅ key-based, passwordless sudo |
| GNOME 46 desktop inside the app | ✅ autologin, 1920×1080, 1:1 pixels |
| One-click desktop install | ✅ live progress over SSH |
| Shared folders (both directions) | ✅ live via the agent, send/collect as fallback |
| Folder deletions | ✅ removed on one side, gone on the other within a tick |
| Timestamp stability | ✅ identical mtimes on both sides, so copies settle |
| Guest agent health | ✅ CPU/RAM/disk reported from inside the guest |
| Guest notices | ✅ "43 updates" read from the guest's own state |
| Terminal | ✅ real PTY; `uname`, `whoami` and full-screen apps work |
| Per-machine console password | ✅ generated at creation, no shared default |
| Suspend / resume | ✅ `VM status: paused`, resume back to running |
| Starter kits | ✅ every package resolves in Ubuntu 24.04 |
| Custom distro by ISO URL | ✅ added, listed, own page, removable |
| Keyboard modifiers (Ctrl/Alt/Shift/Super) | ✅ after disabling QEMU's extended key events |
| Second app launch | ✅ focuses the existing window |
| `-cpu host` under WHPX | ⚠️ faults — use `Skylake-Client-v4` |
| 3D acceleration through VNC | ❌ see below |
| vvfat shared folder | ❌ aborts the VM on bulk writes |

### Why 3D is still software-rendered

`virtio-vga-gl` plus `-display egl-headless` does start on this build and the
guest does report `+virgl`, but every GL command fails
(`virtio_gpu_virgl_process_cmd: ctrl 0x103, error 0x1203`) and QEMU can no longer
even `screendump` the framebuffer — so neither VNC nor the guest gets usable 3D.
Blender and CAD run on `llvmpipe`, which is why the defaults offer more vCPUs.
Real acceleration needs a native presenter (a GL-capable QEMU window embedded in
the app), which is the next engine project — not something a VNC transport can
fake.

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
- [ ] Native GL presenter (real 3D for CAD and Blender)
- [ ] Instant resume (auto-snapshot + pause on close)
- [ ] Background two-way folder sync (no button)
- [ ] Custom Rust RFB decoder + WebGL renderer
- [ ] Managed catalog for organisations
- [ ] Signed installer and auto-update

## License

AnyOS is **MIT** licensed. It bundles **QEMU**, which is **GPLv2** — see [NOTICE](NOTICE).

---

<div align="center">
<sub>Built with QEMU, Tauri and an unreasonable amount of care about pixels.</sub>
</div>
