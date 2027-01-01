# AnyOS roadmap: the 150 upgrades

Status as of AnyOS **v0.13.0** (94 done, 5 partial, 51 planned of 150; item #36 advanced to Partial with 7 of 8 distros verified). Every item from the 150-upgrade list is tracked here; items without a status in the table below are **Planned** (not implemented yet). A tickable working copy of all 150 items is in [BUILD_LIST.md](../BUILD_LIST.md).

## Legend

- **v0.13.0 progress (no new item ticked yet)** - item #36 moved from Planned to **Partial**: six more distros added to the catalog and live boot-tested (openSUSE Tumbleweed GNOME, Fedora Workstation 45, Pop!_OS 24.04, CachyOS, Bazzite, Kali 2026.4), joining Linux Mint 22 verified earlier; automatic UEFI (OVMF) boot added for UEFI-only installer media such as Bazzite; Gaming and Security distro filters plus clearer live/installer/UEFI boot hints. elementary OS remains open pending a stable direct download URL.
- **Shipped v0.12.0** - install previews, catalog check, glossary, update history and cached image reuse: exact app download/disk sizes and free-space warnings before installs, App catalog package check against current repositories, plain-language "What does this mean?" glossary with "Why this matters", per-PC update history in Release notes, and an explicit cached-image reuse flow. Also fixed a Packs space-warning unit bug.
- **Shipped v0.11.0** - sharing and pack polish: guided shared-folder demo, Library app shortcuts, Pack Update and Keep/Deep-clean removal, hardware-aware Pack recommendations, Did-you-know loading/empty tips, first-command milestone, personalised What's New and the offline Help Center.
- **Shipped v0.10.0** - next feature batch: contextual Help, first-run PC check, Linux alternative search, Flatpak + Flathub setup, Starter essentials pack, post-install Open app, distro filters and compatibility badges, custom ISO auto-detection, release notes viewer, update signing details, guest port auto-preview, interactive lessons and terminal/toast Explain.
- **Shipped v0.8.0** - implemented and verified in this release (files, sharing & privacy: offline practice kill switch, VM file browser, shared-folder sync controls, activity log and health check, Send to PC right-click action, clipboard history with auto-clear and never-remember-secrets rule, move files between machines, ephemeral reset, secure wipe delete, secret warnings on backups and config export).
- **Shipped v0.7.0** - graphics, power & responsiveness: Performance modes, Hardware 3D fixes, GPU guidance, idle/battery pausing, quiet mode, load guard, preload, audio, window memory, retention.
- **Shipped v0.6.0** - machine insights, self-test & repair, health badges and Safe mode.
- **Shipped v0.5.1** - care, privacy and daily-use polish.
- **Shipped v0.5.0** - onboarding, apps lifecycle, Pack variants, auto-fit, terminal tabs/splits, palette, Coach and updates.
- **Shipped earlier** - already delivered in v0.3.x or v0.4.x.
- **Partial** - a useful part is shipped; the remaining part is still planned.
- **Planned** - not implemented yet; kept on the backlog.

## v0.12.0 batch (5 shipped)

| # | Upgrade | Status | What shipped |
| --- | --- | --- | --- |
| 5 | Plain-language "What does this mean?" panel for technical terms and errors, with a "Why this matters" sentence. | **Shipped v0.12.0** | Offline glossary modal "What does this mean?" (17 terms: memory, vCPU, qcow2 disk, performance mode, Hardware 3D, VNC, offline practice, ephemeral, restore point, quiet mode, host-load guard, auto-extend, WHPX, Flatpak, port forwarding, containers, cloud image) with an "In plain words" definition and a highlighted "Why this matters" callout. `TermHelp` ? buttons sit beside key labels in Tune (7) and Settings (4); also opened from the command palette or `anyos:what-does-this-mean`. Verified live: Memory ? opened the glossary over Tune, palette search listed 17 terms and showed Flatpak, and nested-dialog Escape now closes only the top dialog (Escape stack in `useEscape.ts`). |
| 29 | Disk-space warning before installs: "This needs X GB inside Linux; Y GB free." | **Shipped v0.12.0** | `preview_app_install` resolves exact apt sizes before the install confirmation using `sudo apt-get install --assume-no` (newer apt 3.x hides the size summary in `--simulate`), reporting download MB, disk MB and already-installed packages. Apps confirmations show "This needs about X to download. This needs about Y inside Linux; Z free." and warn only when the install truly exceeds free space; Packs use the same wording and inline card warning. Packages missing from the machine's repositories stop before install with a clear error toast. Also fixed a Packs space-warning unit bug (MB compared to MB correctly) and free-space units in Apps. Verified live on Workbench: Blender showed "This needs about 89 MB to download. This needs about 390 MB inside Linux; 51.9 GB free."; VLC/GIMP (already installed) said no download is needed; Anki stopped with "anki was not found in this machine's repositories"; Packs Containers dialog showed "Download: about 38 MB. This needs about 164 MB inside Linux; 51.9 GB free." with no false warning. |
| 34 | App catalog refresh check so package names stay current with distro repos. | **Shipped v0.12.0** | Apps → Check catalog (`check_app_catalog`) refreshes the machine's package lists with `sudo apt-get update -qq` and checks every catalog package name with `apt-cache show`, showing a dismissible result banner and toast; non-apt machines get an honest unsupported note. Verified live on Workbench (Debian 13): completed and reported "1 package name was not found in this machine's repositories: anki... everything else is available." |
| 42 | Explicit "reuse this image" flow for creating a second VM from cached images. | **Shipped v0.12.0** | `cached_images` lists verified image filenames and sizes already in the shared image cache. Distros cards show an "On this PC" badge and "Reuse cached" button; the distro detail page shows the badge and "Reuse cached <name>" with a native confirmation titled "Reuse cached Linux image" (no download needed); the Library picker (zero machines) shows "On this PC - reuse without downloading", drops the download from its estimate and explains that the cached image is verified and reused. Verified live with a cached image present: Distros card badge and button, detail badge and confirmation dialog title. The Library picker uses the same `cached_images` data and badge logic but was not exercised live with zero personal machines. |
| 101 | Update history: installed versions, dates, signatures and changelog. | **Shipped v0.12.0** | Local `update-history.json` (newest first, max 50) appends installed app updates (`install_app_update`: version, UTC date, channel, signature verified, release notes) and Engine/Workbench content updates (`bootstrap_install_update`: version, date, updated components). Settings → Release notes has a "This PC's update history" tab listing entries with version, date, "Signature verified" badge, kind, channel and notes, plus a clear empty state. Verified live: empty state showed "No updates installed on this PC yet", then two seeded entries rendered with versions, dates, badges and notes; append/dedupe is unit tested. |

## v0.11.0 batch (9 shipped)

| # | Upgrade | Status | What shipped |
| --- | --- | --- | --- |
| 11 | Guided shared-folder demo: drop a file on Windows, see it in Linux, send one back. | **Shipped v0.11.0** | Learn → Try the shared folder: guided two-way demo (share_demo_push / share_demo_pull) writes hello-from-windows.txt into ~/AnyOS and collects hello-from-linux.txt into the Windows AnyOS folder. Verified live on Workbench: guest saw the Windows file, host share folder received the Linux file. |
| 14 | Did you know? tips in loading, empty and success states. | **Shipped v0.11.0** | Did you know? tips now appear in loading states (Splash, PageLoading, SetupScreen progress), empty search/filter states (Apps, Packs, Catalog, Learn) and the Learn footer alongside existing tips. |
| 18 | Update pack button with the changed download/disk size. | **Shipped v0.11.0** | Packs have an Update button (update_pack) that runs apt-get update and installs --only-upgrade for the pack's already-installed packages, streaming output; confirmation notes changed packages only and pack download/disk size. Verified live: Starter essentials pack update completed with 'pack is up to date'. |
| 20 | Per-pack uninstall options: keep shared dependencies, or deep clean. | **Shipped v0.11.0** | Pack removal opens a modal with Keep shared dependencies (default, no autoremove) or Deep clean (also runs apt-get autoremove); uninstall_script takes deep_clean and audit records the mode. Verified live: Starter essentials removed with shared dependencies kept (marker gone, packages kept) and reinstalled; both script modes unit tested. |
| 26 | Pack recommendations based on hardware, free disk and already-installed packs. | **Shipped v0.11.0** | Pack recommendations now use hostCapacity (RAM, CPU threads, host free disk), the target machine's memory and free space inside Linux plus already-installed packs, with hardware-specific reasons and Lite suggestions. Verified live: recommendation showed 'Good fit for this 32-thread / 32 GB PC'; inline warning also added when a variant needs more space than free. |
| 27 | App shortcuts in the Library that launch a guest application directly. | **Shipped v0.11.0** | Running machine cards in the Library show shortcuts for GUI apps installed through AnyOS (launch_app). Verified live with Meld installed: Meld shortcut launched /usr/bin/meld and opened the desktop; only GUI apps with exec metadata are shown. |
| 106 | Full offline Help Center installed with the app. | **Shipped v0.11.0** | Offline Help Center in the sidebar and command palette: 12 bundled searchable guides (getting started, machines, shared folders, apps, packs, ports, terminal, backups, GPU, AnyOS Build, troubleshooting, privacy) with grouped results and article reader. Verified live: opened from sidebar, searched 'port', read Ports guide, closed with Escape. |
| 149 | Learning milestones: first VM, first terminal command, first shared file, first Pack installed. | **Shipped v0.11.0** | Shell starter milestone now requires typing a first command in the terminal: write_terminal records terminal.command on the first newline per session and learning_milestones uses it. Verified live: typing echo in the terminal logged terminal.command and marked Shell starter done in Learn. |
| 150 | What's new tour after each update highlighting only features relevant to that user. | **Shipped v0.11.0** | What's New tour is tailored to this PC: highlights are filtered by whether machines exist / are running, with a 'Tailored to this PC' banner and pointer to full Release notes. Verified live on updated build: tailored banner + machine-relevant items shown; new-user item covers no machines. |

## v0.10.0 batch (15 shipped)

| # | Upgrade | Status | What shipped |
| --- | --- | --- | --- |
| 6 | Contextual `?` help buttons on every screen opening matching Learn section. | **Shipped v0.10.0** | Contextual Help buttons in the header of every main screen open `#/learn/<topic>` and highlight the matching Learn section. |
| 8 | First-run hardware check wizard explaining RAM, CPU and disk and recommending safe VM defaults. | **Shipped v0.10.0** | First-run PC check wizard (auto-opens once, reopen from Check this PC in the Library picker): four steps explain RAM, CPU and free disk with live host values and the recommended machine size; nothing is changed by the check. |
| 23 | Find a Linux alternative search for Windows app names. | **Shipped v0.10.0** | Find a Linux alternative search in Apps: offline guide of 22 Windows apps/aliases with native Apps catalog, Flatpak, Pack, Built-in and Web options, quick chips, Show in Apps filter action. Verified with Photoshop, Office, Chrome, Docker and more. |
| 30 | One-click Flatpak + Flathub setup for apt-based machines. | **Shipped v0.10.0** | One-click Set up Flatpak + Flathub on apt-based machines from the Apps page (flatpak_status / setup_flatpak); installs flatpak with apt and adds the public Flathub remote idempotently. Verified live on Workbench: Flatpak 1.16.6 and flathub remote present, UI showed Flatpak + Flathub ready. |
| 32 | Curated Starter essentials pack. | **Shipped v0.10.0** | Starter essentials pack (git, curl, wget, vim, nano, htop, tree, unzip, zip, jq, build-essential, python3-pip, python3-venv) recommended first in Packs; verified installed on Workbench with marker starter.list and Installed state in the UI. |
| 35 | Post-install Where is it? toast with a button to open the new app. | **Shipped v0.10.0** | After installing a GUI app, the success toast has an Open <app> action that calls launch_app and starts it on the Linux desktop (guest session env discovered from the running desktop process). Verified with Meld: toast Open Meld -> pgrep found /usr/bin/meld running. |
| 37 | Distro filters and sorting by family, desktop, difficulty, purpose and size. | **Shipped v0.10.0** | Distros page adds Family, Desktop, Difficulty, Purpose and Sort (featured, name, size asc/desc, difficulty) controls, result count and Clear filters; verified filtering, sorting and counts in the UI. |
| 38 | Best for beginners badges based on compatibility and beginner-friendly defaults. | **Shipped v0.10.0** | Best for beginners badge on beginner-friendly distros (Ubuntu 24.04/26.04, Debian 13, Ubuntu Desktop 24.04, Linux Mint 22) with difficulty labels on catalog cards and the distro detail page. |
| 39 | Compatibility badges per distro: agent, shared folders, clipboard, auto-resize, snapshots. | **Shipped v0.10.0** | Per-distro compatibility pills for guest agent, shared folders, clipboard bridge, auto-fit display and restore points on cards and the detail page, with honest notes (cloud images vs installer ISOs needing setup). |
| 40 | Custom ISO wizard with automatic distro detection and metadata suggestions. | **Shipped v0.10.0** | Add a distro detects common distributions from the ISO URL/file name (Ubuntu, Mint, Pop!_OS, Debian, Fedora, Nobara, Bazzite, Alpine, Rocky, AlmaLinux, CachyOS, Arch, Kali, openSUSE, Manjaro, MX) and suggests version, family and desktop with a Use suggestions button; verified Ubuntu 24.04.2 URL filled all four fields. |
| 109 | In-app release-notes viewer for app and content updates. | **Shipped v0.10.0** | In-app release notes & update history viewer (Settings -> Release notes, command palette, What's new entry): browsable v0.10.0..v0.5.0 app notes plus Engine and Workbench content notes, offline bundled data; verified tabs, version switching and Escape close. |
| 119 | Update-signing details panel showing the verified key fingerprint/key ID. | **Shipped v0.10.0** | Update signing key panel in Settings -> Updates: update_signing_info decodes the Tauri updater public key from tauri.conf.json and shows Minisign Ed25519, key ID AD8CB2CB55CC8F1D and Signature required for every update; unit tested. |
| 132 | Guest port auto-preview: detect a dev server and offer to open it in the Windows browser. | **Shipped v0.10.0** | Guest port auto-preview: App polls list_guest_ports for running machines, and when a common dev port (3000, 3001, 4173, 4321, 5000, 5173, 5500, 8000, 8080, 8888) starts listening, shows a toast with Open preview that adds a loopback port forward and opens the browser. Verified with python3 -m http.server 8000: toast appeared, action added tcp 8000->8000 and http://127.0.0.1:8000 returned 200. |
| 144 | Interactive lessons with checkable tasks and progress badges. | **Shipped v0.10.0** | Learn's Your first hour steps are checkable tasks persisted in localStorage with progress bar, count and First hour complete badge; verified toggling updates 1/5 and storage. |
| 145 | Explain this command/error button on selected terminal text and toast errors. | **Shipped v0.10.0** | Terminal toolbar Explain button sends the selected terminal text to the offline Linux Coach; every error toast automatically offers an Explain action that prefills and explains the message. Verified terminal selection -> Coach query and toast Explain -> Coach query. |

## v0.8.0 batch (13 shipped)

| # | Upgrade | Status | What shipped |
| --- | --- | --- | --- |
| 53 | Per-VM network kill switch for offline practice machines. | **Shipped v0.8.0** | Tune → Practice & privacy → **Offline practice machine** (per-VM `offline` flag, `set_vm_offline`) applies an in-guest nftables `inet anyos_offline` output-drop policy that allows loopback, established/related traffic, SSH replies (source port 22) and IPv6 neighbour discovery, so internet and LAN access from Linux are blocked while the Windows terminal, agent and shared-folder sync keep working. Applied live on a running machine and re-applied on every start. Verified live on Workbench: toggle on in 0.1 s, connections to 1.1.1.1:443 and 10.0.2.2 timed out while SSH and guest→host sync still worked, toggle off in 0.2 s restored the network, a restart with the flag on re-applied the table at boot, and the Tune checkbox + Library chip worked. |
| 62 | Built-in SFTP/file browser panel for VMs. | **Shipped v0.8.0** | Machine insights → **Files** tab browses the Linux filesystem over SSH (default home folder), previews text up to 64 KB with binary detection, creates folders, uploads a Windows file, downloads to a Windows path, renames and deletes (confirm-first); writes are confined to the Linux home folder. Verified live: mkdir, upload (30 B), list/preview, rename, byte-identical download, binary `/bin/ls` detected, 70 KB file truncated at 65,536 chars, folder delete, `/etc` and `/tmp` writes rejected, missing path error, and the UI browsed `~/AnyOS` and previewed `kept-file.txt`. |
| 63 | Shared-folder controls: pause, sync now, interval, per-folder excludes. | **Shipped v0.8.0** | Per-machine `sync_paused`, `sync_interval_secs` (clamped 2-60 s) and `sync_excludes` (up to 20 whole names, case-insensitive, any depth) stored in `vm.json`, plus `set_sync_controls` and `sync_now` (nudges the loop immediately). Machine insights → **Sharing** has Pause/Resume, interval picker, skip-list editor and Sync now. Verified live: excluding `skipme` kept `skipme/ignored.txt` out of Linux; pausing stopped sync and Sync now refused with a clear message; resuming at 2 s delivered the queued file; interval 999 clamped to 60; invalid excludes (`a/b`, `../x`, empty) dropped and duplicates removed; UI Resume and Sync now worked. |
| 64 | Sync activity log with file counts, sizes and retry. | **Shipped v0.8.0** | Every sync tick that sent, received, deleted, conflicted or errored is appended to `vms/<id>/sync-log.jsonl` (newest 200 kept; time, sent, received, deleted, conflicts, bytes, errors, duration) and exposed via `sync_activity`; the Sharing tab lists the last 20 newest first and Sync now is the retry action. Verified live: host→guest and guest→host transfers logged with counts, bytes and duration, the post-pause delivery appeared, and the UI listed the events. |
| 67 | “Send to PC” right-click action inside Xfce. | **Shipped v0.8.0** | At boot AnyOS installs `/usr/local/bin/anyos-send-to-pc` and adds a "Send to PC (AnyOS)" Thunar custom action to `~/.config/Thunar/uca.xml` idempotently: it copies the selected files into `~/AnyOS/From Linux` (timestamp on name clashes), shows a desktop notification and lets folder sync carry them to Windows. Verified live: helper and `uca.xml` installed on boot, running it on `/tmp/send-test.txt` reported `ok=1 fail=0`, the file appeared in `~/AnyOS/From Linux` and synced to `C:\Users\asus\AnyOS\My-Linux-PC\From Linux\send-test.txt`. Honest note: the helper and Thunar action XML were verified; the right-click menu itself was not clicked in Xfce. |
| 70 | Clipboard history with auto-clear for secrets. | **Shipped v0.8.0** | Text copied through AnyOS's clipboard bridge is remembered newest-first in `data_dir/clipboard-history.json` (max 30); Settings → Clipboard & privacy shows entries with age, Copy-back and confirm-first Clear history. Verified live: plain text and a URL stored, duplicate moved to top, copy-back via UI, Clear history emptied both UI and file. |
| 74 | Shared-folder health check and permission repair tool. | **Shipped v0.8.0** | `share_health(id)` checks the Windows folder exists and accepts a write, counts files, and while Linux runs tests SSH, the guest helper port and a real write probe in `~/AnyOS`, reporting last sync time and plain issues; `repair_share_folder(id)` recreates the folder and re-applies guest ownership via the self-test repair path. Sharing tab shows the result as pills with one Repair button. Verified live: healthy result with all five pills green (4 files, 70 B) and "Sync paused" noted in the UI; repair reuses the previously verified `repair_share` path. |
| 75 | “Move files to another VM” transfer flow. | **Shipped v0.8.0** | `list_share_files(id)` and `transfer_share_files(from, to, rels)` copy chosen files from one machine's shared folder into another's under `from-<source-slug>/` (paths validated, ≤50 files, ≤512 MB each), nudging a running target's sync loop. Sharing tab has a checkbox file list, target picker and Send files. Verified live: 4 files (70 B) sent from My Linux PC to stopped Test Box landed in `Test Box\from-my-linux-pc\`; after booting Test Box they synced into `~/AnyOS/from-my-linux-pc` with identical contents; `../evil.txt`, same-machine and empty selections rejected. |
| 111 | Per-VM internet kill switch for safe offline practice. | **Shipped v0.8.0** | Same firewall switch as item 53: the in-guest nftables policy blocks guest-originated internet and LAN traffic, both live and on every boot. Verified as item 53. |
| 112 | Ephemeral VM preset that resets cleanly on every shutdown. | **Shipped v0.8.0** | Tune → Practice & privacy → **Ephemeral machine** (`set_vm_ephemeral`): on every stop (and on demand with Reset now while stopped, `reset_vm_now`) AnyOS discards the overlay and its snapshots and creates a fresh copy-on-write disk from the base image, clearing the sync baseline so kept Windows-side shared files are pushed back into Linux. Ephemeral chip on the card. Verified live: a marker file vanished after stop/start, host share files stayed and reappeared in `~/AnyOS` after the fresh boot, fresh overlay 197,632 B grew to ~70 MB after boot, `vm.ephemeral_reset` was audit-logged twice, and the UI checkbox + chip worked. |
| 118 | Clipboard auto-clear timer and a “never sync passwords” rule. | **Shipped v0.8.0** | Settings → Clipboard & privacy → **Forget copied text after** (1/5/15/30/60 minutes or never; default 5; `clipboard_clear_minutes`), pruned on every read; secret-looking text (password/passwd/secret/api key/token/bearer/private-key markers, `ghp_`/`gho_`/`xoxb-` prefixes, long mixed-class opaque tokens, 32+ hex keys) is never written to history. Verified live: `password=hunter2` and a `ghp_…` token were skipped while plain notes and a URL were stored; the timer set to 15 in the UI saved and confirmed by toast, restored to 5; unit tests cover the heuristic and pruning. |
| 120 | Secure wipe/delete VM with irreversible shred option. | **Shipped v0.8.0** | The delete confirmation has a "Securely erase the disk (overwrites data first)" checkbox; `delete_vm(id, shred)` overwrites every `.qcow2`/`.img` file with a pseudo-random stream, flushes, then removes the folder and audit-logs the secure wipe. Verified live: a 71 MB booted overlay was wiped and deleted in 2.7 s (audit "Deleted Test Box with a secure wipe"), the UI flow (tick → "Erase & delete") removed a second machine in 2.8 s, and a unit test proves the file bytes are overwritten. Honest note: one overwrite pass on copy-on-write files; SSD wear-levelling is outside AnyOS's control. |
| 125 | Clear warning when exporting snapshots/configs that may contain secrets. | **Shipped v0.8.0** | Amber warnings in Backups (full backups are unencrypted and contain saved passwords, browser logins, SSH/GPG keys, tokens and personal files; home-folder archives likewise) and in Settings → Maintenance Center (exported config is cleaned: passwords, tokens, SSH keys and agent tokens removed; disks never exported). Verified: two warnings render in Backups and one in Maintenance Center; `config-export.json` has `guest_password: ""`, no agent token or key material, and machine entries carry only resources, display mode, ports and profile. |

## v0.7.0 batch (11 shipped)

| # | Upgrade | Status | What shipped |
| --- | --- | --- | --- |
| 48 | Audio output from guest to Windows with a volume/mute control. | **Shipped v0.7.0** | The desktop toolbar has a **Machine sound** popover (volume 0-100 % in 5 % steps + mute) that drives PulseAudio inside Linux over the existing SSH channel (`guest_audio_status` / `set_guest_audio`); guests without PulseAudio get a plain note. Verified live: 75 %/unmuted read, set 40 %, muted/unmuted, UI slider to 60 % reflected in the backend, restored to 75 %. |
| 51 | Seamless/fullscreen toggle with remembered window size and position. | **Shipped v0.7.0** | The AnyOS window remembers its size and position in logical pixels (`anyos.window.bounds`, debounced on resize/move) and restores them at launch, clamped to the current monitor so a window from a second screen never reopens off-screen; the fullscreen toggle (Ctrl+Alt+Shift+F) is unchanged. Verified: moved to 1500x900 at (160,110), stored `{w:985,h:591,x:107,y:73}`, relaunched to (161,110,1500,900); off-screen (5000,4000) clamped on-screen with 200x120 px reachable; window permissions added to the Tauri capability. |
| 76 | ? Native GPU/3D presenter (GL/Vulkan) with per-VM GPU mode and software fallback. | **Shipped v0.7.0** | Root causes of the old "black/frozen" Hardware 3D preview fixed: (1) AnyOS now always picks the real `QEMU (<machine>-0)` window ? before, once the first-open dialog had hidden it, the visible `-1` text console was embedded instead; (2) SDL DPI scaling is disabled so the GL window is in physical pixels and maps 1:1 to the display area; (3) `gl_fit` re-asserts the window geometry every 600 ms so the desktop fills the area after SDL self-resizes (modesets); (4) extra SDL helper windows are hidden. Verified on the RTX 4060 laptop: desktop fills the full 2560x1535 area at 1704x1016, survives a modeset to 1280x800, two focus-away/back cycles and still repaints (a magenta Tk window launched in the guest appeared); automatic VNC fallback stays. Hardware 3D remains opt-in (chosen in Tune or via High performance mode); software VNC stays the default for clipboard sharing. |
| 77 | GPU compatibility check with per-app guidance (Blender, CAD, games). | **Shipped v0.7.0** | The GPU & CUDA page has a **What can this PC run?** card built from the detected GPU, VRAM, driver CUDA version and host CPU count: AI/ML (CUDA), Blender, FreeCAD/KiCad/OpenSCAD, 3D games/Steam, video editing and everyday work each get a verdict (great / good / limited / not recommended), where to run it, a plain explanation and numbered steps. Verified with the real RTX 4060 Laptop GPU (8 GB, CUDA 13.5, 32 threads): cuda-ml great, Blender good, CAD good, gaming not recommended (play on Windows), video good, everyday great. |
| 78 | Performance modes: Low / Balanced / High graphics quality. | **Shipped v0.7.0** | Tune has a Performance mode picker that fills in a CPU/RAM preset for this PC (Low: up to 2 vCPU and 4 GB, Balanced: host recommendation, High: up to 8 vCPU and 12 GB) and applies graphics policy at start: Low caps auto-fit at a 1280x800 pixel budget and keeps guest compositing off; Balanced keeps VNC and compositing off; High enables Xfce compositing in the guest and, when Display & 3D is Auto, starts Hardware 3D with VNC fallback. Verified live: Low 3 GB/2 vCPU, VNC, compositing false, 1900x1080 fitted to 1336x760; High 12 GB/8 vCPU, Hardware 3D active, compositing true, fitted to 1896x1080; Balanced 8 GB/8 vCPU, VNC, compositing false, fitted to 1896x1080. |
| 82 | Automatic idle suspend/resume, with "keep running while I'm away" toggle. | **Shipped v0.7.0** | A background power watcher (every 2.5 s) pauses running machines with `suspend_reason="idle"` when the AnyOS window has been minimised or in the background for the configured timeout (default 10 min, 1-120), and resumes exactly those machines when AnyOS is back in front; a manual pause is never auto-resumed. Settings ? Power & performance has the switch, timeout and **Keep running while I'm away**. Verified: minimised ? paused with reason idle; brought AnyOS back ? resumed within seconds, agent health ok; keep-running enabled ? stayed running 80 s away; manual pause stayed paused while present. |
| 83 | Power-aware behavior: pause VMs on battery/low power and resume on AC. | **Shipped v0.7.0** | Settings ? Power & performance shows the live power source (Win32 `GetSystemPowerStatus`: AC/battery, percent, charging, Battery Saver) and a **Pause on battery power** switch; on battery the watcher pauses running machines with `suspend_reason="battery"` (toast notice) and resumes them when the charger returns. Desktops without a battery are unaffected. Verified with the debug-only fake power source (`fake-power.txt`): battery ? paused in 2.0 s with the battery toast; AC ? resumed in 2.0 s with the charger toast and healthy agent; toggle off ? not paused. Real Windows status read as "Plugged in" on this laptop. |
| 85 | Optional background preload of the default Workbench at app launch. | **Shipped v0.7.0** | Settings ? Power & performance ? **Preload Workbench when AnyOS starts** (off by default): at launch the default Workbench machine starts in the background without opening the desktop. Verified: with the switch on, the machine was running without any click and **Open** attached to the already-running desktop in 0.6 s; switch reset to off afterwards. |
| 89 | Snapshot thinning/retention policy. | **Shipped v0.7.0** | Settings ? Power & performance ? **Restore points to keep** (Keep all / newest 1, 2, 3, 5, 10): saving a new restore point removes older automatically created points beyond the limit (the legacy "anyos-restore" point is never pruned) and records `restore.prune` in the local audit log; the Backups dialog shows the policy. Verified: keep newest 2, created four named points ? only the newest two remained in the UI, in `qemu-img snapshot -l` and on disk; two prune audit entries. |
| 93 | Host CPU load awareness to avoid saturating Windows. | **Shipped v0.7.0** | The power watcher samples whole-PC CPU (`GetSystemTimes`); when other apps hold it at 85 %+ for five samples (~12 s) it lowers running engines to below-normal priority and says so, and restores above-normal after five calm samples below 65 %; the **Host-load guard** switch lives in Settings. Verified with a deliberate 27-worker host CPU hog: lowered to below-normal at 14.4 s with the toast "Windows is busy (86% CPU) ? Linux machines were lowered in priority?", restored to above-normal 12 s after the hog ended with the restore toast; the machine stayed running and healthy. |
| 95 | Battery/thermal-aware "quiet mode" for VM workloads. | **Shipped v0.7.0** | **Quiet mode** (Settings ? Power & performance) runs Linux engines at below-normal priority to keep the laptop cooler and quieter; it also engages automatically while Windows Battery Saver is on, and new engines start below-normal when it is active. Verified: quiet mode on ? QEMU priority below-normal in 0.8 s, off ? above-normal in 2.4 s; Battery Saver (fake power "saver") lowered it in 2.4 s without pausing the machine and restored it when off. |

## v0.6.0 batch (10 shipped)

| # | Upgrade | Status | What shipped |
| --- | --- | --- | --- |
| 79 | Live CPU, RAM, disk and network graphs for VM and host. | **Shipped v0.6.0** | Machine insights → Performance polls `vm_metrics` every 1.5 s: Linux CPU, memory, swap, disk and network from the guest agent's new `/metrics` endpoint (agent v3); Windows CPU/RAM and the QEMU process CPU/RSS from Windows APIs (no PowerShell/WMI); drawn as history sparklines. Verified live: QEMU 0.78% idle → 245.7% (2.46 host cores) after a benchmark, guest CPU 0.1% idle / 30.5% busy, 32 host threads. |
| 80 | Guest process/task monitor in the AnyOS UI. | **Shipped v0.6.0** | Processes tab lists the 40 busiest Linux processes (PID, CPU%, MEM%, RSS, running time, command, args) and stops a process after inline confirmation (`SIGTERM`). Verified: a `python3` busy loop was stopped ("Asked python3 (PID 2417) to stop.") and disappeared; PID 1 and Xorg (PID 883) were refused as protected. |
| 87 | Storage dashboard showing actual vs virtual disk usage per VM, plus images/caches. | **Shipped v0.6.0** | Storage & disk tab: Windows drive used/free, per-machine on-disk vs virtual size (`qemu-img info` actual-size / virtual-size), backing image presence, shared-folder size, images with current/in-use/unused badges, and engine, previous engine, downloads and backups sizes. Verified: overlay 48 MB on disk vs 64.0 GB virtual, workbench-0.5.1.qcow2 1.8 GB current + used by My Linux PC, engine 446 MB. |
| 90 | Virtual disk health check and repair wizard. | **Shipped v0.6.0** | Check disk runs `qemu-img check` on the stopped overlay (running machines show usage/backing only and ask to stop), parses errors, leaked clusters and corruptions, and lists issues; Repair disk runs `qemu-img check -r all` only after confirmation and is audit-logged. Verified stopped: "No errors were found — the virtual disk is healthy." (50.1 MB on disk, 64.0 GB virtual, backing present). Honest note: the repair command itself is covered by parser/unit tests and the checked/clean path, but was not exercised against a deliberately corrupted disk. |
| 94 | Benchmark button with score and tuning recommendations. | **Shipped v0.6.0** | Runs inside Linux: Python integer loop (one core, then a multiprocessing pool up to 8 workers) and 192 MB `dd` write/read; each of the four results is worth 25 points, with an Excellent/Good/Fair/Slow rating and advice comparing vCPU/RAM/disk with this PC and checking WHPX and startup notes. Verified live: 67–83/100 Good (single 9–17M ops/s, 8 workers 67–107M ops/s, write 452–505 MB/s, read 4.3–9.2 GB/s). |
| 98 | Doctor detail view with per-check "Fix" and "Re-run this check" buttons. | **Shipped v0.6.0** | Every Self-check row has Re-run (`doctor_check_one`) and, when repairable and not ok, Fix (`doctor_fix`: storage-write, engine, workbench, setup, machines, shares); a new "Shared folders" check verifies each machine's share folder is writable. Verified: renamed the host share folder away, Re-run showed the warning, Fix recreated it and repaired permissions inside Linux, and the row returned to ok. |
| 103 | "Run self-test" button covering engine, Workbench, shares, network and agent end to end. | **Shipped v0.6.0** | `run_self_test(id)` checks engine version, Workbench image, setup content, WHPX, Windows disk space, machine disk and backing chain, display stream, guest agent, a real shared-folder round-trip (host→guest then guest→host probe files, always cleaned up), Linux network (UDP DNS probe to 10.0.2.3 plus default route) and port forwards. Verified live: running 10 passed / 1 skipped (no forwards); stopped 6 passed / 5 skipped; Safe mode 9 passed / 2 skipped (share round-trip and forwards). Report saved to `selftest-last.json` and audit-logged. |
| 104 | Safe-mode launch without packs/shares to isolate problems. | **Shipped v0.6.0** | `start_vm` accepts `safe_mode`: no shared-folder sync or agent install, no user port forwards, audio off, no audio/swap/checklist/starter threads, always VNC; per-session flag cleared on stop; Safe mode pill on the card and desktop toolbar; confirm-first from the machine card. Verified: forward 8123→18123 not listening, a host probe file was not synced into Linux, startup notes stayed empty, self-test skipped share and forwards; after a normal start the forward listened again and folder sync worked. |
| 105 | Per-component repair actions for engine, Workbench, agent and shared folders. | **Shipped v0.6.0** | `repair_component(engine|workbench|agent|share)`: engine and Workbench are re-downloaded, SHA-256 verified and reinstalled through the setup pipeline (refused while a machine is running); agent is reinstalled over SSH and waited for on `/health`; shared folders recreate the Windows folder, fix ownership/permissions in Linux and write a probe file. Shown in Settings → Self-check → "End-to-end self-test & repairs" and in the insights Self-test tab. Verified live: shared folders and guest agent repaired while running, engine repaired while stopped (16.1 s, verified and reinstalled), engine refused while running with a clear message, Workbench was repaired while stopped in 90.2 s ("AnyOS Workbench was downloaded, verified and reinstalled (version 0.5.1)."), and the existing machine booted again from the reinstalled base with SSH up and agent health OK. |
| 108 | Health badges and "why is this machine slow?" diagnostics for every VM. | **Shipped v0.6.0** | Library cards show Healthy / Needs attention / Problem with the first reason; `list_vm_health` combines startup notes (software emulation, engine rollback, no audio, GL fallback), guest disk/memory/load and agent status. `why_is_it_slow` samples live metrics and explains hardware acceleration, display path, vCPU/RAM shape, guest CPU/memory/swap/disk and Windows pressure, with action buttons (Windows features, Tune, Processes, Storage). Verified: "Needs attention · Guest agent is not answering yet" during boot, "Healthy" when up; under real memory pressure (7% free) it reported "Some slowdowns found — Linux is almost out of memory" and the badge turned Needs attention. |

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
| 14 | “Did you know?” tips in loading, empty and success states. | Shipped v0.11.0 |
| 26 | Pack recommendations based on hardware, free disk and already-installed packs. | Shipped v0.11.0 |
| 101 | Update history: installed versions, dates, signatures and changelog. | **Shipped v0.12.0** | Installed updates are saved to `update-history.json` with version, date, channel, signature status and release notes, and shown in Release notes → This PC's update history. Verified live with empty and seeded history. |
| 149 | Learning milestones: first VM, first terminal command, first shared file, first Pack installed. | Shipped v0.11.0 |
| 150 | “What’s new” tour after each update highlighting only features relevant to that user. | Shipped v0.11.0 |
## v0.5.0 sprint (the 10 highlighted items)

| # | Upgrade | Status | What shipped |
| --- | --- | --- | --- |
| 1 | ⭐ Guided first-launch checklist inside Workbench: open browser, terminal, files, save a restore point, share a file — with remembered progress. | **Shipped v0.5.0** | Workbench Tkinter checklist (browser, terminal, files, share a file, restore point) with progress saved in ~/.config/anyos/checklist.json; auto-ticked share/restore markers; autostart once + Desktop/Applications launcher. |
| 2 | ⭐ “What do you want to do?” launcher on first desktop open: Learn Linux, Code, Write, Study, Build, Tinker. | **Shipped v0.5.0** | First-open "What do you want to do?" modal with Learn Linux / Code / Write / Study / Build / Tinker; choice saved on the machine (per VM). |
| 16 | ⭐ Install, update and uninstall actions for the Apps catalog, matching Packs. | **Shipped v0.5.0** | Apps catalog now has Install, Update (--only-upgrade) and Uninstall per app, with confirmations naming packages and free space; backend commands install_app/update_app/uninstall_app + list_installed_apps. |
| 25 | ⭐ “Lite” and “Full” variants for large packs so small disks can install just the core tools. | **Shipped v0.5.0** | Seven large packs (Data & AI, Game development, 3D/CAD/PCB, Arduino & electronics, Video & streaming, Home server, Study & notes) offer Lite and Full variants with separate packages, size and disk estimates; Full is default. |
| 50 | ⭐ Auto-fit guest desktop resolution to the AnyOS window via XRandR/virtio-gpu. | **Shipped v0.5.0** | Display resizes are debounced and sent to fit_guest_display, which finds the desktop DISPLAY/XAUTHORITY, selects the connected XRandR output, reuses or adds a mode via cvt/xrandr --newmode/--addmode, and sets it (clamped to 2560x1440, multiples of 8). Toggle in Settings; unsupported guests keep their resolution. |
| 56 | ⭐ Terminal tabs and split panes. | **Shipped v0.5.0** | Terminal workspace with up to 8 tabs and up to 4 panes per tab (split right / split down), each pane its own SSH PTY shell; per-pane status, reconnect and close; hidden tabs stay alive with correct per-pane resize. |
| 76 | ⭐ Native GPU/3D presenter (GL/Vulkan) with per-VM GPU mode and software fallback. | **Shipped v0.7.0** | Hardware 3D presenter implemented; v0.7.0 fixed GL window selection, DPI and geometry, with automatic VNC fallback and VNC as the default. |
| 96 | ⭐ Update channel selector (Stable/Beta) plus notify/download/install preferences. | **Shipped v0.5.0** | Settings has Stable/Beta channel, check on start, notify and opt-in download/install automatically. Backend check_app_update/install_app_update use signed latest.json manifests; Beta finds the newest prerelease with latest.json and falls back to Stable with a note; startup follow-through respects preferences. |
| 126 | ⭐ Global command palette (`Ctrl+K`) for every action and screen. | **Shipped v0.5.0** | Global Ctrl+K command palette (also Quick actions button in the sidebar) searches screens and per-machine actions (open desktop, terminal, start, pause, stop, shared folder) with arrow keys/Enter; yields while a terminal or desktop overlay is focused. |
| 141 | ⭐ Offline “Linux coach” assistant that explains errors using local docs and suggests next steps. | **Shipped v0.5.0** | Offline Linux Coach screen with 22 local topics covering common errors and how-to questions: matches pasted text with regex/keywords, explains meaning, numbered next steps, copyable commands, warnings, related Learn link. No network. |

## Shipped or partial from earlier / related items

| # | Upgrade | Status | Notes |
| --- | --- | --- | --- |
| 76 | Native GPU/3D presenter (GL/Vulkan) with per-VM GPU mode and software fallback. | **Shipped v0.7.0** | Hardware 3D presenter implemented; v0.7.0 fixed GL window selection, DPI and geometry, with automatic VNC fallback and VNC as the default. |
| 4 | Starter-project folders in `~/AnyOS` per preset (HTML page, Python script, Arduino sketch, spreadsheet, etc.). | Shipped v0.5.0 | Each launcher role writes starter files into the shared folder (~/AnyOS/Starter): HTML, Python, Bash, C/Makefile, Arduino sketch, notes, study plan, etc. Existing files are never overwritten. |
| 5 | Plain-language “What does this mean?” panel for technical terms and errors, with a “Why this matters” sentence. | **Shipped v0.12.0** | Offline "What does this mean?" glossary with 17 terms, plain-language definitions and "Why this matters"; ? buttons in Tune and Settings plus command palette, and Linux Coach still handles error explanations. |
| 9 | Automatic safe defaults for new VMs based on host capacity and free disk. | Shipped earlier | Host-aware recommended RAM/vCPU/disk defaults and one-time Workbench auto-tune (v0.4.0) plus host-capacity-aware Tune panel. |
| 10 | Friendlier progress copy and “what’s happening now” explanations during setup and downloads. | Shipped earlier | Automatic setup streams step-by-step progress and failure explanations; Packs/Apps stream install output lines (v0.3-v0.5). |
| 12 | Dismissible desktop tour on first Xfce login pointing out menu, terminal, files and Start Here. | Partial | First Workbench login shows the guided First Steps checklist (and it can be reopened from the Desktop); it is a checklist window rather than an animated desktop tour. |
| 15 | One-click “Start over safely” dialog that explains exactly what is kept and what is removed. | Shipped earlier | Settings > Start over explains kept vs removed items before resetting. |
| 17 | Persist installed app state across restarts like Packs now do. | Shipped v0.5.0 | Installed apps are recorded in ~/.local/share/anyos/apps/<id>.list inside the guest and read back by the Apps page after restarts; Uninstall removes only packages recorded at install time. |
| 29 | Disk-space warning before installs: “This needs X GB inside Linux; Y GB free.” | **Shipped v0.12.0** | Exact apt download/disk preview before app installs (`preview_app_install`), free-space warnings in Apps and Packs confirmations and pack cards, plus live storage alerts/extension. Verified live with Blender (89 MB download / 390 MB disk / 51.9 GB free) and Packs Containers. |
| 36 | More verified desktop distros: Fedora Workstation, Pop!_OS, Linux Mint, elementary, openSUSE Tumbleweed, CachyOS, Bazzite, Kali. | **Partial (v0.13.0)** | **7 of 8 verified.** Linux Mint 22 Cinnamon live desktop (verified 2027-01-01 on v0.12.0); openSUSE Tumbleweed GNOME Live desktop + welcome tour; Fedora Workstation 45 booted to its Anaconda installer (auto-install progressed through software installation to boot-loader setup); Pop!_OS 24.04 COSMIC live desktop + installer; CachyOS KDE Plasma live desktop + CachyOS Hello; Bazzite KDE Plasma live desktop + Bazzite Portal after adding UEFI (OVMF pflash) boot; Kali Linux 2026.4 installer language screen. Each image matched its official SHA-256 and booted in the real debug app with a deleted test VM afterward; evidence screenshots in `docs/media/v013-*.jpg`. **Remaining gap: elementary OS** - the official site only offers expiring token download links and no stable direct HTTPS ISO URL was found. |
| 44 | VM hardware editor while stopped: RAM, vCPU, disk, network, USB, display. | Partial | Tune edits RAM, vCPU, disk (stopped) and display/3D mode; network/USB device editing is not in the panel. |
| 45 | Live disk growth for Linux guests, expanding partitions and filesystems through the agent. | Shipped earlier | Live disk growth via QEMU block_resize + online growpart/resize2fs or XFS/btrfs/LVM (v0.4.0) and automatic low-storage alerts with live extension (v0.4.1). |
| 48 | Audio output from guest to Windows with a volume/mute control. | **Shipped v0.7.0** | Desktop toolbar Machine sound popover: volume 0-100 % and mute over SSH/PulseAudio; verified live. |
| 51 | Seamless/fullscreen toggle with remembered window size and position. | **Shipped v0.7.0** | Window bounds remembered and restored, clamped on-screen; fullscreen toggle Ctrl+Alt+Shift+F remains. |
| 55 | Restore-point browser with timestamps, notes, sizes and delete. | Shipped earlier | Named restore points with timestamps, labels and Delete in Backups; full VM backups list size/date and restore as a new machine (v0.4.0). |
| 97 | Content-update progress dialog and an explicit “roll back this content update” button. | Partial | A failed engine update automatically falls back to the previous engine at start; there is no interactive rollback button for content updates yet. |
| 100 | Crash recovery that keeps the VM alive, reopens the display and offers logs. | Partial | Display auto-reconnect, machine state reconciliation after crashes and storage safety net exist; there is no dedicated crash report/reopen flow with logs. |
| 103 | “Run self-test” button covering engine, Workbench, shares, network and agent end to end. | **Shipped v0.6.0** | run_self_test covers engine, Workbench, content, WHPX, disk, display, agent, share round-trip, network and forwards; verified live. |
| 109 | In-app release-notes viewer for app and content updates. | **Shipped v0.10.0** | In-app Release notes & update history viewer for app versions and Engine/Workbench content notes; verified in Settings with Escape close. |
| 145 | “Explain this command/error” button on selected terminal text and toast errors. | **Shipped v0.10.0** | Terminal toolbar Explain selection sends text to Linux Coach; every error toast offers an Explain action that prefills Coach; verified live. |
| 149 | Learning milestones: first VM, first terminal command, first shared file, first Pack installed. | Shipped v0.11.0 |

## Full list by theme

### Beginner onboarding & UX (1–15)

| # | Upgrade | Status |
| --- | --- | --- |
| 1 | ⭐ Guided first-launch checklist inside Workbench: open browser, terminal, files, save a restore point, share a file — with remembered progress. (highlighted) | Shipped v0.5.0 |
| 2 | ⭐ “What do you want to do?” launcher on first desktop open: Learn Linux, Code, Write, Study, Build, Tinker. (highlighted) | Shipped v0.5.0 |
| 3 | Role presets (Student, Developer, Creator, Tinkerer, Office) that choose packs, wallpaper, starter files and settings. | Planned |
| 4 | Starter-project folders in `~/AnyOS` per preset (HTML page, Python script, Arduino sketch, spreadsheet, etc.). | Shipped v0.5.0 |
| 5 | Plain-language “What does this mean?” panel for technical terms and errors, with a “Why this matters” sentence. | Shipped v0.12.0 |
| 6 | Contextual `?` help buttons on every screen that open the matching Learn section. | Shipped v0.10.0 |
| 7 | Built-in interactive first-hour tutorial VM that can be reset on demand. | Planned |
| 8 | First-run hardware check wizard explaining RAM, CPU and disk, and recommending safe VM defaults. | Shipped v0.10.0 |
| 9 | Automatic safe defaults for new VMs based on host capacity and free disk. | Shipped earlier |
| 10 | Friendlier progress copy and “what’s happening now” explanations during setup and downloads. | Shipped earlier |
| 11 | Guided shared-folder demo: drop a file on Windows, see it in Linux, send one back. | Shipped v0.11.0 |
| 12 | Dismissible desktop tour on first Xfce login pointing out menu, terminal, files and Start Here. | Partial |
| 13 | Keyboard shortcut overlay (`Ctrl+?`) for both AnyOS and the guest desktop. | Shipped v0.5.1 |
| 14 | “Did you know?” tips in loading, empty and success states. | Shipped v0.11.0 |
| 15 | One-click “Start over safely” dialog that explains exactly what is kept and what is removed. | Shipped earlier |

### Workbench, Packs & apps (16–35)

| # | Upgrade | Status |
| --- | --- | --- |
| 16 | ⭐ Install, update and uninstall actions for the Apps catalog, matching Packs. (highlighted) | Shipped v0.5.0 |
| 17 | Persist installed app state across restarts like Packs now do. | Shipped v0.5.0 |
| 18 | “Update pack” button with the changed download/disk size. | Shipped v0.11.0 |
| 19 | Install queue for multiple packs/apps with combined progress and cancel controls. | Planned |
| 20 | Per-pack uninstall options: keep shared dependencies, or deep clean. | Shipped v0.11.0 |
| 21 | Offline pack/cache export and import so software can be moved to another PC without internet. | Planned |
| 22 | App screenshots, icons and “what it replaces on Windows” lines in the catalog. | Planned |
| 23 | “Find a Linux alternative” search: type a Windows app name, get native/Flatpak options. | Shipped v0.10.0 |
| 24 | More Packs: Web Dev, Robotics/ROS 2, LaTeX, Music Production, Photography, Homelab, Kids Coding, Language Learning, Light Video Editing. | Planned |
| 25 | ⭐ “Lite” and “Full” variants for large packs so small disks can install just the core tools. (highlighted) | Shipped v0.5.0 |
| 26 | Pack recommendations based on hardware, free disk and already-installed packs. | Shipped v0.11.0 |
| 27 | App shortcuts in the Library that launch a guest application directly. | Shipped v0.11.0 |
| 28 | Per-package progress, ETA and download speed breakdown during installs. | Planned |
| 29 | Disk-space warning before installs: “This needs X GB inside Linux; Y GB free.” | Shipped v0.12.0 |
| 30 | One-click Flatpak + Flathub setup for apt-based machines. | Shipped v0.10.0 |
| 31 | Desktop shortcut to GNOME Software / KDE Discover / Xfce software centre. | Planned |
| 32 | Curated “Starter essentials” pack for users who want a fuller toolbox in one click. | Shipped v0.10.0 |
| 33 | “My setup recipe” save/restore of installed apps and packs for new machines. | Planned |
| 34 | App catalog refresh check so package names stay current with distro repos. | Shipped v0.12.0 |
| 35 | Post-install “Where is it?” toast with a button to open the new app. | Shipped v0.10.0 |

### Distros, VMs & devices (36–55)

| # | Upgrade | Status |
| --- | --- | --- |
| 36 | More verified desktop distros: Fedora Workstation, Pop!_OS, Linux Mint, elementary, openSUSE Tumbleweed, CachyOS, Bazzite, Kali. | Partial (7/8 verified; elementary pending stable URL) |
| 37 | Distro filters and sorting by size, difficulty, desktop, family and purpose. | Shipped v0.10.0 |
| 38 | “Best for beginners” badges based on real AnyOS testing. | Shipped v0.10.0 |
| 39 | Compatibility badges per distro: agent, shared folders, clipboard, auto-resize, snapshots. | Shipped v0.10.0 |
| 40 | Custom ISO wizard with automatic distro detection and metadata suggestions. | Shipped v0.10.0 |
| 41 | Image library manager: verify, rename, delete, re-download and see disk usage. | Planned |
| 42 | Explicit “reuse this image” flow for creating a second VM from cached images. | Shipped v0.12.0 |
| 43 | VM clone, rename, duplicate, archive and export/import (`.qcow2`/`.ova`). | Planned |
| 44 | VM hardware editor while stopped: RAM, vCPU, disk, network, USB, display. | Partial |
| 45 | Live disk growth for Linux guests, expanding partitions and filesystems through the agent. | Shipped earlier |
| 46 | Drag-and-drop files onto a VM card to copy them into the machine. | Planned |
| 47 | USB passthrough with a clear device picker. | Planned |
| 48 | Audio output from guest to Windows with a volume/mute control. | Shipped v0.7.0 | Desktop toolbar Machine sound popover: volume 0-100 % + mute over SSH/PulseAudio (`guest_audio_status`/`set_guest_audio`). Verified live in the UI and backend. |
| 49 | Multi-monitor / second-display windows for VMs. | Planned |
| 50 | ⭐ Auto-fit guest desktop resolution to the AnyOS window via XRandR/virtio-gpu. (highlighted) | Shipped v0.5.0 |
| 51 | Seamless/fullscreen toggle with remembered window size and position. | Shipped v0.7.0 | Window size and position remembered in localStorage (`anyos.window.bounds`) and restored at launch, clamped to the current monitor; Tauri window permissions added. Verified across restarts and off-screen bounds. |
| 52 | Network mode picker: NAT, host-only, bridged, with plain-language warnings. | Planned |
| 53 | Per-VM network kill switch for offline practice machines. | Shipped v0.8.0 | Tune → Practice & privacy → Offline practice machine (also set_vm_offline): in-guest nftables output-drop policy blocking internet/LAN while SSH, terminal, agent and sync keep working; live toggle and applied on every boot. Verified live. |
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
| 62 | Built-in SFTP/file browser panel for VMs. | Shipped v0.8.0 | Machine insights → Files: browse Linux over SSH, preview text ≤64 KB (binary detection), upload, download, new folder, rename, delete (confirm-first); writes confined to the Linux home folder. Verified live in backend and UI. |
| 63 | Shared-folder controls: pause, sync now, interval, per-folder excludes. | Shipped v0.8.0 | Sharing tab + set_sync_controls / sync_now: pause/resume, 2-60 s interval, up to 20 whole-name excludes, immediate nudge; loop re-reads the record each tick. Verified live. |
| 64 | Sync activity log with file counts, sizes and retry. | Shipped v0.8.0 | sync-log.jsonl per machine (newest 200; sent, received, deleted, conflicts, bytes, errors, duration) shown in the Sharing tab newest first; Sync now is retry. Verified live. |
| 65 | Conflict resolver UI with side-by-side compare and “keep both”. | Planned |
| 66 | Shared-folder trash/version history for accidental deletes and edits. | Planned |
| 67 | “Send to PC” right-click action inside Xfce. | Shipped v0.8.0 | anyos-send-to-pc helper + Thunar uca.xml custom action installed at boot; copies selected files to ~/AnyOS/From Linux so folder sync carries them to Windows. Verified helper + XML + sync (right-click menu not clicked). |
| 68 | Auto-export guest screenshots into Windows `Pictures/AnyOS`. | Planned |
| 69 | Global clipboard sync toggle, including image support. | Planned |
| 70 | Clipboard history with auto-clear for secrets. | Shipped v0.8.0 | Local clipboard-history.json (max 30) recorded by the clipboard bridge; Settings → Clipboard & privacy lists entries with age, copy-back and confirm-first clear. Verified live. |
| 71 | Drag-and-drop from Windows Explorer into a running VM window. | Planned |
| 72 | Right-click “Open in Linux” Windows Explorer integration for folders/files. | Planned |
| 73 | One-click backup of the guest home directory to a Windows zip/folder. | Shipped v0.5.1 |
| 74 | Shared-folder health check and permission repair tool. | Shipped v0.8.0 | share_health(id): Windows folder exists/writable, file count, and while running SSH, guest helper port and guest ~/AnyOS write probe, last sync time, plain issues; repair_share_folder + Repair button. Verified live in UI. |
| 75 | “Move files to another VM” transfer flow. | Shipped v0.8.0 | list_share_files + transfer_share_files copy chosen files into the target's share under from-<source>/ (validated, ≤50 files, ≤512 MB each) and nudge its sync; Sharing tab file list + target picker. Verified live end to end into a booted second machine. |

### Performance, graphics & storage (76–95)

| # | Upgrade | Status |
| --- | --- | --- |
| 76 | ⭐ Native GPU/3D presenter (GL/Vulkan) with per-VM GPU mode and software fallback. (highlighted) | Shipped v0.7.0 | Hardware 3D made reliable: always embeds the real `-0` GL window (not the `-1` text console after the first-open dialog), SDL DPI scaling off, `gl_fit` re-asserts geometry after SDL self-resizes, helper windows hidden. Verified full-area desktop, modeset, focus cycles and live repaint on the RTX 4060 laptop; opt-in (High mode or Hardware 3D), VNC default and fallback. |
| 77 | GPU compatibility check with per-app guidance (Blender, CAD, games). | Shipped v0.7.0 | GPU & CUDA page: 'What can this PC run?' per-app verdicts and steps for AI/ML, Blender, CAD, games, video and everyday work, computed from the detected GPU, VRAM, CUDA and host CPU. Verified with the real RTX 4060 Laptop GPU. |
| 78 | Performance modes: Low / Balanced / High graphics quality. | Shipped v0.7.0 | Tune Performance mode Low/Balanced/High with CPU/RAM presets: Low caps auto-fit at 1280x800 and compositing off; High enables guest compositing and Hardware 3D when display mode is Auto (VNC fallback); Balanced is the host recommendation on VNC. Verified all three modes live. |
| 79 | Live CPU, RAM, disk and network graphs for VM and host. | Shipped v0.6.0 | Machine insights → Performance: live Linux CPU/memory/disk/network/swap sparklines from agent `/metrics` plus Windows CPU/RAM and QEMU process CPU/RSS from Windows APIs. Verified live. |
| 80 | Guest process/task monitor in the AnyOS UI. | Shipped v0.6.0 | Machine insights → Processes: 40 busiest Linux processes with CPU/RAM/args and confirm-first SIGTERM Stop; core system/desktop processes are refused. Verified live. |
| 81 | Resource sliders while running (hot-add vCPU/RAM where supported). | Planned |
| 82 | Automatic idle suspend/resume, with “keep running while I’m away” toggle. | Shipped v0.7.0 | Power watcher auto-suspends machines when AnyOS is minimised/background for the idle timeout (`suspend_reason=idle`) and resumes them when AnyOS returns; manual pauses stay paused; Keep running while I'm away toggle. Verified live (minimise ? paused, return ? resumed). |
| 83 | Power-aware behavior: pause VMs on battery/low power and resume on AC. | Shipped v0.7.0 | Pause on battery power with live power source status (Win32 GetSystemPowerStatus), auto-resume on AC, toast notices; desktops without a battery unaffected. Verified live with the debug fake power source (pause in 2 s, resume in 2 s). |
| 84 | Fast-start snapshot for Workbench so first open feels instantaneous. | Planned |
| 85 | Optional background preload of the default Workbench at app launch. | Shipped v0.7.0 | Optional Preload Workbench at launch (off by default): starts the default Workbench in the background so Open attaches in under a second. Verified live. |
| 86 | Disk compact tool: fstrim guest, shrink overlay, show reclaimed space. | Shipped v0.5.1 |
| 87 | Storage dashboard showing actual vs virtual disk usage per VM, plus images/caches. | Shipped v0.6.0 | Machine insights → Storage & disk: host drive usage, per-VM actual vs virtual disk, backing image, share size, images with current/in-use badges, engine/downloads/backups sizes. Verified live. |
| 88 | One-click cleanup assistant for old downloads, unused images and orphaned overlays. | Shipped v0.5.1 |
| 89 | Snapshot thinning/retention policy. | Shipped v0.7.0 | Restore points to keep policy (Keep all / newest N): older auto restore points are pruned when a new one is saved (audit `restore.prune`); Backups dialog shows the policy. Verified: four points created, newest two kept on disk. |
| 90 | Virtual disk health check and repair wizard. | Shipped v0.6.0 | Machine insights → Storage & disk: stopped-disk `qemu-img check` with leaked-cluster/corruption report and confirm-first `-r all` repair (audit-logged). Verified on a healthy disk; repair command not exercised on a deliberately corrupted disk. |
| 91 | Network speed tuning and proxy configuration for QEMU user networking. | Planned |
| 92 | Memory ballooning driver integration for better host memory sharing. | Planned |
| 93 | Host CPU load awareness to avoid saturating Windows. | Shipped v0.7.0 | Host-load guard: whole-PC CPU ? 85 % for five samples lowers engines to below-normal priority with a notice, restores below 65 % for five samples. Verified with a 27-worker host CPU hog (lowered at 14.4 s, restored 12 s after). |
| 94 | Benchmark button with score and tuning recommendations. | Shipped v0.6.0 | Machine insights → Benchmark: in-guest single-core, all-core, disk write and disk read scored out of 100 with rating and tuning advice. Verified live (67–83/100 Good). |
| 95 | Battery/thermal-aware “quiet mode” for VM workloads. | Shipped v0.7.0 | Quiet mode runs engines at below-normal priority and engages automatically while Windows Battery Saver is on; engines start quiet when active. Verified live: quiet on/off and Battery Saver transitions changed QEMU priority within 0.4-2.4 s. |

### Reliability, updates & self-care (96–110)

| # | Upgrade | Status |
| --- | --- | --- |
| 96 | ⭐ Update channel selector (Stable/Beta) plus notify/download/install preferences. (highlighted) | Shipped v0.5.0 |
| 97 | Content-update progress dialog and an explicit “roll back this content update” button. | Partial |
| 98 | Doctor detail view with per-check “Fix” and “Re-run this check” buttons. | Shipped v0.6.0 | Settings → Self-check: every row has Re-run (`doctor_check_one`) and repairable rows have Fix (`doctor_fix`); new Shared folders check. Verified live by breaking and fixing the share folder. |
| 99 | Diagnostics bundle export (logs, versions, disk checks) with a privacy preview. | Shipped v0.5.1 |
| 100 | Crash recovery that keeps the VM alive, reopens the display and offers logs. | Partial |
| 101 | Update history: installed versions, dates, signatures and changelog. | Shipped v0.12.0 |
| 102 | Settings and machine-config backup/restore across PCs. | Shipped v0.5.1 |
| 103 | “Run self-test” button covering engine, Workbench, shares, network and agent end to end. | Shipped v0.6.0 | `run_self_test`: engine, Workbench, content, WHPX, disk, display stream, agent, shared-folder round-trip, Linux network and port forwards. Verified live (running 10 passed/1 skipped, stopped 6/5, Safe mode 9/2). |
| 104 | Safe-mode launch without packs/shares to isolate problems. | Shipped v0.6.0 | Safe mode start from the machine card: no folder sync, port forwards, audio, agent install or starter extras; always VNC; cleared on stop; pill on card and desktop toolbar. Verified live. |
| 105 | Per-component repair actions for engine, Workbench, agent and shared folders. | Shipped v0.6.0 | Per-component repair in Settings → Self-check and insights → Self-test: engine, Workbench, guest agent, shared folders. Verified live: share, agent and engine; Workbench shares the engine path (both verified live). |
| 106 | Full offline Help Center installed with the app. | Shipped v0.11.0 |
| 107 | Storage alerts before downloads with one-click cleanup. | Planned |
| 108 | Health badges and “why is this machine slow?” diagnostics for every VM. | Shipped v0.6.0 | Library health badges (Healthy / Needs attention / Problem + reason) from `list_vm_health`, and `why_is_it_slow` findings with action buttons. Verified live: boot warning, healthy, and memory-pressure warning. |
| 109 | In-app release-notes viewer for app and content updates. | Shipped v0.10.0 |
| 110 | “Report a problem” that prepares a local report the user can review before sending. | Shipped v0.5.1 |

### Security & privacy (111–125)

| # | Upgrade | Status |
| --- | --- | --- |
| 111 | Per-VM internet kill switch for safe offline practice. | Shipped v0.8.0 | Same per-VM firewall switch as item 53 (nftables inet anyos_offline), live and at every boot. Verified live. |
| 112 | Ephemeral VM preset that resets cleanly on every shutdown. | Shipped v0.8.0 | Ephemeral machine toggle / set_vm_ephemeral: fresh copy-on-write overlay from the base image on every stop and on-demand Reset now, snapshots discarded, sync baseline cleared so shared files are kept and pushed back into Linux; chip on card. Verified live across a stop/start cycle. |
| 113 | Encrypted VM disks with Windows Hello/password unlock. | Planned |
| 114 | Password-manager integration with one-click KeePassXC setup. | Planned |
| 115 | Auto-lock AnyOS on idle and require Windows Hello to resume. | Planned |
| 116 | Optional shared-folder malware scan (ClamAV) before opening files. | Planned |
| 117 | Audit log of installs, downloads, updates, shared-file changes and power actions. | Shipped v0.5.1 |
| 118 | Clipboard auto-clear timer and a “never sync passwords” rule. | Shipped v0.8.0 | Forget-copied-text-after timer (1-60 min or never, default 5; clipboard_clear_minutes) plus secret heuristic (markers, token prefixes, long mixed-class/hex keys) that is never written to history. Verified live and unit tests. |
| 119 | Update-signing details panel showing the verified key fingerprint. | Shipped v0.10.0 |
| 120 | Secure wipe/delete VM with irreversible shred option. | Shipped v0.8.0 | Delete confirmation checkbox; delete_vm(id, shred) overwrites .qcow2/.img files with pseudo-random bytes and flushes before removing the folder, audit-logs the wipe. Verified live (71 MB overlay in 2.7 s) and unit test. |
| 121 | Read-only vs read-write permission review for each shared folder. | Planned |
| 122 | Allowlisted-destination network mode for beginners. | Planned |
| 123 | Local privacy report proving no telemetry and showing what logs exist. | Shipped v0.5.1 |
| 124 | One-click guest-agent token rotation. | Shipped v0.5.1 |
| 125 | Clear warning when exporting snapshots/configs that may contain secrets. | Shipped v0.8.0 | Amber warnings in Backups (unencrypted full disk, home archive) and Maintenance Center (config export is cleaned); verified exported JSON blanks guest_password and contains no agent token or key material. |

### Developer & power tools (126–140)

| # | Upgrade | Status |
| --- | --- | --- |
| 126 | ⭐ Global command palette (`Ctrl+K`) for every action and screen. (highlighted) | Shipped v0.5.0 |
| 127 | CLI companion: `anyos vm start`, `anyos pack install`, `anyos doctor`. | Planned |
| 128 | Windows Explorer right-click: “Open this folder in Linux terminal”. | Planned |
| 129 | VS Code / Cursor / Zed install shortcut with Remote-SSH config generator. | Planned |
| 130 | Dev-container stack pack (Podman/Docker, Compose, common runtimes). | Planned |
| 131 | Project templates: React/Vite, Python/FastAPI, Rust, Go, Embedded, Data notebook. | Planned |
| 132 | Guest port auto-preview: detect a dev server and offer to open it in the Windows browser. | Shipped v0.10.0 |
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
| 144 | Interactive lessons with checkable tasks and progress badges. | Shipped v0.10.0 |
| 145 | “Explain this command/error” button on selected terminal text and toast errors. | Shipped v0.10.0 |
| 146 | Curated project gallery with one-click template VMs and screenshots. | Planned |
| 147 | Community pack and distro recommendations with verified-contributor badges. | Planned |
| 148 | Shareable setup recipes (safe JSON, no credentials) imported from a URL with preview. | Planned |
| 149 | Learning milestones: first VM, first terminal command, first shared file, first Pack installed. | Shipped v0.11.0 |
| 150 | “What’s new” tour after each update highlighting only features relevant to that user. | Shipped v0.11.0 |

## Summary counts

- Shipped v0.8.0: 13
- Shipped v0.7.0: 11
- Shipped v0.6.0: 10
- Shipped v0.5.1: 15
- Shipped v0.5.0: 11
- Shipped earlier: 5
- Partial: 13
- Planned: 72
- Total: 150

## Backlog principles

- Downloads and installs stay opt-in and explicit; checking for app updates only fetches signed release manifests.
- No telemetry. The offline Coach and checklist send nothing anywhere.
- Self-improvement is bounded: verified content updates, automatic engine rollback on failed start, and restore points; the app never modifies its own source.
