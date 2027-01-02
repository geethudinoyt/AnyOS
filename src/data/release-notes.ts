export interface ReleaseNote {
  version: string;
  date: string;
  title: string;
  highlights: string[];
}

export const APP_RELEASE_NOTES: ReleaseNote[] = [
  {
    version: "0.16.0",
    date: "2027-01-02",
    title: "Scheduled care, screenshots, share permissions, tutorial VM, Remote-SSH and an offline action planner",
    highlights: [
      "Scheduled restore points and pre-action prompts (item #54): Settings -> Care & schedules can save a restore point labelled scheduled on stopped machines every N minutes, run a pass now, and show the scheduler status. Tune asks Save a restore point first? before applying changes to a stopped machine; Yes saves a restore point then applies, No applies without one. Verified live: 1-minute schedule created a scheduled restore point automatically; Tune prompt created before changes on Yes and skipped it on No while restoring USB.",
      "Scheduled project and config backups (item #138): every N minutes (or Back up now) AnyOS writes a zip into AnyOS\\Backups\\scheduled with sanitized machine config plus shared-folder project files (heavy churn folders skipped, retention configurable). Verified live: 1-minute schedule produced a 4.4 KB zip with manifest, sanitized config (blank guest_password, no tokens or keys) and 8 project files.",
      "Auto-export guest screenshots (item #68): a small guest watcher copies new images from ~/Pictures into ~/AnyOS/Screenshots; sync brings them to Windows and AnyOS copies them into Pictures\\AnyOS. Verified live end to end, including a Windows Controlled Folder Access fallback (the OS shell copied the image when direct writes were blocked).",
      "Shared-folder permission review (item #121): Sharing -> Permissions review switches between two-way sync, Windows read-only (Linux writer) and Linux read-only (Windows writer), with live enforcement. Verified live: edits/deletes on the read-only side were reverted from the writer while writer changes and deletes synced normally.",
      "Built-in resettable tutorial VM (item #7): Library -> Tutorial creates or opens a 4 GB Workbench machine with Student starter files that resets on every shutdown and from the card's Reset button. Verified live: created, booted with the guest agent healthy, stopped, reset to a clean disk and deleted.",
      "VS Code / Cursor / Zed Remote-SSH (item #129): Machine tools -> Editors detects installed editors, writes a managed idempotent block in ~/.ssh/config, installs the Remote-SSH extension using the editor CLI, and opens the machine's home, AnyOS or Projects folder remotely. Verified live with VS Code: extension installed and an AnyOS Remote-SSH window opened.",
      "Offline natural-language action planner (item #143): Library -> Plan turns plain-English requests into visible steps with warnings and runs only after confirmation, with no AI service or network. Verified live: Set up a Python web-server machine created the machine, Developer role and FastAPI project; Install Git and Meld on My Linux PC installed both; a missing Ubuntu image produced a clear download warning.",
      "All v0.15.0 features remain: role presets, machine tools, setup recipes, conflict resolver, trash/version history, project templates and the local automation API.",
    ],
  },
  {
    version: "0.15.0",
    date: "2027-01-02",
    title: "Machine tools, role presets, setup recipes, sharing safety and local automation",
    highlights: [
      "Role presets (item #3): Student, Developer, Creator, Tinkerer and Office create matching starter files and an SVG wallpaper in ~/AnyOS/Starter, apply the wallpaper on a running Xfce desktop, and highlight recommended Workbench packs. Verified live with Student and Developer presets, including a fresh desktop with no existing wallpaper properties.",
      "Machine tools (items #43, #134): Library cards gain a Machine tools dialog to rename a machine, clone a stopped machine with its disk, seed and shared files, export a portable .anyosvm archive, export an OVA package (OVF + VMDK), and export a shareable preset JSON with no disk, passwords or tokens. Library -> Import brings back archives, AnyOS OVAs or presets as new machines. Verified live: rename, clone, archive export/import (11.8 s), OVA export/import (64 s import, booted to LightDM/SSH), and preset create.",
      "Setup recipes (items #33, #148): Save the installed packs, apps and role preset from a running machine as safe JSON; preview a recipe from a local file or an HTTP(S) URL (256 KB cap, HTTPS only except localhost); then apply selected items to another running machine with a live progress log. Verified live from a local HTTP URL: containers pack + git app + Developer role applied, then export included them with no credentials.",
      "Shared-folder conflict resolver (item #65): when both Windows and Linux edit the same file, the Sharing panel lists the conflict, shows both copies side by side, and offers Keep both, Keep Windows or Keep Linux. Verified live with a side-by-side compare and all three actions, including Linux replacing Windows with the old copy saved to history.",
      "Shared-folder trash and versions (item #66): deleted files and replaced versions from both sides are saved per machine with size, origin and time, and can be restored (or permanently removed) from Sharing -> Trash & versions. Verified live: edited version saved, Windows delete snapshotted the Linux copy, Restore brought it back and synced it into Linux; history capped at 200 entries / 2 GB.",
      "Project templates (item #131): Machine tools -> Starter project writes React + Vite, Python + FastAPI, Rust, Go, Embedded (PlatformIO) or Data notebook starter folders into Projects/ in the shared folder, so they appear at ~/AnyOS/Projects inside Linux. Verified live with the FastAPI template synced and py_compile checked in Workbench.",
      "Local automation API (item #139): Settings -> Automation can enable a localhost-only (127.0.0.1) token-protected HTTP API for scripts: GET /v1/health, /v1/status, /v1/vms, /v1/vms/{id}, POST /v1/vms/{id}/start and /stop. It rejects missing/wrong tokens (401), non-localhost Host headers and browser origins (403), logs recent calls, and keeps its token out of settings exports and diagnostics. Verified live with curl-style requests, stop (1.9 s) and start.",
      "All v0.14.0 features remain: desktop tour, hardware editor, content rollback, crash recovery, 16-distro catalog with 8 verified desktops, image library and pre-download storage alerts.",
    ],
  },
  {
    version: "0.14.0",
    date: "2027-01-01",
    title: "All partial features finished, desktop tour, crash recovery, image library and download storage checks",
    highlights: [
      "Desktop tour (item #12): the first Xfce login now follows the checklist with a dismissible four-step tour that outlines the Applications menu, Terminal, Files and Start Here - and never repeats after Finish or Skip. The checklist also has a Take the desktop tour button.",
      "Hardware editor completed (item #44): Tune now edits RAM, vCPU and disk plus the network adapter model (Virtio or Intel e1000e) and the USB 3 controller/tablet for stopped machines. Verified live: e1000e appears as an Intel 82574L with networking intact, and turning USB off removes the xHCI controller.",
      "Content update progress dialog and rollback (item #97): installing Engine/Workbench content shows a modal progress dialog, remembers the previous content, and adds Roll back last content update with a confirmation dialog. Verified with a real Workbench content update and rollback.",
      "Crash recovery (item #100): if an emulator exits unexpectedly, AnyOS keeps the disk, shows a crash report with Emulator and Console logs, and offers Restart & reopen display or Dismiss. Verified by terminating QEMU and restarting the same machine.",
      "Zorin OS 18.2 Core added and boot-tested (item #36): with Linux Mint 22, openSUSE Tumbleweed, Fedora Workstation 45, Pop!_OS 24.04, CachyOS, Bazzite and Kali, all 8 desktop distros are now verified (elementary OS was replaced by Zorin OS with owner approval after its site switched to expiring token links).",
      "Image library manager (item #41): Settings -> Storage -> Manage images and Distros -> Image library list cached images with total/free space and which machines use each file, verify checksums, rename or delete unused files, lock in-use images, and re-download catalog images.",
      "Storage alerts before downloads (item #107): Get checks for the image plus 1 GB of headroom before downloading, explains the shortfall, lists safe cleanup candidates, and frees the selected items and continues in one click.",
      "All v0.13.0 features remain: six verified distros, UEFI boot for Bazzite, Gaming/Security filters, clear boot hints and exact install previews.",
    ],
  },
  {
    version: "0.13.0",
    date: "2027-01-01",
    title: "Six more verified desktops, UEFI boot and Gaming/Security distro filters",
    highlights: [
      "Six more distros are in the catalog and boot-tested in AnyOS: openSUSE Tumbleweed GNOME Live, Fedora Workstation 45, Pop!_OS 24.04, CachyOS, Bazzite Stable and Kali Linux 2026.4. Every download URL and SHA-256 was checked against the vendor's official checksum.",
      "UEFI boot for modern installer media: UEFI-only images such as Bazzite now start with the engine's OVMF firmware (edk2-x86_64-code.fd) instead of SeaBIOS. Catalog cards and detail pages mark these entries with a UEFI badge.",
      "Distros filters add Gaming and Security purposes plus Performance, Gaming and Security categories: find Pop!_OS, CachyOS and Bazzite for gaming or Kali Linux for security work.",
      "Clearer boot hints: setup says when an image is a live desktop, an installer ISO or a UEFI live image, so you know what to expect inside the window.",
      "Verified live: Pop!_OS 24.04 COSMIC live desktop and installer, openSUSE Tumbleweed GNOME desktop, CachyOS KDE Plasma desktop, Bazzite KDE Plasma desktop (UEFI: YES), Fedora Workstation 45 installer and Kali Linux 2026.4 installer language screen. elementary OS remains pending a stable direct download URL.",
      "All v0.12.0 features remain: exact app install sizes, catalog package check, plain-language glossary, update history, cached-image reuse and distro verification.",
    ],
  },
  {
    version: "0.12.0",
    date: "2027-01-01",
    title: "Install previews, catalog check, plain-language glossary and update history",
    highlights: [
      "Apps now preview exact apt download and disk sizes before installing and warn with 'This needs about X inside Linux; Y free.' when space is tight (Packs confirmations use the same wording and inline warnings).",
      "Apps → Check catalog refreshes the machine's package lists and checks every catalog package name, reporting anything missing from the distro repositories.",
      "New plain-language glossary 'What does this mean?' with a Why this matters sentence for 17 technical terms; ? buttons beside key labels in Tune and Settings and an entry in the command palette.",
      "Release notes & update history now has a This PC tab recording installed app and Engine/Workbench updates with version, date, channel, verified signature and changelog (stored locally in update-history.json, newest 50).",
      "Explicit cached-image reuse: Distros, distro details and the Library picker show when an image is already on this PC and let you create another machine from it ('Reuse cached') without downloading again.",
      "Fixed a Packs space-warning unit bug that could flag a Pack as too big when plenty of room was free; Packs cards and confirmation dialogs now compare megabytes to megabytes accurately.",
      "Apps checks exact apt sizes with a real resolve that aborts safely (--assume-no) because newer apt hides the size summary in --simulate mode; packages missing from the machine's repositories stop before install with a clear message.",
      "All v0.11.0 features remain: Help Center, share demo, Pack Update and Keep/Deep-clean removal, Library app shortcuts, hardware-aware Pack suggestions, first-command milestone and tailored What's New.",
    ],
  },
  {
    version: "0.11.0",
    date: "2027-01-01",
    title: "Sharing demo, pack updates, Library shortcuts and Help Center",
    highlights: [
      "Learn → Try the shared folder: guided two-way demo sends a test file from Windows into ~/AnyOS and creates one inside Linux to collect back.",
      "Library cards of running machines show shortcuts for installed GUI apps (launch_app); clicking opens the app and the desktop.",
      "Packs: Update upgrades only the pack's installed packages; Remove lets you choose Keep shared dependencies (safe default) or Deep clean (also runs apt autoremove).",
      "Pack suggestions now use this PC's RAM, CPU threads and host disk alongside free space inside Linux; an inline warning appears when a variant will not fit.",
      "Library shortcuts and first-command milestone: Shell starter now unlocks when you type your first command in a terminal.",
      "What's New is tailored to this PC's machines and running state; Did-you-know tips appear in loading and empty states and Learn.",
      "New offline Help Center in the sidebar and command palette: 12 searchable local guides covering setup, machines, shared folders, apps, packs, ports, backups, GPU, AnyOS Build, troubleshooting and privacy.",
      "Updated v0.10 features remain: contextual Help buttons, first-run PC check wizard, Linux alternatives search, Flatpak + Flathub, Starter essentials, Distro filters and badges, ISO auto-detection, release notes & signing panel, guest port auto-preview, interactive Learn lessons and Terminal/toast Explain.",
    ],
  },
  {
    version: "0.10.0",
    date: "2027-01-01",
    title: "Next feature batch: help, discovery and developer flow",
    highlights: [
      "Contextual Help buttons on every main screen open and highlight the matching Learn section.",
      "First-run PC check wizard explains RAM, CPU and free disk and recommends a safe machine size.",
      "Find a Linux alternative: search Windows app names for native, Flatpak, Pack or web options.",
      "Apps page can set up Flatpak + Flathub in one click on apt-based machines.",
      "Starter essentials Pack: a curated first toolbox for new machines.",
      "After installing a GUI app, the success toast has an Open button that launches it on the desktop.",
      "Distros page adds Family, Desktop, Difficulty, Purpose and Sort filters plus result counts.",
      "Best for beginners badges, difficulty labels and per-distro compatibility badges for agent, shared folders, clipboard, auto-resize and snapshots.",
      "Add a custom ISO: URL detection suggests the distro name, version, family and desktop.",
      "Release notes viewer for app and content updates, and an update-signing details panel showing the verified Minisign key ID.",
      "Guest port auto-preview: common dev servers opened inside Linux are offered in a toast with one-click forwarding and browser opening.",
      "Learn's first-hour lessons are now interactive with checkable steps, a progress bar and a completion badge.",
      "Explain selected terminal text or any error toast with the offline Linux Coach.",
    ],
  },
  {
    version: "0.9.0",
    date: "2027-01-01",
    title: "Frontend stack, zero audit warnings and UI polish",
    highlights: [
      "React 19.3, Vite 8.4 (Rolldown/Oxc), TypeScript 7.1, framer-motion 15.1, lucide-react 1.98 and Tauri CLI 2.13.1.",
      "Screens, dialogs, Terminal and Display load on demand: initial JS 1,164.89 kB -> 278.86 kB.",
      "Escape closes every dialog; command palette has full combobox ARIA and returns focus on close.",
      "New renderer ErrorBoundary shows error details, Copy and Reload instead of a blank window.",
      "Internal single-instance guard replaces tauri-plugin-single-instance (no zbus chain); time replaces chrono; cargo audit reports 0 vulnerabilities and 0 unignored warnings.",
    ],
  },
  {
    version: "0.8.0",
    date: "2026-12-29",
    title: "Files, sharing and privacy",
    highlights: [
      "Offline practice network kill switch per machine (internet and LAN blocked while SSH, terminal and sync keep working).",
      "Built-in Files browser over SSH in Machine insights: preview, upload, download, new folder, rename and delete.",
      "Sharing tab: pause/resume, Sync now, interval, skip list, activity log, shared-folder health check with Repair and file transfer to another machine.",
      "Send to PC Thunar action, clipboard history with auto-clear and never-remember-secrets rule, ephemeral machines, secure wipe delete and secret warnings.",
    ],
  },
  {
    version: "0.7.0",
    date: "2026-12-28",
    title: "Graphics, power and responsiveness",
    highlights: [
      "Reliable opt-in Hardware 3D with automatic VNC fallback; Low/Balanced/High performance modes; GPU per-app guidance.",
      "Idle pause/resume, pause on battery, quiet mode, host-load guard, preload Workbench, machine volume/mute popover.",
      "Remembered window size and position, restore-point retention policy.",
    ],
  },
  {
    version: "0.6.0",
    date: "2026-12-27",
    title: "Machine insights, self-test and repair",
    highlights: [
      "Live CPU/RAM/disk/network graphs, guest process monitor, storage dashboard, disk check/repair and benchmark.",
      "Doctor detail with per-check Re-run and Fix, end-to-end self-test, per-component repairs, Safe mode and health badges.",
    ],
  },
  {
    version: "0.5.1",
    date: "2026-12-26",
    title: "Care, privacy and daily-use polish",
    highlights: [
      "Terminal search, copy-all, zoom, themes and safe snippets; port list and common port presets.",
      "Home backup, disk compact, cleanup assistant, diagnostics bundle, config backup/restore, problem report, audit log, privacy report and token rotation.",
    ],
  },
  {
    version: "0.5.0",
    date: "2026-12-25",
    title: "Onboarding, apps lifecycle and command palette",
    highlights: [
      "Guided Workbench checklist, first-open role launcher and starter files.",
      "Apps install/update/uninstall, Pack Lite/Full variants, auto-fit guest resolution, terminal tabs/splits, Ctrl+K palette, offline Linux Coach and Stable/Beta update channels.",
    ],
  },
];

export interface ContentReleaseNote {
  id: string;
  name: string;
  version: string;
  date: string;
  notes: string[];
}

export const CONTENT_RELEASE_NOTES: ContentReleaseNote[] = [
  {
    id: "engine",
    name: "AnyOS Engine (portable QEMU runtime)",
    version: "0.10.0",
    date: "2027-01-01",
    notes: [
      "Same portable QEMU 11.2 runtime as 0.8.0/0.9.0; content updates replace the runtime only after SHA-256 verification.",
      "If a new engine cannot start, AnyOS keeps the previous runtime as qemu.previous and falls back to it at start.",
      "Engine size: about 84 MB compressed; installed under the AnyOS data folder with no admin prompt.",
    ],
  },
  {
    id: "workbench",
    name: "AnyOS Workbench image",
    version: "0.8.0",
    date: "2026-12-29",
    notes: [
      "Debian 13 + Xfce desktop with developer tools, office suite, shared folders, guest agent v3 and starter checklist.",
      "Includes Podman + podman-compose, Send to PC Thunar action, nftables offline-practice support and the First Steps checklist.",
      "Downloaded once (about 1.84 GiB), SHA-256 verified, and reused by every Workbench machine and by AnyOS Build.",
    ],
  },
];
