# AnyOS build list: 150 core + 18 extension upgrades (168 total)

Status as of **AnyOS v0.16.0**. This is the working checklist of every upgrade in the original 150-item list plus the 18 extension ideas added on 2027-01-02, grouped by theme. Items 1-150 keep the original numbering; extension items are 151-168.

- **Done and verified:** 117 of 168 -- checked boxes (`Shipped v0.16.0`, `Shipped v0.15.0`, `Shipped v0.14.0`, `Shipped v0.12.0`, `Shipped v0.11.0`, `Shipped v0.10.0`, `Shipped v0.8.0`, `Shipped v0.7.0`, `Shipped v0.6.0`, `Shipped v0.5.1`, `Shipped v0.5.0`, `Shipped earlier`); all 117 are from the core 150
- **Started / partial:** 0 -- no item is left Partial
- **Not started yet:** 51 -- 33 from the core 150 plus 18 extension items, unchecked and labelled `Planned`
- **Details, notes and what shipped for each item:** [docs/ROADMAP.md](docs/ROADMAP.md)

How to use this list:

- Tick a box only when the item is implemented **and verified** in the real debug app (or the relevant real environment).
- Partial items stay unchecked until the remaining scope is finished; their status label explains why.
- Keep the numbering stable -- items 1-150 match the original 150-feature request and items 151-168 match the extension list; both also match the tables in `docs/ROADMAP.md`.
- Update this file and `docs/ROADMAP.md` together in the same commit whenever an item ships.

## Build checklist

### Beginner onboarding & UX (1–15) -- 15/15 done

- [x] **1.** ⭐ Guided first-launch checklist inside Workbench: open browser, terminal, files, save a restore point, share a file — with remembered progress. *(Shipped v0.5.0)*
- [x] **2.** ⭐ “What do you want to do?” launcher on first desktop open: Learn Linux, Code, Write, Study, Build, Tinker. *(Shipped v0.5.0)*
- [x] **3.** Role presets (Student, Developer, Creator, Tinkerer, Office) that choose packs, wallpaper, starter files and settings. *(Shipped v0.15.0)*
- [x] **4.** Starter-project folders in `~/AnyOS` per preset (HTML page, Python script, Arduino sketch, spreadsheet, etc.). *(Shipped v0.5.0)*
- [x] **5.** Plain-language “What does this mean?” panel for technical terms and errors, with a “Why this matters” sentence. *(Shipped v0.12.0)*
- [x] **6.** Contextual `?` help buttons on every screen that open the matching Learn section. *(Shipped v0.10.0)*
- [x] **7.** Built-in interactive first-hour tutorial VM that can be reset on demand. *(Shipped v0.16.0)*
- [x] **8.** First-run hardware check wizard explaining RAM, CPU and disk, and recommending safe VM defaults. *(Shipped v0.10.0)*
- [x] **9.** Automatic safe defaults for new VMs based on host capacity and free disk. *(Shipped earlier)*
- [x] **10.** Friendlier progress copy and “what’s happening now” explanations during setup and downloads. *(Shipped earlier)*
- [x] **11.** Guided shared-folder demo: drop a file on Windows, see it in Linux, send one back. *(Shipped v0.11.0)*
- [x] **12.** Dismissible desktop tour on first Xfce login pointing out menu, terminal, files and Start Here. *(Shipped v0.14.0)*
- [x] **13.** Keyboard shortcut overlay (`Ctrl+?`) for both AnyOS and the guest desktop. *(Shipped v0.5.1)*
- [x] **14.** “Did you know?” tips in loading, empty and success states. *(Shipped v0.11.0)*
- [x] **15.** One-click “Start over safely” dialog that explains exactly what is kept and what is removed. *(Shipped earlier)*

### Workbench, Packs & apps (16–35) -- 14/20 done

- [x] **16.** ⭐ Install, update and uninstall actions for the Apps catalog, matching Packs. *(Shipped v0.5.0)*
- [x] **17.** Persist installed app state across restarts like Packs now do. *(Shipped v0.5.0)*
- [x] **18.** “Update pack” button with the changed download/disk size. *(Shipped v0.11.0)*
- [ ] **19.** Install queue for multiple packs/apps with combined progress and cancel controls. *(Planned)*
- [x] **20.** Per-pack uninstall options: keep shared dependencies, or deep clean. *(Shipped v0.11.0)*
- [ ] **21.** Offline pack/cache export and import so software can be moved to another PC without internet. *(Planned)*
- [ ] **22.** App screenshots, icons and “what it replaces on Windows” lines in the catalog. *(Planned)*
- [x] **23.** “Find a Linux alternative” search: type a Windows app name, get native/Flatpak options. *(Shipped v0.10.0)*
- [ ] **24.** More Packs: Web Dev, Robotics/ROS 2, LaTeX, Music Production, Photography, Homelab, Kids Coding, Language Learning, Light Video Editing. *(Planned)*
- [x] **25.** ⭐ “Lite” and “Full” variants for large packs so small disks can install just the core tools. *(Shipped v0.5.0)*
- [x] **26.** Pack recommendations based on hardware, free disk and already-installed packs. *(Shipped v0.11.0)*
- [x] **27.** App shortcuts in the Library that launch a guest application directly. *(Shipped v0.11.0)*
- [ ] **28.** Per-package progress, ETA and download speed breakdown during installs. *(Planned)*
- [x] **29.** Disk-space warning before installs: “This needs X GB inside Linux; Y GB free.” *(Shipped v0.12.0)*
- [x] **30.** One-click Flatpak + Flathub setup for apt-based machines. *(Shipped v0.10.0)*
- [ ] **31.** Desktop shortcut to GNOME Software / KDE Discover / Xfce software centre. *(Planned)*
- [x] **32.** Curated “Starter essentials” pack for users who want a fuller toolbox in one click. *(Shipped v0.10.0)*
- [x] **33.** “My setup recipe” save/restore of installed apps and packs for new machines. *(Shipped v0.15.0)*
- [x] **34.** App catalog refresh check so package names stay current with distro repos. *(Shipped v0.12.0)*
- [x] **35.** Post-install “Where is it?” toast with a button to open the new app. *(Shipped v0.10.0)*

### Distros, VMs & devices (36–55) -- 16/20 done

- [x] **36.** More verified desktop distros: Fedora Workstation, Pop!_OS, Linux Mint, Zorin OS, openSUSE Tumbleweed, CachyOS, Bazzite, Kali. *(Shipped v0.14.0 - all 8 verified; elementary OS was replaced by Zorin OS 18.2 Core with the owner's approval after its official site switched to expiring token links.)*
- [x] **37.** Distro filters and sorting by size, difficulty, desktop, family and purpose. *(Shipped v0.10.0)*
- [x] **38.** “Best for beginners” badges based on real AnyOS testing. *(Shipped v0.10.0)*
- [x] **39.** Compatibility badges per distro: agent, shared folders, clipboard, auto-resize, snapshots. *(Shipped v0.10.0)*
- [x] **40.** Custom ISO wizard with automatic distro detection and metadata suggestions. *(Shipped v0.10.0)*
- [x] **41.** Image library manager: verify, rename, delete, re-download and see disk usage. *(Shipped v0.14.0)*
- [x] **42.** Explicit “reuse this image” flow for creating a second VM from cached images. *(Shipped v0.12.0)*
- [x] **43.** VM clone, rename, duplicate, archive and export/import (`.qcow2`/`.ova`). *(Shipped v0.15.0)*
- [x] **44.** VM hardware editor while stopped: RAM, vCPU, disk, network, USB, display. *(Shipped v0.14.0)*
- [x] **45.** Live disk growth for Linux guests, expanding partitions and filesystems through the agent. *(Shipped earlier)*
- [ ] **46.** Drag-and-drop files onto a VM card to copy them into the machine. *(Planned)*
- [ ] **47.** USB passthrough with a clear device picker. *(Planned)*
- [x] **48.** Audio output from guest to Windows with a volume/mute control. *(Shipped v0.7.0)*
- [ ] **49.** Multi-monitor / second-display windows for VMs. *(Planned)*
- [x] **50.** ⭐ Auto-fit guest desktop resolution to the AnyOS window via XRandR/virtio-gpu. *(Shipped v0.5.0)*
- [x] **51.** Seamless/fullscreen toggle with remembered window size and position. *(Shipped v0.7.0)*
- [ ] **52.** Network mode picker: NAT, host-only, bridged, with plain-language warnings. *(Planned)*
- [x] **53.** Per-VM network kill switch for offline practice machines. *(Shipped v0.8.0)*
- [x] **54.** Scheduled snapshots and “save a restore point before this?” prompts. *(Shipped v0.16.0)*
- [x] **55.** Restore-point browser with timestamps, notes, sizes and delete. *(Shipped earlier)*

### Terminal, files & sharing (56–75) -- 17/20 done

- [x] **56.** ⭐ Terminal tabs and split panes. *(Shipped v0.5.0)*
- [x] **57.** Scrollback search, copy-all, paste and font-zoom shortcuts. *(Shipped v0.5.1)*
- [x] **58.** Terminal themes and font-size settings. *(Shipped v0.5.1)*
- [x] **59.** Safe saved command snippets with “Explain this command before running”. *(Shipped v0.5.1)*
- [x] **60.** Guest service port list with one-click “Open in Windows browser”. *(Shipped v0.5.1)*
- [x] **61.** Port-forwarding manager for common dev ports (3000, 5173, 8000, etc.). *(Shipped v0.5.1)*
- [x] **62.** Built-in SFTP/file browser panel for VMs. *(Shipped v0.8.0)*
- [x] **63.** Shared-folder controls: pause, sync now, interval, per-folder excludes. *(Shipped v0.8.0)*
- [x] **64.** Sync activity log with file counts, sizes and retry. *(Shipped v0.8.0)*
- [x] **65.** Conflict resolver UI with side-by-side compare and “keep both”. *(Shipped v0.15.0)*
- [x] **66.** Shared-folder trash/version history for accidental deletes and edits. *(Shipped v0.15.0)*
- [x] **67.** “Send to PC” right-click action inside Xfce. *(Shipped v0.8.0)*
- [x] **68.** Auto-export guest screenshots into Windows `Pictures/AnyOS`. *(Shipped v0.16.0)*
- [ ] **69.** Global clipboard sync toggle, including image support. *(Planned)*
- [x] **70.** Clipboard history with auto-clear for secrets. *(Shipped v0.8.0)*
- [ ] **71.** Drag-and-drop from Windows Explorer into a running VM window. *(Planned)*
- [ ] **72.** Right-click “Open in Linux” Windows Explorer integration for folders/files. *(Planned)*
- [x] **73.** One-click backup of the guest home directory to a Windows zip/folder. *(Shipped v0.5.1)*
- [x] **74.** Shared-folder health check and permission repair tool. *(Shipped v0.8.0)*
- [x] **75.** “Move files to another VM” transfer flow. *(Shipped v0.8.0)*

### Performance, graphics & storage (76–95) -- 16/20 done

- [x] **76.** ⭐ Native GPU/3D presenter (GL/Vulkan) with per-VM GPU mode and software fallback. *(Shipped v0.7.0)*
- [x] **77.** GPU compatibility check with per-app guidance (Blender, CAD, games). *(Shipped v0.7.0)*
- [x] **78.** Performance modes: Low / Balanced / High graphics quality. *(Shipped v0.7.0)*
- [x] **79.** Live CPU, RAM, disk and network graphs for VM and host. *(Shipped v0.6.0)*
- [x] **80.** Guest process/task monitor in the AnyOS UI. *(Shipped v0.6.0)*
- [ ] **81.** Resource sliders while running (hot-add vCPU/RAM where supported). *(Planned)*
- [x] **82.** Automatic idle suspend/resume, with “keep running while I’m away” toggle. *(Shipped v0.7.0)*
- [x] **83.** Power-aware behavior: pause VMs on battery/low power and resume on AC. *(Shipped v0.7.0)*
- [ ] **84.** Fast-start snapshot for Workbench so first open feels instantaneous. *(Planned)*
- [x] **85.** Optional background preload of the default Workbench at app launch. *(Shipped v0.7.0)*
- [x] **86.** Disk compact tool: fstrim guest, shrink overlay, show reclaimed space. *(Shipped v0.5.1)*
- [x] **87.** Storage dashboard showing actual vs virtual disk usage per VM, plus images/caches. *(Shipped v0.6.0)*
- [x] **88.** One-click cleanup assistant for old downloads, unused images and orphaned overlays. *(Shipped v0.5.1)*
- [x] **89.** Snapshot thinning/retention policy. *(Shipped v0.7.0)*
- [x] **90.** Virtual disk health check and repair wizard. *(Shipped v0.6.0)*
- [ ] **91.** Network speed tuning and proxy configuration for QEMU user networking. *(Planned)*
- [ ] **92.** Memory ballooning driver integration for better host memory sharing. *(Planned)*
- [x] **93.** Host CPU load awareness to avoid saturating Windows. *(Shipped v0.7.0)*
- [x] **94.** Benchmark button with score and tuning recommendations. *(Shipped v0.6.0)*
- [x] **95.** Battery/thermal-aware “quiet mode” for VM workloads. *(Shipped v0.7.0)*

### Reliability, updates & self-care (96–110) -- 15/15 done

- [x] **96.** ⭐ Update channel selector (Stable/Beta) plus notify/download/install preferences. *(Shipped v0.5.0)*
- [x] **97.** Content-update progress dialog and an explicit “roll back this content update” button. *(Shipped v0.14.0)*
- [x] **98.** Doctor detail view with per-check “Fix” and “Re-run this check” buttons. *(Shipped v0.6.0)*
- [x] **99.** Diagnostics bundle export (logs, versions, disk checks) with a privacy preview. *(Shipped v0.5.1)*
- [x] **100.** Crash recovery that keeps the VM alive, reopens the display and offers logs. *(Shipped v0.14.0)*
- [x] **101.** Update history: installed versions, dates, signatures and changelog. *(Shipped v0.12.0)*
- [x] **102.** Settings and machine-config backup/restore across PCs. *(Shipped v0.5.1)*
- [x] **103.** “Run self-test” button covering engine, Workbench, shares, network and agent end to end. *(Shipped v0.6.0)*
- [x] **104.** Safe-mode launch without packs/shares to isolate problems. *(Shipped v0.6.0)*
- [x] **105.** Per-component repair actions for engine, Workbench, agent and shared folders. *(Shipped v0.6.0)*
- [x] **106.** Full offline Help Center installed with the app. *(Shipped v0.11.0)*
- [x] **107.** Storage alerts before downloads with one-click cleanup. *(Shipped v0.14.0)*
- [x] **108.** Health badges and “why is this machine slow?” diagnostics for every VM. *(Shipped v0.6.0)*
- [x] **109.** In-app release-notes viewer for app and content updates. *(Shipped v0.10.0)*
- [x] **110.** “Report a problem” that prepares a local report the user can review before sending. *(Shipped v0.5.1)*

### Security & privacy (111–125) -- 10/15 done

- [x] **111.** Per-VM internet kill switch for safe offline practice. *(Shipped v0.8.0)*
- [x] **112.** Ephemeral VM preset that resets cleanly on every shutdown. *(Shipped v0.8.0)*
- [ ] **113.** Encrypted VM disks with Windows Hello/password unlock. *(Planned)*
- [ ] **114.** Password-manager integration with one-click KeePassXC setup. *(Planned)*
- [ ] **115.** Auto-lock AnyOS on idle and require Windows Hello to resume. *(Planned)*
- [ ] **116.** Optional shared-folder malware scan (ClamAV) before opening files. *(Planned)*
- [x] **117.** Audit log of installs, downloads, updates, shared-file changes and power actions. *(Shipped v0.5.1)*
- [x] **118.** Clipboard auto-clear timer and a “never sync passwords” rule. *(Shipped v0.8.0)*
- [x] **119.** Update-signing details panel showing the verified key fingerprint. *(Shipped v0.10.0)*
- [x] **120.** Secure wipe/delete VM with irreversible shred option. *(Shipped v0.8.0)*
- [x] **121.** Read-only vs read-write permission review for each shared folder. *(Shipped v0.16.0)*
- [ ] **122.** Allowlisted-destination network mode for beginners. *(Planned)*
- [x] **123.** Local privacy report proving no telemetry and showing what logs exist. *(Shipped v0.5.1)*
- [x] **124.** One-click guest-agent token rotation. *(Shipped v0.5.1)*
- [x] **125.** Clear warning when exporting snapshots/configs that may contain secrets. *(Shipped v0.8.0)*

### Developer & power tools (126–140) -- 7/15 done

- [x] **126.** ⭐ Global command palette (`Ctrl+K`) for every action and screen. *(Shipped v0.5.0)*
- [ ] **127.** CLI companion: `anyos vm start`, `anyos pack install`, `anyos doctor`. *(Planned)*
- [ ] **128.** Windows Explorer right-click: “Open this folder in Linux terminal”. *(Planned)*
- [x] **129.** VS Code / Cursor / Zed install shortcut with Remote-SSH config generator. *(Shipped v0.16.0)*
- [ ] **130.** Dev-container stack pack (Podman/Docker, Compose, common runtimes). *(Planned)*
- [x] **131.** Project templates: React/Vite, Python/FastAPI, Rust, Go, Embedded, Data notebook. *(Shipped v0.15.0)*
- [x] **132.** Guest port auto-preview: detect a dev server and offer to open it in the Windows browser. *(Shipped v0.10.0)*
- [ ] **133.** Optional Windows Terminal profile and shell completion install. *(Planned)*
- [x] **134.** Export/import VM configuration as JSON and shareable presets. *(Shipped v0.15.0)*
- [ ] **135.** Scoped Git credential sharing and SSH agent forwarding with explicit permission prompts. *(Planned)*
- [ ] **136.** “Open in AnyOS” context-menu action for files/folders on Windows. *(Planned)*
- [ ] **137.** Workspace folders that map a Windows project directory into a chosen VM path. *(Planned)*
- [x] **138.** Scheduled backups of projects and VM configs. *(Shipped v0.16.0)*
- [x] **139.** Localhost-only, token-protected automation API for scripts. *(Shipped v0.15.0)*
- [ ] **140.** Plugin SDK / extension API for custom screens, actions and integrations. *(Planned)*

### Learning, AI & community (141–150) -- 7/10 done

- [x] **141.** ⭐ Offline “Linux coach” assistant that explains errors using local docs and suggests next steps. *(Shipped v0.5.0)*
- [ ] **142.** Optional user-consented AI helper (bring-your-own key or local model) with a clear privacy badge. *(Planned)*
- [x] **143.** Natural-language action planner: “Set up a Python web-server machine” → proposed steps, user confirms. *(Shipped v0.16.0)*
- [x] **144.** Interactive lessons with checkable tasks and progress badges. *(Shipped v0.10.0)*
- [x] **145.** “Explain this command/error” button on selected terminal text and toast errors. *(Shipped v0.10.0)*
- [ ] **146.** Curated project gallery with one-click template VMs and screenshots. *(Planned)*
- [ ] **147.** Community pack and distro recommendations with verified-contributor badges. *(Planned)*
- [x] **148.** Shareable setup recipes (safe JSON, no credentials) imported from a URL with preview. *(Shipped v0.15.0)*
- [x] **149.** Learning milestones: first VM, first terminal command, first shared file, first Pack installed. *(Shipped v0.11.0)*
- [x] **150.** “What’s new” tour after each update highlighting only features relevant to that user. *(Shipped v0.11.0)*

### Extension: Windows integration & daily safety (151-168) -- 0/18 done

Added on 2027-01-02 after checking that none duplicates items 1-150. All 18 are **Planned** (not implemented yet). Effort tags: S = small, M = medium, L = large; dependencies and feasibility notes are in `docs/ROADMAP.md`.

- [ ] **151.** Seamless Linux app windows: Linux apps open as normal windows on the Windows desktop, in the taskbar and Alt-Tab (Parallels Coherence / VMware Unity parity). *(Planned, L)*
- [ ] **152.** Linux home as a Windows drive letter: browse and edit Linux files live in Explorer like a network drive, changing files in place rather than sync copies. *(Planned, M)*
- [ ] **153.** Open a Linux file with a Windows app: right-click a Linux file and open it in the Windows app for that type (reverse of Send to PC). *(Planned, S)*
- [ ] **154.** Print from Linux to the Windows printer or to a PDF in Windows Documents. *(Planned, M)*
- [ ] **155.** Open Linux from a phone or tablet: scan a one-time code on the same network and use the Linux desktop in a browser tab; off by default and each session needs approval. *(Planned, M)*
- [ ] **156.** Hibernate a machine to disk: free RAM when idle and resume the exact session in seconds, showing a clear "RAM freed" number. *(Planned, M)*
- [ ] **157.** "Fix my Linux" first aid: one click checks for a full disk, broken apt, wrong time, bad fstab and similar guest problems; takes a restore point first, then repairs through the guest agent. *(Planned, M)*
- [ ] **158.** Rescue boot for a machine that will not start: boot an embedded rescue image with the machine disk attached and run a guided repair (fsck, bootloader, chroot). *(Planned, M)*
- [ ] **159.** Restore one file from a snapshot: browse files inside a restore point and bring back selected files. *(Planned, M)*
- [ ] **160.** Visual labs with several machines: build linked machines on a private network, start/stop/snapshot the lab as one unit, and export the lab. *(Planned, L)*
- [ ] **161.** Windows-to-Linux migration wizard: copy documents, pictures, bookmarks, fonts, SSH keys and dotfiles, then show which Windows apps have a Linux option. *(Planned, M)*
- [ ] **162.** Recipe drift check: tell the user "this machine no longer matches its recipe", list the differences, and repair in one click. *(Planned, S)*
- [ ] **163.** Accessibility pack: keyboard-only navigation, screen-reader labels, high-contrast and color-blind themes, larger text and a dyslexia-friendly font. *(Planned, S/M)*
- [ ] **164.** More UI languages: translate the app UI and set guest keyboard and locale. *(Planned, M)*
- [ ] **165.** Agent sandbox with a review gate: give an AI agent a throwaway machine, return changes as a reviewable diff, approve merge into the Windows folder with scoped access, action timeline, kill switch and one-click reset. *(Planned, M/L)*
- [ ] **166.** Project environment profile: a `.anyos.toml` file in a project declares template, packs, ports and folder mapping; "Open project" sets it up in one click. *(Planned, M)*
- [ ] **167.** Clean `.test` sites for guest servers: each guest dev server gets a local hostname like `app.test` with a trusted certificate. *(Planned, S)*
- [ ] **168.** Local CI on every commit: run project tests in a clean VM on each commit with pass/fail and logs, and a one-click git hook install. *(Planned, M)*

## Definition of done

- The feature works in the real app (and guest, where applicable), not only in a mock or unit test.
- The behavior is covered by an end-to-end check or a clear verification note recorded in `docs/PLAN.md`.
- Failure paths are safe: optional downloads stay confirm-first, no telemetry, no silent background installs, and destructive actions ask first.
- The roadmap status in `docs/ROADMAP.md` and the checkbox here are updated in the same commit.
