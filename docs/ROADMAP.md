# AnyOS roadmap: the 150 upgrades

Status as of AnyOS **v0.5.1**. Every item from the 150-upgrade list is tracked here; items without a status in the table below are **Planned** (not implemented yet). A tickable working copy of all 150 items is in [BUILD_LIST.md](../BUILD_LIST.md).

## Legend

- **Shipped v0.5.1** - implemented and verified in this release (Care, privacy & history batch).
- **Shipped v0.5.0** - onboarding, apps lifecycle, Pack variants, auto-fit, terminal tabs/splits, palette, Coach and updates.
- **Shipped earlier** - already delivered in v0.3.x or v0.4.x.
- **Partial** - a useful part is shipped; the remaining part is still planned.
- **Planned** - not implemented yet; kept on the backlog.

## v0.5.1 batch (15 shipped, 5 partial)

| # | Upgrade | Status | What shipped |
| --- | --- | --- | --- |
| 13 | Keyboard shortcut overlay (`Ctrl+?`) for both AnyOS and the guest desktop. | **Shipped v0.5.1** | F1 or Ctrl+? opens a shortcut sheet covering AnyOS and the Linux desktop; also in the command palette. |
| 57 | Scrollback search, copy-all, paste and font-zoom shortcuts. | **Shipped v0.5.1** | Terminal search bar with match counter and F3/Shift+F3 navigation; Copy/Copy all/Paste toolbar buttons and Ctrl+Shift+C/V; Ctrl++/-/0 zoom; native Windows clipboard bridge without browser permission prompts. |
| 58 | Terminal themes and font-size settings. | **Shipped v0.5.1** | Four terminal themes (Dark, Midnight blue, Light, High contrast) and 9-28 px font size persisted in localStorage and applied live to every open pane. |
| 59 | Safe saved command snippets with "Explain this command before running". | **Shipped v0.5.1** | Snippets drawer with five safe defaults and custom snippets; Run always shows the command and explanation first, and only sends to the active shell after confirmation. |
| 60 | Guest service port list with one-click "Open in Windows browser". | **Shipped v0.5.1** | Ports dialog lists TCP listeners from ss inside the running guest (system ports filtered) and offers Forward & open; verified with python http.server 8123. |
| 61 | Port-forwarding manager for common dev ports (3000, 5173, 8000, etc.). | **Shipped v0.5.1** | Ten presets: 3000, 3001, 5173, 4173, 5000, 8000, 8080, 8888, 5432, 6379. |
| 73 | One-click backup of the guest home directory to a Windows zip/folder. | **Shipped v0.5.1** | Backups dialog archives the Linux home folder over SSH to AnyOS\Backups\home-<machine>-<stamp>.tar.gz, skipping ~/AnyOS, caches and heavy build trees; verified archive contents. |
| 86 | Disk compact tool: fstrim guest, shrink overlay, show reclaimed space. | **Shipped v0.5.1** | Backups dialog Compact disk runs qemu-img convert -c on the stopped overlay, preserves the backing file, passes qemu-img check, and reports reclaimed space; verified 140.9 MB -> 7.9 MB and rebooted the compacted machine. |
| 88 | One-click cleanup assistant for old downloads, unused images and orphaned overlays. | **Shipped v0.5.1** | Settings Scan for cleanup lists old downloads, unused images (protecting current Workbench and every overlay chain), orphan VM folders and qemu.previous with sizes; Delete selected requires confirmation; verified 3 dummy items freed 6 MB while the real image stayed. |
| 99 | Diagnostics bundle export (logs, versions, disk checks) with a privacy preview. | **Shipped v0.5.1** | Settings creates a local zip with summary.json, diagnostics.txt and last 80 QEMU start lines; preview lists every entry and confirms no passwords/tokens; bundle verified to exclude agent token and guest password. |
| 102 | Settings and machine-config backup/restore across PCs. | **Shipped v0.5.1** | Settings Export/Import config writes JSON with settings (password blanked) and machine configs (resources, display mode, ports, profile); import restores settings and applies configs to matching stopped machines, reporting skipped/unmatched ones; verified round-trip. |
| 110 | "Report a problem" that prepares a local report the user can review before sending. | **Shipped v0.5.1** | Diagnostics dialog offers an editable Markdown report, Copy report (native clipboard, verified), Copy bundle path and Open GitHub issue prefilled with the reviewed text. |
| 117 | Audit log of installs, downloads, updates, shared-file changes and power actions. | **Shipped v0.5.1** | Local audit.log records VM start/stop/delete, terminal opens, Pack/App install/update/uninstall, restore/backup, update installs, home backup, cleanup, compact, config/diagnostics and token rotation; Settings View history lists entries with Clear history. |
| 123 | Local privacy report proving no telemetry and showing what logs exist. | **Shipped v0.5.1** | Settings Privacy report lists AnyOS network destinations, local files/folders with sizes and notes; confirms telemetry: none. |
| 124 | One-click guest-agent token rotation. | **Shipped v0.5.1** | Settings Rotate token restarts the guest agent with a fresh secret and folder sync; verified old token returns 401 and new token returns 200 on /health. |
| 14 | “Did you know?” tips in loading, empty and success states. | **Partial** | Empty/search-state Did-you-know tips appear in Apps and Packs; loading and success-state tips are not everywhere yet. |
| 26 | Pack recommendations based on hardware, free disk and already-installed packs. | **Partial** | Packs show up to two Suggested badges based on free space inside Linux and installed packs, and auto-suggest Lite when full does not fit; hardware-based heuristics are not included yet. |
| 101 | Update history: installed versions, dates, signatures and changelog. | **Partial** | Update install events (version + channel) are recorded in the local history; signatures/changelog details are not stored per update yet. |
| 149 | Learning milestones: first VM, first terminal command, first shared file, first Pack installed. | **Partial** | Learn shows six local milestones (first machine, desktop opened, terminal opened, shared file, Pack/App installed, restore point or backup). It tracks opens, not a specific first command. |
| 150 | “What’s new” tour after each update highlighting only features relevant to that user. | **Partial** | What's-new dialog appears once after version change and on demand with the new feature highlights; it is not personalised per user. |
## v0.5.0 sprint (the 10 highlighted items)

| # | Upgrade | Status | What shipped |
| --- | --- | --- | --- |
| 1 | ⭐ Guided first-launch checklist inside Workbench: open browser, terminal, files, save a restore point, share a file — with remembered progress. | **Shipped v0.5.0** | Workbench Tkinter checklist (browser, terminal, files, share a file, restore point) with progress saved in ~/.config/anyos/checklist.json; auto-ticked share/restore markers; autostart once + Desktop/Applications launcher. |
| 2 | ⭐ “What do you want to do?” launcher on first desktop open: Learn Linux, Code, Write, Study, Build, Tinker. | **Shipped v0.5.0** | First-open "What do you want to do?" modal with Learn Linux / Code / Write / Study / Build / Tinker; choice saved on the machine (per VM). |
| 16 | ⭐ Install, update and uninstall actions for the Apps catalog, matching Packs. | **Shipped v0.5.0** | Apps catalog now has Install, Update (--only-upgrade) and Uninstall per app, with confirmations naming packages and free space; backend commands install_app/update_app/uninstall_app + list_installed_apps. |
| 25 | ⭐ “Lite” and “Full” variants for large packs so small disks can install just the core tools. | **Shipped v0.5.0** | Seven large packs (Data & AI, Game development, 3D/CAD/PCB, Arduino & electronics, Video & streaming, Home server, Study & notes) offer Lite and Full variants with separate packages, size and disk estimates; Full is default. |
| 50 | ⭐ Auto-fit guest desktop resolution to the AnyOS window via XRandR/virtio-gpu. | **Shipped v0.5.0** | Display resizes are debounced and sent to fit_guest_display, which finds the desktop DISPLAY/XAUTHORITY, selects the connected XRandR output, reuses or adds a mode via cvt/xrandr --newmode/--addmode, and sets it (clamped to 2560x1440, multiples of 8). Toggle in Settings; unsupported guests keep their resolution. |
| 56 | ⭐ Terminal tabs and split panes. | **Shipped v0.5.0** | Terminal workspace with up to 8 tabs and up to 4 panes per tab (split right / split down), each pane its own SSH PTY shell; per-pane status, reconnect and close; hidden tabs stay alive with correct per-pane resize. |
| 76 | ⭐ Native GPU/3D presenter (GL/Vulkan) with per-VM GPU mode and software fallback. | **Partial** | Per-VM display mode Auto (default, software VNC) / Hardware 3D / Compatible VNC is implemented and the GL presenter starts a real virtio-vga-gl + SDL owned window that shows the Xfce desktop with virgl glamor active in the guest. It is opt-in because testing on the RTX 4060 host showed the SDL/GL window could go black or stop updating after focus/modeset changes, which is not reliable enough to be the default. Startup automatically falls back to VNC if GL fails or its window does not appear, and records why. Auto-fit resolution works in VNC. |
| 96 | ⭐ Update channel selector (Stable/Beta) plus notify/download/install preferences. | **Shipped v0.5.0** | Settings has Stable/Beta channel, check on start, notify and opt-in download/install automatically. Backend check_app_update/install_app_update use signed latest.json manifests; Beta finds the newest prerelease with latest.json and falls back to Stable with a note; startup follow-through respects preferences. |
| 126 | ⭐ Global command palette (`Ctrl+K`) for every action and screen. | **Shipped v0.5.0** | Global Ctrl+K command palette (also Quick actions button in the sidebar) searches screens and per-machine actions (open desktop, terminal, start, pause, stop, shared folder) with arrow keys/Enter; yields while a terminal or desktop overlay is focused. |
| 141 | ⭐ Offline “Linux coach” assistant that explains errors using local docs and suggests next steps. | **Shipped v0.5.0** | Offline Linux Coach screen with 22 local topics covering common errors and how-to questions: matches pasted text with regex/keywords, explains meaning, numbered next steps, copyable commands, warnings, related Learn link. No network. |

## Shipped or partial from earlier / related items

| # | Upgrade | Status | Notes |
| --- | --- | --- | --- |
| 76 | Native GPU/3D presenter (GL/Vulkan) with per-VM GPU mode and software fallback. | Partial | Opt-in Hardware 3D presenter implemented (virtio-vga-gl + SDL GL owned window, virtio window selection fix, auto-fallback); default stays reliable software VNC because native presentation was not stable after focus/modeset changes in testing. Auto-fit resolution verified in VNC. |
| 4 | Starter-project folders in `~/AnyOS` per preset (HTML page, Python script, Arduino sketch, spreadsheet, etc.). | Shipped v0.5.0 | Each launcher role writes starter files into the shared folder (~/AnyOS/Starter): HTML, Python, Bash, C/Makefile, Arduino sketch, notes, study plan, etc. Existing files are never overwritten. |
| 5 | Plain-language “What does this mean?” panel for technical terms and errors, with a “Why this matters” sentence. | Partial | Linux Coach gives plain-language meanings and next steps for common errors and some terms; there is no inline glossary popover on every label yet. |
| 9 | Automatic safe defaults for new VMs based on host capacity and free disk. | Shipped earlier | Host-aware recommended RAM/vCPU/disk defaults and one-time Workbench auto-tune (v0.4.0) plus host-capacity-aware Tune panel. |
| 10 | Friendlier progress copy and “what’s happening now” explanations during setup and downloads. | Shipped earlier | Automatic setup streams step-by-step progress and failure explanations; Packs/Apps stream install output lines (v0.3-v0.5). |
| 12 | Dismissible desktop tour on first Xfce login pointing out menu, terminal, files and Start Here. | Partial | First Workbench login shows the guided First Steps checklist (and it can be reopened from the Desktop); it is a checklist window rather than an animated desktop tour. |
| 15 | One-click “Start over safely” dialog that explains exactly what is kept and what is removed. | Shipped earlier | Settings > Start over explains kept vs removed items before resetting. |
| 17 | Persist installed app state across restarts like Packs now do. | Shipped v0.5.0 | Installed apps are recorded in ~/.local/share/anyos/apps/<id>.list inside the guest and read back by the Apps page after restarts; Uninstall removes only packages recorded at install time. |
| 29 | Disk-space warning before installs: “This needs X GB inside Linux; Y GB free.” | Partial | Packs and Apps confirmations now show free space inside Linux and warn when a chosen Pack variant needs more than is free (plus live storage alerts/extension from v0.4.1). Exact per-app download estimates are not known before apt resolves them. |
| 44 | VM hardware editor while stopped: RAM, vCPU, disk, network, USB, display. | Partial | Tune edits RAM, vCPU, disk (stopped) and display/3D mode; network/USB device editing is not in the panel. |
| 45 | Live disk growth for Linux guests, expanding partitions and filesystems through the agent. | Shipped earlier | Live disk growth via QEMU block_resize + online growpart/resize2fs or XFS/btrfs/LVM (v0.4.0) and automatic low-storage alerts with live extension (v0.4.1). |
| 48 | Audio output from guest to Windows with a volume/mute control. | Partial | Guest audio output works through QEMU HDA + PulseAudio with auto-unmute (v0.3.1); there is no separate volume/mute control in the AnyOS toolbar. |
| 51 | Seamless/fullscreen toggle with remembered window size and position. | Partial | Fullscreen-on-open setting and Ctrl+Alt+Shift+F toggle exist; window size/position is not remembered per machine. |
| 55 | Restore-point browser with timestamps, notes, sizes and delete. | Shipped earlier | Named restore points with timestamps, labels and Delete in Backups; full VM backups list size/date and restore as a new machine (v0.4.0). |
| 97 | Content-update progress dialog and an explicit “roll back this content update” button. | Partial | A failed engine update automatically falls back to the previous engine at start; there is no interactive rollback button for content updates yet. |
| 100 | Crash recovery that keeps the VM alive, reopens the display and offers logs. | Partial | Display auto-reconnect, machine state reconciliation after crashes and storage safety net exist; there is no dedicated crash report/reopen flow with logs. |
| 103 | “Run self-test” button covering engine, Workbench, shares, network and agent end to end. | Partial | Doctor/SelfCare checks engine, Workbench content, storage and agent health; there is no single end-to-end self-test button yet. |
| 109 | In-app release-notes viewer for app and content updates. | Partial | Settings shows release notes for an available app update; there is no dedicated in-app history viewer for app and content updates. |
| 145 | “Explain this command/error” button on selected terminal text and toast errors. | Partial | Linux Coach explains selected terminal text pasted by hand; there is no selection context-menu "Explain this" button inside the terminal yet. |
| 149 | Learning milestones: first VM, first terminal command, first shared file, first Pack installed. | Partial | The guest First Steps checklist tracks browser, terminal, files, shared file and restore point; there are no cross-app badges/page for all milestones. |

## Full list by theme

### Beginner onboarding & UX (1–15)

| # | Upgrade | Status |
| --- | --- | --- |
| 1 | ⭐ Guided first-launch checklist inside Workbench: open browser, terminal, files, save a restore point, share a file — with remembered progress. (highlighted) | Shipped v0.5.0 |
| 2 | ⭐ “What do you want to do?” launcher on first desktop open: Learn Linux, Code, Write, Study, Build, Tinker. (highlighted) | Shipped v0.5.0 |
| 3 | Role presets (Student, Developer, Creator, Tinkerer, Office) that choose packs, wallpaper, starter files and settings. | Planned |
| 4 | Starter-project folders in `~/AnyOS` per preset (HTML page, Python script, Arduino sketch, spreadsheet, etc.). | Shipped v0.5.0 |
| 5 | Plain-language “What does this mean?” panel for technical terms and errors, with a “Why this matters” sentence. | Partial |
| 6 | Contextual `?` help buttons on every screen that open the matching Learn section. | Planned |
| 7 | Built-in interactive first-hour tutorial VM that can be reset on demand. | Planned |
| 8 | First-run hardware check wizard explaining RAM, CPU and disk, and recommending safe VM defaults. | Planned |
| 9 | Automatic safe defaults for new VMs based on host capacity and free disk. | Shipped earlier |
| 10 | Friendlier progress copy and “what’s happening now” explanations during setup and downloads. | Shipped earlier |
| 11 | Guided shared-folder demo: drop a file on Windows, see it in Linux, send one back. | Planned |
| 12 | Dismissible desktop tour on first Xfce login pointing out menu, terminal, files and Start Here. | Partial |
| 13 | Keyboard shortcut overlay (`Ctrl+?`) for both AnyOS and the guest desktop. | Shipped v0.5.1 |
| 14 | “Did you know?” tips in loading, empty and success states. | Partial |
| 15 | One-click “Start over safely” dialog that explains exactly what is kept and what is removed. | Shipped earlier |

### Workbench, Packs & apps (16–35)

| # | Upgrade | Status |
| --- | --- | --- |
| 16 | ⭐ Install, update and uninstall actions for the Apps catalog, matching Packs. (highlighted) | Shipped v0.5.0 |
| 17 | Persist installed app state across restarts like Packs now do. | Shipped v0.5.0 |
| 18 | “Update pack” button with the changed download/disk size. | Planned |
| 19 | Install queue for multiple packs/apps with combined progress and cancel controls. | Planned |
| 20 | Per-pack uninstall options: keep shared dependencies, or deep clean. | Planned |
| 21 | Offline pack/cache export and import so software can be moved to another PC without internet. | Planned |
| 22 | App screenshots, icons and “what it replaces on Windows” lines in the catalog. | Planned |
| 23 | “Find a Linux alternative” search: type a Windows app name, get native/Flatpak options. | Planned |
| 24 | More Packs: Web Dev, Robotics/ROS 2, LaTeX, Music Production, Photography, Homelab, Kids Coding, Language Learning, Light Video Editing. | Planned |
| 25 | ⭐ “Lite” and “Full” variants for large packs so small disks can install just the core tools. (highlighted) | Shipped v0.5.0 |
| 26 | Pack recommendations based on hardware, free disk and already-installed packs. | Partial |
| 27 | App shortcuts in the Library that launch a guest application directly. | Planned |
| 28 | Per-package progress, ETA and download speed breakdown during installs. | Planned |
| 29 | Disk-space warning before installs: “This needs X GB inside Linux; Y GB free.” | Partial |
| 30 | One-click Flatpak + Flathub setup for apt-based machines. | Planned |
| 31 | Desktop shortcut to GNOME Software / KDE Discover / Xfce software centre. | Planned |
| 32 | Curated “Starter essentials” pack for users who want a fuller toolbox in one click. | Planned |
| 33 | “My setup recipe” save/restore of installed apps and packs for new machines. | Planned |
| 34 | App catalog refresh check so package names stay current with distro repos. | Planned |
| 35 | Post-install “Where is it?” toast with a button to open the new app. | Planned |

### Distros, VMs & devices (36–55)

| # | Upgrade | Status |
| --- | --- | --- |
| 36 | More verified desktop distros: Fedora Workstation, Pop!_OS, Linux Mint, elementary, openSUSE Tumbleweed, CachyOS, Bazzite, Kali. | Planned |
| 37 | Distro filters and sorting by size, difficulty, desktop, family and purpose. | Planned |
| 38 | “Best for beginners” badges based on real AnyOS testing. | Planned |
| 39 | Compatibility badges per distro: agent, shared folders, clipboard, auto-resize, snapshots. | Planned |
| 40 | Custom ISO wizard with automatic distro detection and metadata suggestions. | Planned |
| 41 | Image library manager: verify, rename, delete, re-download and see disk usage. | Planned |
| 42 | Explicit “reuse this image” flow for creating a second VM from cached images. | Planned |
| 43 | VM clone, rename, duplicate, archive and export/import (`.qcow2`/`.ova`). | Planned |
| 44 | VM hardware editor while stopped: RAM, vCPU, disk, network, USB, display. | Partial |
| 45 | Live disk growth for Linux guests, expanding partitions and filesystems through the agent. | Shipped earlier |
| 46 | Drag-and-drop files onto a VM card to copy them into the machine. | Planned |
| 47 | USB passthrough with a clear device picker. | Planned |
| 48 | Audio output from guest to Windows with a volume/mute control. | Partial |
| 49 | Multi-monitor / second-display windows for VMs. | Planned |
| 50 | ⭐ Auto-fit guest desktop resolution to the AnyOS window via XRandR/virtio-gpu. (highlighted) | Shipped v0.5.0 |
| 51 | Seamless/fullscreen toggle with remembered window size and position. | Partial |
| 52 | Network mode picker: NAT, host-only, bridged, with plain-language warnings. | Planned |
| 53 | Per-VM network kill switch for offline practice machines. | Planned |
| 54 | Scheduled snapshots and “save a restore point before this?” prompts. | Planned |
| 55 | Restore-point browser with timestamps, notes, sizes and delete. | Shipped earlier |

### Terminal, files & sharing (56–75)

| # | Upgrade | Status |
| --- | --- | --- |
| 56 | ⭐ Terminal tabs and split panes. (highlighted) | Shipped v0.5.0 |
| 57 | Scrollback search, copy-all, paste and font-zoom shortcuts. | Shipped v0.5.1 |
| 58 | Terminal themes and font-size settings. | Shipped v0.5.1 |
| 59 | Safe saved command snippets with “Explain this command before running”. | Shipped v0.5.1 |
| 60 | Guest service port list with one-click “Open in Windows browser”. | Shipped v0.5.1 |
| 61 | Port-forwarding manager for common dev ports (3000, 5173, 8000, etc.). | Shipped v0.5.1 |
| 62 | Built-in SFTP/file browser panel for VMs. | Planned |
| 63 | Shared-folder controls: pause, sync now, interval, per-folder excludes. | Planned |
| 64 | Sync activity log with file counts, sizes and retry. | Planned |
| 65 | Conflict resolver UI with side-by-side compare and “keep both”. | Planned |
| 66 | Shared-folder trash/version history for accidental deletes and edits. | Planned |
| 67 | “Send to PC” right-click action inside Xfce. | Planned |
| 68 | Auto-export guest screenshots into Windows `Pictures/AnyOS`. | Planned |
| 69 | Global clipboard sync toggle, including image support. | Planned |
| 70 | Clipboard history with auto-clear for secrets. | Planned |
| 71 | Drag-and-drop from Windows Explorer into a running VM window. | Planned |
| 72 | Right-click “Open in Linux” Windows Explorer integration for folders/files. | Planned |
| 73 | One-click backup of the guest home directory to a Windows zip/folder. | Shipped v0.5.1 |
| 74 | Shared-folder health check and permission repair tool. | Planned |
| 75 | “Move files to another VM” transfer flow. | Planned |

### Performance, graphics & storage (76–95)

| # | Upgrade | Status |
| --- | --- | --- |
| 76 | ⭐ Native GPU/3D presenter (GL/Vulkan) with per-VM GPU mode and software fallback. (highlighted) | Partial |
| 77 | GPU compatibility check with per-app guidance (Blender, CAD, games). | Planned |
| 78 | Performance modes: Low / Balanced / High graphics quality. | Planned |
| 79 | Live CPU, RAM, disk and network graphs for VM and host. | Planned |
| 80 | Guest process/task monitor in the AnyOS UI. | Planned |
| 81 | Resource sliders while running (hot-add vCPU/RAM where supported). | Planned |
| 82 | Automatic idle suspend/resume, with “keep running while I’m away” toggle. | Planned |
| 83 | Power-aware behavior: pause VMs on battery/low power and resume on AC. | Planned |
| 84 | Fast-start snapshot for Workbench so first open feels instantaneous. | Planned |
| 85 | Optional background preload of the default Workbench at app launch. | Planned |
| 86 | Disk compact tool: fstrim guest, shrink overlay, show reclaimed space. | Shipped v0.5.1 |
| 87 | Storage dashboard showing actual vs virtual disk usage per VM, plus images/caches. | Planned |
| 88 | One-click cleanup assistant for old downloads, unused images and orphaned overlays. | Shipped v0.5.1 |
| 89 | Snapshot thinning/retention policy. | Planned |
| 90 | Virtual disk health check and repair wizard. | Planned |
| 91 | Network speed tuning and proxy configuration for QEMU user networking. | Planned |
| 92 | Memory ballooning driver integration for better host memory sharing. | Planned |
| 93 | Host CPU load awareness to avoid saturating Windows. | Planned |
| 94 | Benchmark button with score and tuning recommendations. | Planned |
| 95 | Battery/thermal-aware “quiet mode” for VM workloads. | Planned |

### Reliability, updates & self-care (96–110)

| # | Upgrade | Status |
| --- | --- | --- |
| 96 | ⭐ Update channel selector (Stable/Beta) plus notify/download/install preferences. (highlighted) | Shipped v0.5.0 |
| 97 | Content-update progress dialog and an explicit “roll back this content update” button. | Partial |
| 98 | Doctor detail view with per-check “Fix” and “Re-run this check” buttons. | Planned |
| 99 | Diagnostics bundle export (logs, versions, disk checks) with a privacy preview. | Shipped v0.5.1 |
| 100 | Crash recovery that keeps the VM alive, reopens the display and offers logs. | Partial |
| 101 | Update history: installed versions, dates, signatures and changelog. | Partial |
| 102 | Settings and machine-config backup/restore across PCs. | Shipped v0.5.1 |
| 103 | “Run self-test” button covering engine, Workbench, shares, network and agent end to end. | Partial |
| 104 | Safe-mode launch without packs/shares to isolate problems. | Planned |
| 105 | Per-component repair actions for engine, Workbench, agent and shared folders. | Planned |
| 106 | Full offline Help Center installed with the app. | Planned |
| 107 | Storage alerts before downloads with one-click cleanup. | Planned |
| 108 | Health badges and “why is this machine slow?” diagnostics for every VM. | Planned |
| 109 | In-app release-notes viewer for app and content updates. | Partial |
| 110 | “Report a problem” that prepares a local report the user can review before sending. | Shipped v0.5.1 |

### Security & privacy (111–125)

| # | Upgrade | Status |
| --- | --- | --- |
| 111 | Per-VM internet kill switch for safe offline practice. | Planned |
| 112 | Ephemeral VM preset that resets cleanly on every shutdown. | Planned |
| 113 | Encrypted VM disks with Windows Hello/password unlock. | Planned |
| 114 | Password-manager integration with one-click KeePassXC setup. | Planned |
| 115 | Auto-lock AnyOS on idle and require Windows Hello to resume. | Planned |
| 116 | Optional shared-folder malware scan (ClamAV) before opening files. | Planned |
| 117 | Audit log of installs, downloads, updates, shared-file changes and power actions. | Shipped v0.5.1 |
| 118 | Clipboard auto-clear timer and a “never sync passwords” rule. | Planned |
| 119 | Update-signing details panel showing the verified key fingerprint. | Planned |
| 120 | Secure wipe/delete VM with irreversible shred option. | Planned |
| 121 | Read-only vs read-write permission review for each shared folder. | Planned |
| 122 | Allowlisted-destination network mode for beginners. | Planned |
| 123 | Local privacy report proving no telemetry and showing what logs exist. | Shipped v0.5.1 |
| 124 | One-click guest-agent token rotation. | Shipped v0.5.1 |
| 125 | Clear warning when exporting snapshots/configs that may contain secrets. | Planned |

### Developer & power tools (126–140)

| # | Upgrade | Status |
| --- | --- | --- |
| 126 | ⭐ Global command palette (`Ctrl+K`) for every action and screen. (highlighted) | Shipped v0.5.0 |
| 127 | CLI companion: `anyos vm start`, `anyos pack install`, `anyos doctor`. | Planned |
| 128 | Windows Explorer right-click: “Open this folder in Linux terminal”. | Planned |
| 129 | VS Code / Cursor / Zed install shortcut with Remote-SSH config generator. | Planned |
| 130 | Dev-container stack pack (Podman/Docker, Compose, common runtimes). | Planned |
| 131 | Project templates: React/Vite, Python/FastAPI, Rust, Go, Embedded, Data notebook. | Planned |
| 132 | Guest port auto-preview: detect a dev server and offer to open it in the Windows browser. | Planned |
| 133 | Optional Windows Terminal profile and shell completion install. | Planned |
| 134 | Export/import VM configuration as JSON and shareable presets. | Planned |
| 135 | Scoped Git credential sharing and SSH agent forwarding with explicit permission prompts. | Planned |
| 136 | “Open in AnyOS” context-menu action for files/folders on Windows. | Planned |
| 137 | Workspace folders that map a Windows project directory into a chosen VM path. | Planned |
| 138 | Scheduled backups of projects and VM configs. | Planned |
| 139 | Localhost-only, token-protected automation API for scripts. | Planned |
| 140 | Plugin SDK / extension API for custom screens, actions and integrations. | Planned |

### Learning, AI & community (141–150)

| # | Upgrade | Status |
| --- | --- | --- |
| 141 | ⭐ Offline “Linux coach” assistant that explains errors using local docs and suggests next steps. (highlighted) | Shipped v0.5.0 |
| 142 | Optional user-consented AI helper (bring-your-own key or local model) with a clear privacy badge. | Planned |
| 143 | Natural-language action planner: “Set up a Python web-server machine” → proposed steps, user confirms. | Planned |
| 144 | Interactive lessons with checkable tasks and progress badges. | Planned |
| 145 | “Explain this command/error” button on selected terminal text and toast errors. | Partial |
| 146 | Curated project gallery with one-click template VMs and screenshots. | Planned |
| 147 | Community pack and distro recommendations with verified-contributor badges. | Planned |
| 148 | Shareable setup recipes (safe JSON, no credentials) imported from a URL with preview. | Planned |
| 149 | Learning milestones: first VM, first terminal command, first shared file, first Pack installed. | Partial |
| 150 | “What’s new” tour after each update highlighting only features relevant to that user. | Partial |

## Summary counts

- Shipped v0.5.1: 15
- Shipped v0.5.0: 11
- Shipped earlier: 5
- Partial: 17
- Planned: 102
- Total: 150

## Backlog principles

- Downloads and installs stay opt-in and explicit; checking for app updates only fetches signed release manifests.
- No telemetry. The offline Coach and checklist send nothing anywhere.
- Self-improvement is bounded: verified content updates, automatic engine rollback on failed start, and restore points; the app never modifies its own source.
