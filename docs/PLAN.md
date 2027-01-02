# AnyOS implementation plan

Status: accepted implementation plan. This file is the source of truth for the work in progress.

## Product goal

AnyOS is a small Windows shell that prepares itself automatically. The installer stays small; on
first launch, while online, the app downloads and verifies the engine runtime and the starter Linux
system, shows a clear "Getting AnyOS ready" screen, and lands the user in a working Linux desktop.
No Linux image, portable QEMU runtime, package toolchain, or manual browser download is required
from the user.

The app is designed for people who have never used Linux. They should be able to start working,
learning, and building without knowing what a hypervisor, ISO, or package manager is. Power users
still get a real terminal, root access, and the freedom to install anything inside Linux.

## Core rules

1. **Small shell, downloaded content.** The installer carries the app shell and bootstrapper only.
   Runtime and Linux content are versioned content packs downloaded by the app.
2. **Required setup is automatic.** First launch opens a Getting Ready screen and downloads every
   required component with progress, speed, ETA, retries, resume, mirror failover, and verification.
   The user does not press "Install QEMU" or visit a download page.
3. **No dead ends while online.** No missing-QEMU/WebView/SSH/tool errors, no `winget`, no system
   installs, no manual archives, no UAC prompt for the engine.
4. **Optional things are chosen.** Extra distros, Workbench packs, and guest apps are downloaded only
   after the user chooses them, with size and source shown.
5. **Offline after setup.** Once installed, the Workbench machine and its tools work without a
   network. A connection is needed only for first-time setup and optional additions.
6. **No false claims.** A feature or distro is advertised only when it is verified.

## First-run experience

Installer: Tauri shell + minimal WebView2 bootstrapper (small).

On first launch the app checks installed components and, when anything is missing, shows the
full-screen **Getting AnyOS Ready** flow:

1. Checking this PC (virtualization, free disk space).
2. Downloading the engine pack (portable QEMU + `qemu-img` + firmware).
3. Verifying and unpacking the engine.
4. Downloading the AnyOS Workbench content pack (prebuilt Linux desktop image).
5. Verifying the Workbench image.
6. Creating the first Linux machine (copy-on-write overlay, cloud-init seed).
7. Starting Linux.

If the connection drops, the screen says it is waiting for the network and resumes automatically.
If a mirror fails, it switches mirrors. If the app is closed, downloads resume on the next launch.
Corrupt or missing installed components are repaired automatically.

## Download architecture

- **Manifest:** versioned JSON with component id, name, version, size, extract size, SHA-256, asset
  kind, destination, and an ordered list of mirror URLs. Built-in fallback manifest so setup works
  even if the manifest cannot be refreshed.
- **Downloader:** written in Rust, runs entirely inside the app. No `winget`, `curl`, `tar`, or
  external installer. Native TLS for Windows certificate stores and system proxy support.
- **Reliability:** parallel chunked Range downloads, per-chunk resume, whole-file SHA-256, retries
  with exponential backoff, mirror rotation, persistent `.part` state, atomic finalisation.
- **Extraction:** in-process zip extraction with path-traversal protection; content installed under
  the app data directory (not Program Files, no admin rights).
- **Self-healing:** startup status check validates marker files and asset sizes; missing pieces are
  reported to the setup flow and downloaded again automatically.
- **Disk checks:** total required space is checked before downloading; a clear message explains any
  shortfall. `ANYOS_DATA_DIR` can redirect data storage for tests or advanced users.
- **Hosting:** primary GitHub Release assets, secondary mirrors configurable in the manifest.
  `scripts/build-content.ps1` packages assets and writes the manifest. Release automation publishes
  both.

## Content packs

| Component | Asset | Installed location | Notes |
|---|---|---|---|
| Engine | `anyos-engine-<ver>.zip` | `<data>/runtime/qemu` | Portable QEMU runtime, GPLv2 notices and source offer included in release |
| Workbench | `anyos-workbench-<ver>.qcow2` | `<data>/images/workbench.qcow2` | Prebuilt Debian 13 + Xfce desktop + curated tools + guest agent + offline guide |

The Workbench image is prepared by us, so first boot does not depend on third-party package mirrors.
Workbench tool set includes desktop essentials, web browser, office suite, development toolchain
(C/C++, Python, Node, Go, git, build tools), media/graphics basics, networking tools, documentation,
and learning material. Heavier or specialist tools are Workbench Packs downloaded on demand.

A machine created from Workbench uses a qcow2 overlay backed by the read-only base image, plus a
cloud-init seed for the user account, SSH key, hostname, timezone, and agent token.

## Security and engine fixes

- Forward guest SSH and agent ports on `127.0.0.1` only.
- Store `guest_user`, per-machine share directory, and base image reference in every machine record.
- Strictly validate all user-controlled paths, filenames, URLs, names, and credentials.
- Enforce HTTPS for downloads (plus local `file://` for development/tests only).
- VNC WebSocket bridge requires a random per-machine token and validates it during handshake;
  proxies are cleaned up when a machine stops.
- Narrow Tauri CSP and capabilities; validate opener targets.
- Guest agent uses constant-time token comparison, loopback binding, read timeouts, and body limits.
- Share sync: reject traversal components and backslashes, propagate real deletions including the
  last file, detect conflicts instead of silently overwriting, exclude temp files, and use async
  sleeps.
- QEMU launch captures stderr, detects immediate exits, and reports actionable errors. WHPX startup
  failures retry with a simpler configuration and fall back to TCG with a visible explanation.
- Prefer bundled host tools (OpenSSH portable build in release resources) over system tools; key
  generation moves in-process where practical. Release packaging documents any remaining helper.
- Remove auto-install QEMU/winget paths and all manual-install UI copy.

## Distro catalog and tools

- Validate every catalog URL and SHA-256 in CI. Remove or replace dead entries.
- Add capability metadata per distro (cloud-init, agent, desktop, package manager, live-only).
- Upgraded apps catalog: package-manager adapters for apt, dnf, pacman, zypper, apk, xbps, and nix;
  install/uninstall with explicit confirmation, sizes, and streaming logs.
- Starter kits clearly state extra download size and ask before installing; Workbench ships with its
  curated tools already included.

## Beginner UX

- Getting Ready screen with clear phases and a calm recovery state.
- Goal-based home: Learn Linux, Write code, Office and study, Create, Build and tinker.
- Library shows machines and a ready-to-start Workbench card.
- Downloads show size, source, checksum status, speed and ETA.
- Learn page grows offline guides; first-hour guidance stays inside the app.
- Settings: masked password with reveal, accurate storage paths, data folder picker/explanation,
  system check, repair action, and no misleading copy.
- Accessibility: keyboard focus states, icon-button labels, reduced motion, responsive layout.

## Build, CI, release and verification

- Fix BOMs, corrupted docs, version drift, and stale claims.
- Add CI: frontend build/tests, Rust fmt/clippy/tests, catalog validation, content packaging checks,
  installer build, secret scan.
- Add release workflow for signed updater artifacts and content assets.
- Acceptance tests:
  - fresh online Windows: install, launch, automatic setup completes, Linux desktop opens;
  - network drops mid-download: auto-resumes; app restart resumes from partial data;
  - corrupt part or dead mirror: recovers automatically;
  - no QEMU/OpenSSH/curl/tar needed on host; no UAC for engine; no manual download;
  - installed app works offline afterwards;
  - optional distro and app downloads ask first;
  - path traversal, loopback-only port and auth tests pass.

## Explicit non-goals for this delivery

- Bundling all Linux distributions or every Linux package in the installer.
- Guaranteeing downloads without any internet connection or free disk space.
- Claiming SmartScreen is clean without a purchased Authenticode certificate.
- Shipping the experimental native GL 3D presenter as stable before input/clipboard/fullscreen
  integration is verified.

## Implementation status

Implemented in the working tree:

- Repo hygiene: BOMs, README/release docs, version 0.3.0, CI and release workflows.
- Automatic setup: manifest, parallel chunked resumable downloader with Range support, SHA-256
  verification, mirror failover, offline wait/resume, in-process zip extraction, startup status and
  self-repair, plus the full-screen Getting AnyOS Ready UI.
- Security/correctness: loopback-only forwarded ports, per-machine user/share folder, strict image
  and path validation, SHA-512 support, token-authenticated VNC bridge, CSP/capability tightening,
  hardened agent, rewritten shared-folder sync (deletions, conflicts, traversal, async), QEMU
  startup error capture with WHPX fallback, legacy data-folder migration.
- Content pipeline: `scripts/build-content.ps1`, `scripts/build-workbench.sh`,
  `scripts/prepare-host-tools.ps1`, `scripts/make-latest.ps1`.
- Catalog/tools: 9 verified distro entries with live URLs and official checksums; package-manager
  adapters for apps; honest capability gating for desktop/starter kits.
- Product: automatic Workbench machine creation, optional downloads confirmed first, updated Learn,
  Settings, README and release docs.
- Bounded self-improvement: `doctor.rs` self-check + safe self-repair (Settings → Self-check &
  improvement), independent content-pack update checks from the published `bootstrap.json`, cached
  content manifests, versioned Workbench base filenames + `workbench.current` pointer so updates
  never change an existing machine's backing file, atomic runtime swap with `runtime/qemu.previous`
  kept for rollback, and `scripts/build-content.ps1` writes versioned Workbench destinations.

Verified locally:

- `npm run build`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`
  (31 tests), catalog validator (9/9 URLs live), guest-agent Python compile.
- Real bootstrap run through the built debug app with a local manifest: engine downloaded and
  unpacked, Workbench installed, markers written, SSH key generated, overlay VM record and seed
  created, Getting Ready reached the Ready screen.
- Real QEMU 11.2.0 x86_64 runtime: overlay/snapshot commands validated; QEMU argument set accepted;
  Debian 13 cloud image booted under TCG, cloud-init completed, SSH login worked, agent installed
  and `/health` + `/notices` answered through the forwarded host port.
- Host tool download and `make-latest.ps1` tested with pinned/mock inputs.
- Real AnyOS Workbench 0.3.0 image built from Debian 13 (Trixie): full Debian kernel with DRM,
  Xorg, LightDM autologin, Xfce, Firefox ESR, Thunderbird, LibreOffice, GIMP/Inkscape/Krita, VLC,
  FFmpeg, full development toolchains and the rest of the curated set; cloud-init/SSH state cleaned.
  Compressed release asset: 2,070,356,992 bytes (1.93 GiB), under GitHub's 2 GiB per-file limit
  (SHA-256 `2d3e924c42f93c1527ff39d28fb16fe09398831912564f1aa89a1dd66b80ad52`).
  Xfce uses a clean single full-width top panel profile (`image/xfce/xfce4-panel.xml`) instead of
  Debian's default two-panel layout, whose bottom dock and status area were clipped in the VM display.
  The panel layout was verified visually at 1280x800 and inside the running app
  (`docs/media/workbench-preview.png`).
- Full end-to-end test through the actual debug app and CDP-driven UI:
  fresh data folder -> Getting AnyOS Ready -> verified install of the real engine pack (82 MB) and
  real Workbench image -> Ready screen -> click Open my Linux PC -> QEMU 11.2 starts with WHPX ->
  noVNC shows the Xfce desktop -> cloud-init creates a fresh `anyos` user -> Start Here.txt and
  AnyOS Guide.txt appear -> agent `/health` responds -> shared folder sync works both ways.
- Second full end-to-end run with the final panel-corrected Workbench image: fresh data folder,
  verified setup, Ready screen, Open my Linux PC, WHPX boot, fresh user from a clean base image,
  single top Xfce panel with no clipped dock/icons, Start Here guide, agent health, preview saved to
  `docs/media/workbench-preview.png`.
- Windows installer packaging verified locally: NSIS `AnyOS_0.3.0_x64-setup.exe` (13.05 MiB) and
  MSI `AnyOS_0.3.0_x64_en-US.msi` (14.85 MiB) with test-key updater signatures and `latest.json`.
  These were test-signed previews only (not for production); local build outputs were removed after
  verification to save disk space and are reproduced by the scripts/release workflow.
- Self-improvement end-to-end through the actual Settings UI: doctor reports 100/100; local update
  manifest `1.0-test` -> `2.0-test` detected; Install update downloads both components, rotates the
  engine to a new version, leaves `runtime/qemu.previous`, installs Workbench 2.0 as a new versioned
  file, updates `workbench.current`, keeps the existing VM's old backing base intact, caches the
  new manifest and reports the latest content afterwards.

Additional polish completed after the first verification pass:

- Workbench Xfce panel layout fixed (single clean full-width top panel, no clipped dock/status area)
  and verified visually; preview saved at `docs/media/workbench-preview.png`.
- Optional **Workbench Packs** page (`src/screens/Packs.tsx`, `src-tauri/src/packs.rs`): Data & AI,
  Game development, 3D/CAD/PCB, Arduino & electronics, Video & streaming, Home server, Security lab,
  Study & notes. Sizes/packages are shown, confirmation is required, installs stream inside the running
  apt-based Linux machine; UI verified via `docs/media/packs-preview.png`.
- Workbench downloads are validated with `qemu-img check` before activation.
- If a newly updated engine fails to start, `start_vm` now falls back to `runtime/qemu.previous`.
- Catalog Fedora mirror switched to `mirrors.kernel.org` for reliable validation.
- Local test-signed NSIS/MSI installers and `latest.json` packaging verified (13.05 MiB / 14.85 MiB).
- Final WHPX-built Workbench image: 2,075,594,240 bytes (1.93 GiB), SHA-256
  `3f5b1884482661e104d0db76e0043d0c46277ecaac1ea65b9ea86b5d21327da4`, `qemu-img check` clean.
  Fresh-app E2E passed again (Ready -> Open -> WHPX -> fresh `anyos` user -> agent health).
- Real Workbench Packs E2E through the app: the first Study pack attempt exposed that Debian 13 no
  longer packages `anki`; the pack was replaced with `granule`, `goldendict-ng`, `zim` and
  `xournalpp` (Debian Trixie packages, ~200 MB download). Rerun through the Packs UI with native
  confirmation and streamed apt output reached **Installed**, and all four binaries were confirmed on
  PATH inside the running Workbench. Updated UI preview: `docs/media/packs-preview.png`.
- Production updater key generated at `%USERPROFILE%\.tauri\anyos.key` (password in
  `anyos.key.password`), matching public key embedded in `src-tauri/tauri.conf.json`, encrypted
  GitHub Actions secrets set, and a local production-signed `tauri build` completed with no key
  mismatch (NSIS 13.05 MiB, MSI 14.86 MiB).

Release pipeline (completed 2026-12-27):

- Commit `98777cf` on `main`; annotated tag `v0.3.0`; GitHub Release
  <https://github.com/geethudinoyt/AnyOS/releases/tag/v0.3.0> published 2026-12-27T19:29:55Z.
- **Release workflow run [52157450901](https://github.com/geethudinoyt/AnyOS/actions/runs/52157450901)
  succeeded** (Workbench image job 6m26s; Windows installer/content job 11m15s).
- `scripts/build-workbench.sh` was rewritten for CI to boot the Debian 13 cloud image under KVM with
  a throwaway cloud-init builder account, install packages over SSH, apply the same AnyOS guest
  files, remove the builder and flatten/compress the overlay. This avoided GitHub-hosted runner
  restrictions that broke libguestfs appliance networking (passt namespace/seccomp and slirp DNS).
- The workflow keeps packaged content outside `dist/` because Vite empties `dist/` during the
  frontend build, and verifies all release assets exist before publishing.
- Published Workbench image: `anyos-workbench-0.3.0.qcow2`, 2,076,143,104 bytes (1.93 GiB),
  SHA-256 `8802d8c24b0db6c43046a794def8a1ec2f5db8fae3547ce4f36b0e5e30ed3392`.
- Published engine pack: `anyos-engine-0.3.0.zip`, 88,318,756 bytes, SHA-256
  `b6dae4301d081a18d6d70a194b2cf0f0fe61ae01357a790e66cf74f691870f13` (downloaded from the public
  release and hash matched).
- Published installers: `AnyOS_0.3.0_x64-setup.exe` 13,685,786 bytes (SHA-256
  `a4700ad4405c9f37e8a7c01095fa49b641db4410361f6c40eda786a62a7448b2`) and
  `AnyOS_0.3.0_x64_en-US.msi` 15,581,184 bytes (SHA-256
  `2ec6a3009eeacbc483543992d304a2805907963d6572e27bc22400af415dc51f`), with `.sig` files signed by
  the production key, plus `latest.json` and `bootstrap.json`.
- Public `releases/latest/download/bootstrap.json` and `latest.json` return 200; all asset URLs
  return 200 with the expected sizes; GitHub's SHA-256 asset digests match the manifest for engine,
  Workbench, installers and manifests.

Still external / future:

- Clean-machine acceptance on a second physical Windows PC and Authenticode certificate purchase.
- Auto-update verification from v0.3.0 to a newer release (requires publishing v0.3.x/v0.4.0).
- Existing v0.1.0 preview installs need one manual v0.3.0 install because v0.3.0 rotated the updater
  signing key; updates from v0.3.0 onward verify with the new key.

## Polish round (released in v0.3.1)

- **Real terminal PTY resize.** `src-tauri/agent/anyos-pty-bridge.py` runs over a plain SSH
  channel, owns a real `pty.fork()` login shell, and accepts framed input (`D` + length + bytes)
  and resize (`R` + cols + rows) events on stdin. The Rust side writes frames and never injects
  `stty` into the foreground program; resize uses `TIOCSWINSZ`, so the kernel delivers `SIGWINCH`.
  Guest harness verified: initial `24 80`, resize to `31 101`, foreground process received
  `WINCH` for both resizes. Terminal UI sends debounced size changes from xterm's FitAddon.
- **Workbench Packs uninstall and measured sizes.** Packs now show measured download and disk
  sizes from Debian 13 on the real Workbench base: Data & AI 155 MB / 1.0 GB, Game development
  50 MB / 190 MB, 3D/CAD/PCB 480 MB / 2.3 GB, Arduino & electronics 225 MB / 1.2 GB, Video &
  streaming 275 MB / 880 MB, Home server 105 MB / 390 MB, Security lab 35 MB / 95 MB, Study &
  notes 190 MB / 550 MB. An install writes a marker under `~/.local/share/anyos/packs/` listing
  only the packages that were missing, so base-image tools are never owned by a pack. Installed
  state is read back from the guest (survives restarts/navigation); Remove uninstalls only owned
  packages, keeps packages listed by another installed pack, runs autoremove and clears the
  marker. Real-app E2E: Study & notes installed, marker and binaries confirmed, state persisted
  after navigation, Remove removed packages and cleared the marker while base tools stayed.
- **High-DPI, responsive and accessibility pass.** Startup window now fits inside the monitor's
  logical work area (shrinking on 1366×768@125% / 1080p@150% instead of opening off-screen); min
  window is 900×560. Added responsive breakpoints at 1120/1020/940px width and 700px height,
  raised `--text-3` contrast, added global `:focus-visible` rings, reduced-motion override,
  high-contrast token fallback, text selection for page content, dialog roles, aria-labels on
  icon-only controls, aria-live for progress/log/toasts, Space/Enter keyboard handling for
  cards/screenshots and proper roles/labels on search, selects, ranges and progress bars.
  Mock-backed browser audit across 7 screens at 900×560, 1024?640, 1280?720 and 1440?900 found
  zero horizontal overflow and zero unnamed controls; Setup verified at the same sizes after
  fixing a grid min-content overflow in setup component rows.
- **Workbench image headroom.** Build cleanup now keeps English locales only, keeps only
  `copyright` files under `/usr/share/doc`, removes APT binary caches, runs `fstrim -av` before
  poweroff and compresses the flattened image with 2 MiB zstd clusters. Measured on the published
  Workbench image: recompressed trimmed image is 1,907,023,872 bytes (1.78 GiB), 161.3 MiB smaller
  than 2,076,143,104 bytes, leaving 240.5 MB under GitHub's 2 GiB limit; `qemu-img check` clean and
  a fresh boot reached LightDM/Xfce with Start Here on the desktop. The published v0.3.0 assets
  were not replaced.
- **Tests:** 36 Rust unit tests (terminal framing/bridge embedding, pack install/uninstall plans,
  shared-package protection), frontend build/typecheck, Python compile of both guest helpers.

## Audio fix (v0.3.1)

Root cause of silent YouTube/Firefox audio in Workbench was two-layered:

1. `vm.rs` launched QEMU without any sound device or host audio backend (`-audiodev`/HDA), so
the guest had no sound card at all.
2. Workbench images up to 0.3.0 were built with `--no-install-recommends` and did not include
PulseAudio/PipeWire/ALSA tools — only `libpulse0` and the Xfce panel plugin. Even when an HDA
card was added manually, the HDA codec powered on muted at 0% and PulseAudio's default sink
inherited that mute.

Fix:

- `vm.rs` now adds `-audiodev dsound,id=snd0 -device intel-hda -device hda-duplex,audiodev=snd0`.
If every acceleration mode fails with audio, the launch loop retries without audio so a PC with
no usable output device still starts Linux (with a note in `startup-mode.txt`).
- On VM start, apt-based desktop guests run a background `ensure_audio` helper: it installs
`pulseaudio pulseaudio-utils alsa-utils` only if missing, unmutes HDA Master to 75%, starts
`pulseaudio.socket`/`pulseaudio.service` (or a user daemon), and sets the default PulseAudio sink
unmuted at 75%. So existing 0.3.0 Workbench machines are repaired on their next start without a
new image.
- `scripts/build-workbench.sh` includes `pulseaudio pulseaudio-utils alsa-utils` for future images,
and `image/anyos-first-login` unmutes the HDA mixer and waits briefly for PulseAudio at every login.

Verified: QEMU 11.2 accepts DirectSound + Intel HDA; an audio capture run with QEMU's `wav` backend
while `speaker-test -D pulse` played a 440 Hz tone produced a nonzero WAV (2,054,940 PCM bytes,
peak 24770). Full app E2E on a fresh copy of the published Workbench image: QEMU started with HDA +
DirectSound, `ensure_audio` installed PulseAudio in the background, `/proc/asound/cards` showed
`HDA Intel`, `pactl` reported sink `Mute: no` at 75%, and `speaker-test -D pulse` completed cleanly.

## v0.3.1 published

- Commit `486d1e9` on `main`; annotated tag `v0.3.1`; GitHub Release
  <https://github.com/geethudinoyt/AnyOS/releases/tag/v0.3.1> published 2026-12-27T21:16:35Z.
- Release workflow run `52170255905` succeeded (Workbench build 7m44s, Windows installer/content
  job 10m42s); CI on `main` for the same commit also runs.
- Published v0.3.1 assets: `AnyOS_0.3.1_x64-setup.exe` 13,699,858 bytes (`bbbb529a...`),
  `AnyOS_0.3.1_x64_en-US.msi` 15,597,568 bytes (`e1f4b415...`),
  `anyos-engine-0.3.1.zip` 88,318,756 bytes (`cb572193b084cbf87b25ab2205f0f2fcaeba2baf6c6f1ef761e004356e530afa`),
  `anyos-workbench-0.3.1.qcow2` 1,911,539,200 bytes / 1.78 GiB
  (`a5e0137496c3cd353471b4b2bfbd023a455edead8b37ea5471c3117d91bac94a`), plus `latest.json` and
  `bootstrap.json`. Latest endpoints return 200 and `latest.json` reports version 0.3.1.
- Verified the published v0.3.1 Workbench image through the actual app: booted with QEMU Intel HDA
  (DirectSound), `/proc/asound/cards` showed HDA Intel, PulseAudio was already installed in the
  image, the default sink was unmuted at 75% from the login helper, and `speaker-test -D pulse`
  completed. Also verified the 0.3.0 image repair path: with the audio-hardware build, the
  background `ensure_audio` helper installed PulseAudio on first boot and unmuted the sink.

## Drawbacks round (v0.4.0)

Goal: remove or work around the practical limits of the 0.3.x Workbench VM — resource
ceilings, containers, GPU/CUDA, localhost services, shared-folder churn, backups and missing
dev tools — and verify each in the real app.

### What changed

- **Resource tuning + swap + disk growth.** `VmRecord` gained `port_forwards`, `auto_tuned` and
  `disk_grow_pending`. New command `update_vm_resources` validates RAM/vCPU against the host
  (`host_capacity`) and grows a stopped machine's qcow2 with `qemu-img resize`; a Tune modal on
  each Library card edits RAM/vCPU/disk. `Settings` gained `defaults_version` and migrates the
  untouched legacy 4096 MB / 4 vCPU / 20 GB defaults once to `qemu::recommended_resources()`
  (host-aware: 8 GB / 8 vCPU / 64 GB on this 32 GB / 32-thread PC; bounded 2–8 GB and 2–8 vCPU).
  The default Workbench record auto-tunes once on its next start if it was created with the old
  4 GB/4 vCPU shape (never shrinks, custom machines untouched). A guest helper creates a 2 GB
  `/swapfile` on apt desktops when no swap exists; another grows the root partition/filesystem
  after a disk enlargement (`growpart` + `resize2fs` with a PATH including `/usr/sbin:/sbin`).
- **Containers + Rust.** `scripts/build-workbench.sh` now installs
  `podman podman-compose uidmap passt nftables aardvark-dns pkg-config` in new Workbench images, and `user_data` adds a
  subordinate UID/GID range for new accounts. New confirm-first Workbench Packs:
  `containers` (Podman + podman-compose + uidmap + passt + nftables + aardvark-dns), `docker` (docker.io + docker-cli +
  docker-compose, post-install adds the user to `docker` and enables the service) and `rust`
  (rustc + cargo + pkg-config). `packs.rs` gained a validated `post_install_script` hook and the
  `server` pack now includes `uidmap`/`passt` for rootless Podman.
- **Port forwarding.** Saved per-machine rules are added to the QEMU `-netdev user` hostfwd
  string on start (filtering unavailable/reserved ports so QEMU still boots) and applied/removed
  live via the HMP monitor (`hostfwd_add n0 tcp:127.0.0.1:H-:G`, `hostfwd_remove ...`, verified
  with `info usernet`). A Ports modal on each Library card adds/removes TCP/UDP rules, offers
  common port presets and opens `http://127.0.0.1:<port>`; validation rejects internal AnyOS
  ports, ports reserved by other machines, duplicates, unavailable host ports and bad input.
- **Restore points + full backups.** `safety.rs` now supports named internal qcow2 snapshots
  (`anyos-<UTC timestamp>[-slug]`; legacy `anyos-restore` still recognized) with list/create/
  restore/delete while stopped. New `backups.rs` writes standalone compressed (`zstd` qcow2)
  backups + seed + metadata to `<share_root>/Backups/<machine>-<timestamp>/`, validates ids and
  metadata, and restores as a new machine with copied disk/seed, fresh ports/token, preserved
  resources/settings and `auto_tuned` set so a restore is not silently resized. `BackupsModal`
  covers per-machine restore points/full backups and a global Backups list for deleted machines.
- **GPU & CUDA.** New `gpu.rs` + `Gpu.tsx` + sidebar route. `nvidia-smi` provides name, free/
  total VRAM, driver and CUDA driver version. CUDA cannot be passed into QEMU on Windows, so the
  page manages a host-side Python environment inside `data/cuda`: downloads pinned `uv 0.14.0`
  (SHA-256 checked), creates a Python 3.12 venv, installs `cupy-cuda12x` plus the minimal CUDA
  runtime/CCCL/NVRTC packages (~300 MB download, 601 MB on disk), writes a runtime marker and
  cleans its cache. `gpu_test` runs a CuPy vector computation and checks the exact result;
  `gpu_list_scripts` scans machine shared folders for `.py` files, validates paths and runs them
  on the GPU; `gpu_add_example` writes `cuda_demo.py` into the first machine's share. The page
  explains the VM passthrough limit and the WSL2 route for Linux+CUDA.
- **Sync hardening + docs.** Ignored churn folders are now identical in
  `agent/anyos-agent.py`, `agent.rs` manifest/validation: `.git`, `node_modules`, `target`,
  `__pycache__`, `.venv`, `venv`, `.cache`, `.pytest_cache` (verified both directions; regular
  files still sync). Settings, Start Here, README and release docs explain the mirror-vs-mount
  limit. Native 9p/virtiofs is unavailable in the bundled Windows QEMU (`-virtfs` disabled).

### Verified in the real debug app (WHPX, published 0.3.1 base unless noted)

- Legacy data migration: `settings.json` rewritten 4096/4/20 → 8192/8/64 with `defaults_version=1`;
  a legacy Workbench record (4096/4) auto-tuned to 8192/8 on start (`NPROC=8`, 7.8 GiB RAM,
  `/swapfile 2G`).
- Tune modal: 10 GB / 6 vCPU / 80 GB saved; `qemu-img` virtual size 80 GiB; next boot guest
  reported `NPROC=6`, 9.7 GiB RAM, `/dev/vda1` 79G, `disk_grow_pending` cleared.
- Containers pack via Packs UI: installed in 86 s; rootless `podman run hello-world` OK,
  `podman-compose -f compose.yaml up` OK (`Hello from Docker!`, rc 0). Docker pack: installed in
  40 s; `docker --version` 26.1.5, `docker compose version` 2.26.1-4, daemon active, new SSH
  session groups include `docker`, `docker run hello-world` OK as `anyos`.
- Rust pack: installed in 44 s; `rustc 1.85.1`, `cargo 1.85.1`, `pkg-config 1.8.1`; compiled and
  ran `/tmp/rusttest/hello` → `rust-compile-ok`.
- Ports modal: added 8080 while VM running → host `curl http://127.0.0.1:8080/` returned guest
  HTTP server output; stopped/restarted VM with rule saved → same curl worked after guest server
  start; removed rule → port closed and `port_forwards` empty; reserved host port 55452 showed
  the backend error in the modal.
- Restore points: created `before-change` and `after-change` via UI; snapshot list showed both;
  restored `before-change` and deleted `after-change`; next boot had `rp-test.txt` absent and
  earlier `/home/anyos/backup-probe.txt` present.
- Full backup: `Back up this machine now` produced `AnyOS/Backups/my-linux-pc-20261227-220943`
  (`disk.qcow2` 2.4 GB, `seed.img`, `backup.json`) in 67 s. Deleted original VM via UI, backup
  remained, restored as `My Linux PC (restored)` (3 s); booted restored VM and confirmed
  `/home/anyos/backup-probe.txt`, `~/AnyOS/share-probe.txt`, 6 vCPU, 9.7 GiB RAM, 79G root and
  active swap.
- GPU page: detected `NVIDIA GeForce RTX 4060 Laptop GPU`, 8 GB (5.9 free), driver 621.47, CUDA
  13.5. Confirm-first install filled the log (uv download verified, uvenv, CuPy packages) and
  finished at 601 MB; CUDA test passed with `ok: true`, device RTX 4060, memory 8187 MB, CuPy
  14.3.0, result = expected = `3.333328333335e+17`, relative error 0.0. `cuda_demo.py` created in
  the shared folder synced into guest `~/AnyOS`, and the UI Run produced GPU output (sum of
  squares `333332824159420416`) with Passed.
- Sync ignore: guest `.venv`, `node_modules`, `__pycache__`, `proj/target`, `.git` files never
  reached host; host-only `node_modules`/`.venv` files never reached guest; normal
  `proj/src/visible.txt` and `hostdir/from-host.txt` mirrored both ways.
- Static checks during the round: `cargo test` 49 passed, `clippy --all-targets -- -D warnings`
  clean, frontend `npm run build` clean, Python compile clean.

### Remaining platform limits (honest)

- GPU passthrough into the QEMU Linux guest is not available on consumer Windows; CUDA is provided
  on the Windows host and the WSL2 route is documented (this host currently has Windows Hypervisor
  Platform working for WHPX but Virtual Machine Platform disabled, so WSL2 needs Windows features
  + restart before use).
- Nested KVM/QEMU inside the WHPX guest is not supported; containers are the supported workflow.
- Shared folder remains a polling two-way mirror (no virtfs/9p/virtiofs in the bundled Windows
  QEMU build); churn folders are skipped by policy in both directions.
- Workbench new-image verification (Podman/podman-compose/pkg-config preinstalled) happens in the
  v0.4.0 Release workflow; local E2E used the published 0.3.1 base plus newly added Packs.

### Follow-up on v0.4.0 draft image check

Booting the first v0.4.0 draft Workbench image from the Release workflow revealed `podman run` worked but `podman-compose` failed because building with `--no-install-recommends` skipped netavark's recommended `nftables` (and `aardvark-dns`). Installing those packages inside the draft VM fixed compose immediately (`Hello from Docker!`, `COMPOSE_RC=0`). The build script, Containers/Home server/Docker Packs and docs were updated, the draft release and tag were replaced, and the image rebuilt so Compose works out of the box.

### v0.4.0 published

- Commits on `main`: `502599c` (feature round) and `f096693` (include `nftables` and
  `aardvark-dns` for out-of-the-box Podman Compose). Annotated tag `v0.4.0` points at `f096693`;
  Release workflow run `52184798774` succeeded (Workbench build, installer/content job) and
  CI run `52184789548` on the same commit succeeded.
- Draft image check caught netavark needing its recommended `nftables` (and `aardvark-dns`) when
  Workbench is built with `--no-install-recommends`: `podman run` worked, `podman-compose` initially
  failed with `unable to execute nft`. The first draft release and tag were deleted, the build
  script + Packs + docs were updated, and the release was rebuilt. Final image verified through
  the debug app: Podman, podman-compose, pkg-config, PulseAudio/HDA, swap, subuid mapping present;
  `podman run hello-world` and `podman-compose -f compose.yaml up` both returned `Hello from Docker!`
  with no extra installs.
- Published [AnyOS 0.4.0](https://github.com/geethudinoyt/AnyOS/releases/tag/v0.4.0) on
  2026-12-27T23:26:42Z with 8 assets: `AnyOS_0.4.0_x64-setup.exe` 13,795,022 bytes
  (`2950b381...3612`), `AnyOS_0.4.0_x64_en-US.msi` 15,728,640 bytes (`4a1c3872...94c8`),
  `anyos-engine-0.4.0.zip` 88,318,756 bytes
  (`bd0f705357c453e98d93847aa2b37b67648091beccff73923a04dccccad265d7`),
  `anyos-workbench-0.4.0.qcow2` 1,979,891,712 bytes / 1.84 GiB
  (`639315f010a66e0a949a0f149dfb978fcf274595a7b5f1fc800cb55cb338ae4d`), and manifests/signatures.
  Public `/releases/latest/download/latest.json` and `bootstrap.json` return HTTP 200, report
  version 0.4.0, and HEAD requests for engine/Workbench/installers return matching sizes.

## Storage safety net (v0.4.1)

- **Why:** installing or downloading large things inside a thin VM could fill Linux storage and fail mid-task while Windows had plenty of free space. The fix watches automatically, names the task and space needed, asks before resizing by default, and grows the filesystem live.
- **Backend:** new `src-tauri/src/storage.rs`:
  - `begin_task(vm_id, label, disk_mb)` / RAII `TaskGuard` registry; wired into Packs install/uninstall, Apps install, starter-kit profile and desktop provisioning so alerts can say e.g. "Installing Data & AI".
  - Background watcher thread started in `lib.rs` setup, loops every 8 s over running VMs using `agent::health_quick` (short 1.5 s connect / 4 s timeout client added in `agent.rs`).
  - Thresholds: low when free < 2 GB or < 6% of the Linux filesystem; critical < 512 MB.
  - Suggestion: `suggested_extra_gb(disk_gb, free_mb, task)` - known task -> ceil(task MB / 1024) + 2 GB headroom - current free GB, min 8 GB; unknown task -> 10 GB; round up to even GB; cap at 512 GB disk limit. Host check requires `extra_gb * 1024 + 4096 MB` free on the machine-data drive (4 GB Windows headroom).
  - Events `anyos://storage-alert`, `anyos://storage-extended`, `anyos://storage-error`; commands `storage_report`, `snooze_storage_alert`, `vm::extend_vm_storage`. Watcher state (per VM) avoids repeat alerts via fingerprint (severity/task/extra/disk/host-can-extend), supports 15-minute snooze, 25 s suppression after live growth, 900 s after a restart-required result, and resets when free space recovers.
  - Optional `Settings.auto_extend_storage` (serde default false): in auto mode the watcher calls the same extension routine and emits `storage-extended`; if the host lacks room it still falls back to the normal alert.
- **Live extension (`vm.rs`):**
  - System disk now attaches as `-drive if=none,id=disk0,...` + `-device virtio-blk-pci,drive=disk0` so the block device has a stable QEMU id.
  - Running VM: HMP `block_resize disk0 <new>G`, then SSH runs `DISK_GROW_SCRIPT`: `growpart` (vd/sd/nvme patterns), ext2/3/4 `resize2fs`, XFS `xfs_growfs`, btrfs `filesystem resize max`, LVM `pvresize` + `lvextend -r`, then prints `ANYOS_DISK_KB=<total> <used> <avail>` and `ANYOS_DISK_OK`. Live grow succeeded in 2 s on Workbench; if guest growth fails after QEMU resize, record is updated with `disk_grow_pending=true` and result says restart is required. Suspended VM path resizes the block device and marks pending.
  - Stopped VM: `qemu-img resize disk.qcow2 <new>G`, `disk_grow_pending=true`; next start's existing `ensure_disk_grow` grows the guest and clears pending (verified 90->94 GB, guest 93G root).
  - Concurrency guarded by per-VM `ExtendSlot`; host free check repeated inside extension (`extend_vm_storage_inner`).
- **UI:** `StorageAlertModal.tsx` renders the first queued alert over any screen (z-index 700): title (low vs almost out), task line ("Installing Data & AI" needs more room, about 1.0 GB inside Linux), free inside Linux / free on this PC / disk now / suggested extension grid, approve copy ("Linux grows its partition and filesystem while running, so this task can continue without a reboot"), host-not-enough explanation, Not now (snoozes 15 min) and Extend by N GB (primary). Store listens to all three events, queues alerts by VM, clears alerts when VMs stop via `refreshVms`, and adds `extendStorage` / `snoozeStorageAlert` actions. Settings gets the automatic storage extension checkbox. `types.ts`/`api.ts` carry `StorageReport`, `StorageExtendResult`, `storageReport`, `extendVmStorage`, `snoozeStorageAlert`, and `auto_extend_storage`.
- **Verified in the real debug app (WHPX, published v0.4.0 Workbench image):**
  - Filled guest root with `fallocate` to 1.3 GB free -> modal appeared over the live desktop: generic running-task wording, +10 GB suggestion (64->74 GB). Approved -> toast "Storage extended by 10 GB - Linux now has 74 GB total with 10.8 GB free.", modal closed in 2 s, VM kept running, `lsblk` showed vda 74G / vda1 73.9G, Library card showed 74 GB and 11 GB free, record disk_gb=74, grow_pending=false.
  - Started Data & AI Pack install via UI (native confirmation), then filled guest to 2.3 GB free -> modal named "Installing Data & AI" needing about 1.0 GB, suggested +8 GB (74->82 GB). Approved while install was unpacking -> 8 GB live growth finished in 2 s; Pack completed with "Data & AI pack is installed inside Linux", marker listed jupyter-notebook/pandas/sklearn/seaborn, `/usr/bin/jupyter-notebook` present; guest back to 68 GB free after deleting fill files.
  - Enabled Settings checkbox and saved (`auto_extend_storage=true`); after filling to 2.3 GB free, watcher auto-extended with no dialog: final rebuilt app grew 94->104 GB (default 10 GB), Library showed 104 GB and 12 GB free, record grow_pending=false.
  - Disabled auto in UI; after suppress settled, filled to 2.3 GB free -> modal reappeared; Not now closed and stayed closed for the next 12 s (snooze 15 min); disk unchanged.
  - Stopped VM: `extend_vm_storage(id, 4)` returned "Disk grown from 90 GB to 94 GB. Linux will expand its filesystem the next time the machine starts."; `qemu-img info` virtual size 94 GiB, record pending true; next start cleared pending and guest showed vda 94G / vda1 93G / 80G free.
  - Unit tests in `storage.rs` cover thresholds, task/free suggestion math (8 GB task with ~0 free -> 10 GB), host 4 GB reserve, report host_can_extend, nested task registry cleanup; `vm.rs` covers disk0 drive option, HMP error detection, grow markers; `cargo test` 54 passed, clippy -D warnings clean, frontend build clean.
- **Remaining honest notes:** auto mode still refuses to extend if Windows lacks the required free space and shows the warning alert; growth requires guest tools `growpart` + filesystem resizer (present in Workbench and Debian/Ubuntu cloud images); a VM started by an older app build without `disk0` asks for a stop/start before live resize works (stopped/Tune path still works).

### v0.4.1 published

- Commit `b801813` on `main` ("v0.4.1: automatic low-storage alerts and live VM disk extension"); annotated tag `v0.4.1`. Release workflow run `52191481922` succeeded and the release was published at
  <https://github.com/geethudinoyt/AnyOS/releases/tag/v0.4.1> on 2026-12-28T00:23:50Z with 8 assets.
- Published assets: `AnyOS_0.4.1_x64-setup.exe` 13,810,959 bytes
  (`e716a29f4c7fcc88d120ca0e9f70ab607b73de5d5ac8c19df40e3ab47529f780`),
  `AnyOS_0.4.1_x64_en-US.msi` 15,749,120 bytes
  (`296fab4e3b79fdb4b18e74859ce7eb820de04dadbab8e0aa1c368d0727df086d`),
  `anyos-engine-0.4.1.zip` 88,318,756 bytes
  (`853c6445ac8e67119c604b794a51b95b7a2c681ea70cd7aaf5acbcd85de02797`),
  `anyos-workbench-0.4.1.qcow2` 1,977,226,752 bytes / 1.84 GiB
  (`01ba76a861daaecd1e2e4c5d2be515fba31fd746a3ab4dc7e4e5580996963e77`), signatures and manifests.
  Public `/releases/latest/download/latest.json` and `bootstrap.json` return HTTP 200, report
  0.4.1, and HEAD requests for engine/Workbench/installers return matching sizes.
- Final v0.4.1 image booted through the debug app: Start Here storage text present, Podman,
  podman-compose, pkg-config, HDA audio and 2 GB swap present; filling Linux to 2.3 GB free triggered
  the alert and Extend by 10 GB grew 64->74 GB live in 1 s (free 11.7 GB) with the VM still running.

## v0.5.0: the highlighted sprint from the 150 upgrades (2026-12-28)

Scope delivered in this release (11 shipped + 1 preview from the 150-item list; every item is tracked in `docs/ROADMAP.md`):
items 1 (guided checklist), 2 ("What do you want to do?" launcher), 4 (starter files), 16 (Apps install/update/uninstall),
17 (persisted installed app state), 25 (Pack Lite/Full variants), 50 (auto-fit resolution), 56 (terminal tabs/splits),
96 (update channel/preferences), 126 (Ctrl+K command palette), 141 (offline Linux Coach); item 76 (native GL presenter) is
implemented as an opt-in preview with automatic VNC fallback because its presentation proved unstable after focus/mode
changes in testing.

### Backend
- `src-tauri/src/onboarding.rs`: `apply_role_preset` writes starter files for six roles (learn, code, write, study, build, tinker) into the machine's shared folder `Starter/` without overwriting existing edits, and records `role`/`welcome_done` on the machine; `skip_welcome`; `mark_restore_point_saved` writes a marker into `<share>/.anyos-onboarding/restore-point` from restore-point and backup creation; `install_guest_checklist` installs/updates the Tkinter checklist (`/usr/local/bin/anyos-welcome`), autostart (`--once`), Desktop/Applications launchers and Xfce trust metadata over SSH, installing `python3-tk` first on older Workbench images.
- `image/anyos-welcome.py` + `image/anyos-checklist*.desktop`: dark Tkinter first-steps checklist with 5 tasks (browser, terminal, files, share a file, restore point), progress bar and saved state in `~/.config/anyos/checklist.json`; share/restore steps auto-tick; action buttons launch Firefox, Terminal, Thunar and the shared folder. `scripts/build-workbench.sh` adds `python3-tk` and installs the helper/autostart/launcher for new images.
- `src-tauri/src/apps.rs`: `list_installed_apps`, `install_app` (apt path records only packages that were missing before install in `~/.local/share/anyos/apps/<id>.list`; other package managers also write a marker), `update_app` (`apt-get install -y --only-upgrade <packages>`), `uninstall_app` (removes only recorded packages plus `autoremove`, deletes the marker; an empty marker keeps base tools).
- `src-tauri/src/packs.rs`: `PackVariant` + `Pack.variants`; Lite variants for data-ai, gamedev, design3d, electronics, video, server, study with separate packages/sizes; `install_pack(id, pack_id, variant_id, on_event)` validates the variant and uses its package set, disk estimate and label; uninstall ownership accepts all variants' packages.
- `src-tauri/src/display.rs`: `fit_guest_display(id, width, height)` runs an SSH script that discovers DISPLAY/XAUTHORITY from the desktop session, selects the connected XRandR output, reuses an existing mode or creates one (guest `cvt` when available, otherwise `cvt_modeline(w,h)` generated in Rust), adds and sets it, and reports `ANYOS_FIT_OK/SAME/UNSUPPORTED/FAILED`. `fit_mode` clamps to 800..3840 x 600..2160, caps at 2560x1440 pixels and rounds to multiples of 8.
- `src-tauri/src/updates.rs`: `check_app_update(channel)` and `install_app_update(channel, on_event)` using `tauri_plugin_updater::UpdaterExt` with explicit endpoints. Stable = latest GitHub release `latest.json`; Beta = newest non-draft prerelease on GitHub with a `latest.json` asset, falling back to Stable with a note when none exists. Production public key verification is unchanged; progress streams over a Channel.
- `src-tauri/src/settings.rs`: `auto_fit_resolution` (default true), `update_channel` (stable/beta), `update_check_on_start`, `update_notify`, `update_download_install` (default false); `save_settings` sanitizes the channel.
- `src-tauri/src/store.rs` / `vm.rs` / `backups.rs`: per-VM `gpu_mode` (auto/native/vnc), `gpu_fallback`, `gpu_note`, `welcome_done`, `role`; `set_vm_gpu_mode`; `start_vm` uses VNC for auto/vnc and tries the GL presenter only for explicit `native`, checking that the SDL window appears and falling back to VNC with the GL error recorded; `win32::find` now selects QEMU's graphical `QEMU (<name>-0)` SDL window instead of a console/helper window.
- `src-tauri/src/lib.rs` registers the new modules/commands; `qemu.rs` adds `gl_window_exists`.

### Frontend
- `src/components/RoleWelcomeModal.tsx` + `Display.tsx`: first-open per-machine role launcher; hides the native GL window while the modal/provisioning overlay is visible and reattaches afterwards.
- `src/screens/Apps.tsx`: Installed/Update/Uninstall actions, persisted installed state polling, free-space note in the confirmation, retry states, updates log line.
- `src/screens/Packs.tsx`: Full/Lite selector on cards with packages/sizes per variant, variant-aware confirm and install button, free-space check against variant disk estimate.
- `src/screens/Terminal.tsx`: tabs + split panes (up to 8 tabs, 4 panes/tab), independent xterm/PTY per pane, per-pane status/reconnect/close, zero-size hidden tab resize guard, dev automation registry `__anyosTerms`.
- `src/screens/Display.tsx`: debounced auto-fit effect calling `fit_guest_display` on container size changes with retries for slow-booting desktops; one-time fallback toast; GL attach/detach blocked under overlays.
- `src/components/TuneModal.tsx`: Display & 3D mode picker (Auto software-safe default, Hardware 3D opt-in preview, Compatible VNC only) with saved state and fallback note; calls `set_vm_gpu_mode`.
- `src/components/CommandPalette.tsx` + `App.tsx` + `Sidebar.tsx`: Ctrl+K command palette over screens and per-machine actions (open desktop, terminal, start, pause, stop, open shared folder), keyboard navigation, Quick actions sidebar button; suppressed while terminal/display overlays own the keyboard.
- `src/screens/Coach.tsx` + `src/lib/coach.ts`: offline Linux Coach with 22 topics, regex/keyword scoring, quick prompts, browse/filter list, copyable commands, warnings and Learn link; reachable from sidebar, palette and Learn.
- `src/screens/Settings.tsx`: update channel segmented control, check-on-start/notify/auto-install toggles, backend-based Check/Install with progress and release notes; auto-fit resolution toggle; per-VM display text update.
- `src/lib/router.ts`: `#/coach`; styles for role launcher, terminal tabs/panes, pack variants, palette, coach and segmented controls.

### Verified in the real debug app (WHPX, v0.4.1 Workbench base plus runtime checklist install)
- Role launcher: choosing Code added `README.md`, `hello.py`, `hello.sh`, `web/index.html` to `AnyOS\My-Linux-PC\Starter` (host view) and saved `role=code`, `welcome_done=true`; toast confirmed 4 files.
- Checklist: installed helper, Desktop launcher and autostart present; `python3-tk` installed on the 0.4.1 base; launching `anyos-welcome` produced the window with 5 tasks, progress "2 of 5 done", with `share` and `restore` auto-ticked in `~/.config/anyos/checklist.json` after shared files existed and a restore point named "Sprint E2E" was created; screenshot `docs/media/v05-onboarding-checklist.png`.
- Apps: Nmap (already in base) install/uninstall kept `/usr/bin/nmap` and removed only the marker; Meld (not in base) installed via the confirm dialog in ~75 s with marker `meld` (version 3.22.3-1), Update completed via `--only-upgrade`, Uninstall removed the package and marker and returned the card to Install.
- Packs: all seven large packs showed Full/Lite selectors; Video & streaming Lite showed only `handbrake` (25 MB / 70 MB), installed `ghb` with marker `video.list=handbrake` while `obs-studio`/`kdenlive` stayed uninstalled; Remove removed `ghb` and the marker.
- Auto-fit: VNC display canvas 1704x1064 with guest `xrandr` reporting 1704x1064; native GL run fitted guest to 1704x1016 (the GL run used the same fit command and generated modeline without `cvt`); an earlier manual `xrandr --newmode/--addmode/--mode` test confirmed user modes are accepted on the Workbench modesetting driver.
- Terminal: tabs/splits E2E produced sessions 1..4 in separate shells; single pane 222x49 -> side-by-side 110x48 each -> stacked 110x15/110x33; per-pane marker outputs only in their own pane; closing active pane left 2 panes; closing tab 2 left tab 1 with its original PTY and output alive; screenshot `docs/media/v05-terminal-splits.png`.
- Palette: Ctrl+K opened, "terminal" matched the running machine action, "coach" matched Linux Coach and Enter navigated to `#/coach`; Escape/backdrop close verified.
- Coach: "Permission denied" returned meaning, 5 steps and 5 commands; apt-lock chip returned the lock topic; unknown input returned the no-match guidance; 22 topics in the browse list; screenshot `docs/media/v05-linux-coach.png`.
- Updates: Beta + Check returned "You're on the latest version (0.5.0). No beta build is published right now, so the Stable channel is checked instead."; Save persisted `update_channel=beta`; after reload Beta remained selected and the startup check ran (localStorage lastCheck updated); Stable + Check returned latest version (0.5.0); all toggles persisted; screenshot `docs/media/v05-update-settings.png`.
- Display mode: Auto starts VNC ("Live"), Hardware 3D started `virtio-vga-gl,xres=1704,yres=1016,edid=on` + `-display sdl,gl=on`, Xorg logged `modeset(0): glamor X acceleration enabled on virgl`, the owned SDL `-0` window showed Xfce at 2561x1535 and the desktop rendered after auto-fit. **Caveat:** the SDL GL presentation showed black/frozen/partial frames after focus changes or mode switches; auto-fit worked but presentation was not reliable, so `auto` defaults to VNC, Hardware 3D is labelled an opt-in preview in Tune, startup verifies window presence and falls back to VNC recording `gpu_note`. Screenshot of the picker: `docs/media/v05-tune-display.png`.
- Checks: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` (62 passed), `npm run build`, catalog/secret/agent/shell/YAML checks.

### Release v0.5.0
- Version 0.5.0 in `package.json`, `package-lock.json`, `src-tauri/Cargo.toml`, `tauri.conf.json`, `Settings` fallback, scripts defaults and release workflow default. Release build/publish details are recorded in `docs/release.md`.

### v0.5.0 published

- Commit `911d4a9` on `main` ("v0.5.0: onboarding, apps lifecycle, pack variants, terminal splits, auto-fit, palette, Linux Coach and update channels"); annotated tag `v0.5.0`. Release workflow run `52214880789` succeeded (Workbench image job and installer/content job); release published at <https://github.com/geethudinoyt/AnyOS/releases/tag/v0.5.0> on 2026-12-28T03:34:49Z with 8 assets. CI run `52214877367` passed (catalog/agent/secrets, web build, Rust tests/lints).
- Published assets: `AnyOS_0.5.0_x64-setup.exe` 13,866,554 bytes (`e53cdb900e7ebe3875b88f0c489ab3b7c0266caff24bf06ad86a6e98f9849eb2`), `AnyOS_0.5.0_x64_en-US.msi` 15,818,752 bytes (`575a6d93bc3db41d1f299275545c6278c4636d1ef56a1de91e8227b3f1370a9d`), `anyos-engine-0.5.0.zip` 88,318,756 bytes (`0b40a334c87ba05504988c5283963f699b52f79965a55bf4665a76e56ad6d21c`), `anyos-workbench-0.5.0.qcow2` 1,976,901,632 bytes / 1.84 GiB (`bd9f744196ef4f91069c4df638cbe55156802a49201933f7faa04aca2443a1c0`), plus `.sig` files, `latest.json` and `bootstrap.json`.
- Public `/releases/latest/download/bootstrap.json` and `latest.json` return HTTP 200 and report version 0.5.0; component sizes/hashes match the bootstrap manifest; HEAD requests for setup.exe, MSI, engine zip, Workbench qcow2, bootstrap.json and latest.json all return 200. The Workbench image is under GitHub's 2 GiB asset limit by ~170 MB and was built by the release workflow with `python3-tk` and the checklist helper files baked into `scripts/build-workbench.sh`. The updater manifest notes and release body were updated to the v0.5.0 highlights (make-latest.ps1 default notes made generic for future releases; release.yml passes the v0.5.0 notes).
- Remaining honest notes: the final v0.5.0 Workbench image was built and published by CI and its checklist install path was verified in the real app on the v0.4.1 base; a fresh cold-boot of the v0.5.0 qcow2 itself was not repeated locally. Re-uploaded the updater manifest after replacing its notes so both the tagged asset URL and /releases/latest/download/latest.json now serve the v0.5.0 notes. Hardware 3D remains an opt-in preview (not default) because GL presentation was unstable after focus/modeset changes in local testing.

## v0.5.1: care, privacy, terminal tools and daily-use polish (2026-12-28)

Another 15 shipped items and 5 partial items from the 150 roadmap (see `docs/ROADMAP.md`; now 15 shipped in v0.5.1, 11 in v0.5.0, 5 earlier, 16 partial, 103 planned).

### Backend
- `src-tauri/src/audit.rs`: append-only local `audit.log` JSONL (`record`, `recent`, commands `list_audit`/`clear_audit`); wired into VM start/stop/delete, terminal opens, Pack/App install/update/uninstall, restore points, full backups, update installs, home backups, cleanup deletes, disk compaction, diagnostics export, config export/import and agent token rotation.
- `src-tauri/src/tools.rs`: `list_guest_ports` (parses `ss -ltnpH`, skips infrastructure ports 22/53/5355/7788), `backup_home` (SSH tar.gz of guest home excluding share/caches/heavy dirs to `AnyOS/Backups`), `compact_vm_disk` (qemu-img convert -c preserving backing file, qemu-img check, rename swap, reports reclaimed bytes), `cleanup_scan`/`cleanup_delete` (old downloads, unused images protecting all overlay backing chains and current Workbench, orphan VM folders, qemu.previous; deletes only under data_dir after confirmation), `create_diagnostics` (local zip summary.json + diagnostics.txt + last 80 lines of qemu-start.log per VM, privacy preview, sanitized settings/VMs, editable report, prefilled issue URL), `export_config`/`import_config` (schema-1 JSON with settings sans password and machine configs; applies settings and updates matching stopped VMs), `privacy_report`, `learning_milestones`.
- `src-tauri/src/clipboard.rs`: native Win32 Unicode clipboard read/write commands (`clipboard_read_text`, `clipboard_write_text`) so copy/paste never triggers a WebView2 permission prompt.
- `src-tauri/src/agent.rs`: `rotate_agent_token` installs a fresh token, restarts the guest agent and sync loop, rolls the record back if the guest agent does not come back.
- Frontend uses the native clipboard bridge in Terminal, Display, Coach and MaintenanceCenter.

### Frontend
- `Terminal.tsx`: tab shortcuts (Ctrl+Shift+T/W), scrollback search with match counter and F3/Shift+F3, copy/copy-all/paste, font zoom 9-28 px persisted in `anyos.terminal.prefs`, four themes, and a Snippets drawer (5 default + custom snippets, persist in `anyos.terminal.snippets`, explain-before-run confirmation).
- `ShortcutsModal.tsx` (F1 / Ctrl+? / palette action) lists AnyOS and Linux desktop shortcuts.
- `PortsModal.tsx`: listening-inside-Linux list with Forward & open, refresh, 10 dev-port presets.
- `BackupsModal.tsx`: Back up home folder (running) and Compact disk (stopped) sections with results.
- `MaintenanceCenter.tsx` in Settings: cleanup assistant, diagnostics bundle + privacy preview + editable report + issue link, config export/import via native file dialogs, privacy report, activity & update history (with clear), per-VM agent token rotation and What's new button.
- `WhatsNewModal.tsx` + App: shown once when `lastSeenVersion` differs from the running version; saved on close; can be reopened from Settings or the palette.
- `DidYouKnow.tsx` tips in Apps and Packs empty states; `Packs.tsx` free-space/installed-pack recommendations and automatic Lite suggestion; `Learn.tsx` milestone strip from `learning_milestones`.
- Pack recommendation units fixed after E2E showed the first version compared GB with MB.

### Verified in the real debug app (fresh data dir, downloaded v0.5.0 Workbench base, WHPX, VNC)
- Shortcut overlay F1 opened 19 rows; Esc closed.
- Terminal: zoom 14 px changed 171x33 -> 159x31 and persisted; Light theme persisted; Copy all copied 134 chars including COPY_ALL_TOKEN_555 (native clipboard read verified); Paste inserted PASTE_TOKEN_888 into the shell; custom snippet "Marker test" showed its explanation and only ran after confirmation (SNIPPET_CONFIRMED_77 appeared in the shell after, not before).
- Ports: python http.server 8123 appeared as python3:8123; Forward & open added tcp 8123->8123 and Windows fetched the directory listing; ten presets shown.
- Home backup: `home-my-linux-pc-20261228-104300.tar.gz` (14,132 bytes) under AnyOS/Backups contains `./b2-home-marker.txt`.
- Compact: after writing and deleting 60 MB random data in the guest, disk overlay was 147,783,680 bytes; Compact disk reported "Reclaimed 133.1 MB - the disk is now 7.9 MB (was 140.9 MB)", qemu-img info kept `backing file: workbench-0.5.0.qcow2`, size 7.88 MiB, and the machine restarted to agent health OK (Debian 13, kernel 6.12.122+deb13-amd64).
- Cleanup: scan found exactly the three seeded items (old-unused.qcow2 3.0 MB, dummy-old.bin 2.0 MB, orphan-test 1.0 MB) and kept workbench-0.5.0.qcow2; Delete selected with native confirmation freed 6.0 MB and removed all three.
- Diagnostics: zip `anyos-diagnostics-20261228-104528.zip` contains summary.json, diagnostics.txt and logs/my-linux-pc-qemu-start.log; verified absent: agent token and guest password; preview listed every item; Copy report wrote the report to the clipboard.
- Privacy report showed "telemetry: none", "No analytics..." and local paths; history showed 10 events (cleanup.delete, agent.rotate, home.backup, terminal.open, vm.start, diagnostics.export).
- Config: exported JSON has settings with empty password and 1 machine config, no agent token; changing notify true/false restored exported false; setting gpu auto then import restored native with "Machines updated: My Linux PC" once stopped.
- Token rotation: old token -> HTTP 401, new token -> HTTP 200 on the agent /health endpoint; toast and audit entry recorded.
- What's new: after setting lastSeenVersion 0.5.0 and reloading, modal showed "What is new in AnyOS 0.5.1" with 7 items; Start exploring stored 0.5.1; reopening via event worked.
- Packs: once the MB/GB unit bug was fixed, Suggested badges appeared on Data & AI and Containers with "Fits comfortably on this machine"; empty search showed the Did you know tip. Learn milestones: 6 shown, 4 achieved (first machine, desktop explorer, shell starter, file bridge; pack and restore remain for the user).
- Checks: cargo fmt, clippy -D warnings, 65 tests, npm run build, catalog/secret/helper/YAML/JSON checks.

### Release v0.5.1
- Version 0.5.1 in package files, Cargo, tauri.conf, scripts and workflow defaults. Release details recorded in `docs/release.md`.

### v0.5.1 published

- Commit `0fedbf8` on `main` ("v0.5.1: terminal tools, shortcuts sheet, listening ports, home backup, disk compact, cleanup, diagnostics, config export, privacy report, audit history and token rotation"); CI run `52233996282` passed. The first release run `52230821384` built the Workbench image but failed in "Write updater manifest" because PowerShell read `$version:` as a scoped variable; fixed to `${version}` and the notes updated for v0.5.1 in commit `58c5f14`, tag `v0.5.1` moved to that commit.
- Release workflow run `52234006449` succeeded; release published at <https://github.com/geethudinoyt/AnyOS/releases/tag/v0.5.1> on 2026-12-28T06:07:25Z with 8 assets: `AnyOS_0.5.1_x64-setup.exe` 13,971,692 bytes (`59b9a2b59228742c582c5d75eb8da5f69c30e250684cf4dcc5f58d3343707620`), `AnyOS_0.5.1_x64_en-US.msi` 15,958,016 bytes (`1ccecfa45a096d6c5446b319969bbe26959c9ce73ba07efe96913a719592a82a`), `anyos-engine-0.5.1.zip` 88,318,756 bytes (`756909fdea79cf2dfb610b1ff4749a94a6ce24c19145dccf2254b222d185ff4f`), `anyos-workbench-0.5.1.qcow2` 1,975,946,752 bytes / 1.84 GiB (`df98689a62cbd9892e2370b2e6ac5f2fd1a21d61fbee50e27e4f6726dacf4ea2`), plus `.sig` files, `latest.json` and `bootstrap.json`.
- Public bootstrap/latest report 0.5.1 with matching component sizes/hashes and v0.5.1 notes; HEAD requests for setup.exe, MSI, engine zip and Workbench image return 200. Release body updated with v0.5.1 highlights.

## v0.6.0: machine insights, self-test & repairs, health badges and Safe mode (2026-12-29)

A third batch of 10 shipped items from the 150 roadmap (see `docs/ROADMAP.md`; now 10 shipped in v0.6.0, 15 in v0.5.1, 11 in v0.5.0, 5 earlier, 16 partial, 93 planned): items 79 (live CPU/RAM/disk/network graphs), 80 (guest process monitor), 87 (storage dashboard), 90 (virtual disk health check and repair), 94 (benchmark with tuning advice), 98 (per-check Fix / Re-run), 103 (end-to-end self-test), 104 (Safe mode), 105 (per-component repairs) and 108 (health badges and "Why is this slow?").

### Backend
- `src-tauri/src/insight.rs` (new): `vm_metrics` samples Windows host CPU/RAM (`GetSystemTimes`, `GlobalMemoryStatusEx`) and the emulator process CPU/working set (`OpenProcess`, `GetProcessTimes`, `K32GetProcessMemoryInfo`) plus the guest agent's `/metrics`; `list_guest_processes` / `kill_guest_process` (ps parsing, protected desktop daemons, audit `process.kill`); `storage_dashboard` (per-VM actual vs virtual size and backing from `qemu-img info --output=json`, images with current/referenced badges, caches, backups, host drive space); `disk_check` / `repair_disk` (`qemu-img check` parser for errors, leaked clusters and corruptions; `-r all` repair only while stopped and after confirmation; audit `disk.repair`); `vm_benchmark` (in-guest single-core / 8-worker integer loops and 192 MB dd write/read, 25 points each, rating and `benchmark_advice`; audit `vm.benchmark`). Unit tests for ps parsing, protected commands, qemu-img check parsing, info JSON, scoring and advice.
- `src-tauri/agent/anyos-agent.py` + `agent.rs`: agent VERSION "3" adds `GET /metrics` (CPU% from `/proc/stat` deltas, load, memory, swap, disk, network bytes, uptime); `GuestMetrics` + `metrics()`; `repair_agent(id)` reinstalls over SSH, restarts sync and waits for `/health`.
- `src-tauri/src/health.rs` (new): `list_vm_health` (startup notes, guest disk/memory/load, agent state; ok/warning/error/stopped) and `why_is_it_slow` (live metrics + acceleration, display path, vCPU/RAM versus host, guest CPU/memory/swap/disk, Windows pressure, findings with optional actions). Unit tests for healthy, low-disk/GL-fallback and software-emulation badges.
- `src-tauri/src/selftest.rs` (new): `run_self_test(id)` (engine, Workbench image, setup content, WHPX, Windows disk, machine disk and backing chain, display stream, guest agent, host↔guest shared-folder round-trip, Linux DNS/UDP network probe, TCP port forwards; pass/warn/fail/skip per step, saved to `selftest-last.json`, audit `selftest.run`); `repair_component(engine|workbench|agent|share)` and `repair_share` (recreate host folder, fix ownership/permissions in Linux, write a probe); `reinstall_component` uses the exclusive setup lock and is refused while a machine is running; audit `component.repair`.
- `src-tauri/src/doctor.rs`: new **Shared folders** check (host folder exists and is writable); `doctor_check_one(id)`; `doctor_fix(app, id)` for storage-write, engine, workbench, setup, machines and shares (audit `doctor.fix`). `bootstrap.rs`: `reset_component_marker`, `setup_busy`, `run_setup_exclusive` so repairs and first-run setup can never share the download folder.
- `src-tauri/src/store.rs` + `vm.rs`: `VmRecord.safe_mode`; `start_vm(..., safe_mode)` skips shared-folder sync and agent install, user port forwards, audio, audio/swap/checklist/starter threads, forces VNC, clears stale `startup-mode.txt` / `port-forwards.txt` at each launch, records every fallback note (newline-separated, no audio note in Safe mode) and logs "Started … in Safe mode"; stop clears the flag and skips `pull_share` for Safe-mode sessions.
- `src-tauri/src/lib.rs`: registers the three new modules and 14 new commands (`doctor_check_one`, `doctor_fix`, `vm_metrics`, `list_guest_processes`, `kill_guest_process`, `storage_dashboard`, `disk_check`, `repair_disk`, `vm_benchmark`, `list_vm_health`, `why_is_it_slow`, `run_self_test`, `repair_component`).

### Frontend
- `src/components/InsightModal.tsx` (new): per-machine "Machine insights" dialog with Performance (6 live sparkline cards, 1.5 s polling), Why is this slow? (findings + action buttons), Benchmark (score, four measurements, advice), Processes (table, inline confirm, Stop, Refresh), Storage & disk (host drive bar, machines, images, caches, disk check result, confirm-first Repair disk) and Self-test tabs.
- `src/components/SelfTestPanel.tsx` (new): self-test runner and four component-repair cards with two-step confirmation, shared by the insights dialog and Settings.
- `src/screens/Library.tsx`: health badge button on every running machine card (label + first reason, opens insights), Safe mode chip, a Safe mode button/confirm flow on stopped machines, and the insights tool button; health polled every 7 s.
- `src/screens/Display.tsx`: Safe mode pill in the desktop toolbar; role launcher hidden in Safe mode.
- `src/components/SelfCare.tsx`: Re-run and Fix buttons on every Self-check row, plus a new "End-to-end self-test & repairs" card with a machine selector.
- `src/lib/api.ts`, `src/types.ts`, `src/lib/store.ts`: new command bindings and types; `startVm(id, safeMode?)`; startup health self-heal is skipped in Safe mode; existing installations (engine + machines) no longer fall back to first-run setup on reload, and a Ready event no longer takes over an already-dismissed app.
- `src/components/WhatsNewModal.tsx`: v0.6.0 highlights; `src/App.tsx`, `src/screens/Settings.tsx`, `src/components/MaintenanceCenter.tsx`: version fallbacks 0.6.0; `src/styles/global.css`: styles for badges, insights, benchmark, process table, storage, disk, self-test and repair cards.

### Verified in the real debug app (fresh data dir, downloaded v0.5.1 content, WHPX, VNC, Xfce desktop)
- **Live metrics (79):** Performance tab showed Linux CPU 0.1% idle / 30.5% busy, memory 0.6 of 7.8 GB, 52.5 GB disk free, QEMU 0.78% idle rising to 245.7% (2.46 host cores, RSS ~1.4 GB) after a benchmark, and Windows CPU/RAM (32 threads). Guest agent `/metrics` returned swap 2 GB, network counters and uptime.
- **Processes (80):** Processes tab listed 40 rows (systemd, Xorg, xfdesktop, …). A `python3` busy loop started over SSH (PID 2417) appeared after Refresh, Stop → Confirm stop produced "Asked python3 (PID 2417) to stop." and the row disappeared; the guest confirmed no loop was left. PID 1 and Xorg (PID 883) were refused ("That process id cannot be stopped from AnyOS." / "Xorg (PID 883) is part of the Linux desktop or system services.").
- **Benchmark (94):** ran in 2.9 s: 83/100 Good (single 16.9M ops/s, 8 workers 107M ops/s, write 505 MB/s, read 9.2 GB/s), later runs 67–71 Good under host load; advice "Your machine is tuned well for this PC".
- **Storage dashboard (87):** host drive 519 GB used of 679 GB (160 GB free), AnyOS uses 2.3 GB; My Linux PC 48 MB on disk vs 64.0 GB virtual, shared folder, backing workbench-0.5.1.qcow2 present; image 1.8 GB current + used by My Linux PC; engine 446 MB, previous engine/downloads/backups 0 MB.
- **Disk check (90):** running machine: info "Stop the machine to run a full disk check. Usage figures are live."; stopped machine: "No errors were found — the virtual disk is healthy." (50.1 MB on disk, 64.0 GB virtual, backing present). Repair-disk command path not exercised on a deliberately corrupted disk (parser unit-tested).
- **Self-test (103):** running: pass, 10 passed / 1 skipped (no forward rules) — engine QEMU 11.2.0, Workbench 1.84 GB, content 0.5.1, WHPX, 160 GB free, disk readable, VNC stream reachable on 127.0.0.1:5910, agent 1–2 ms, shared-folder round-trip 3.8–4.5 s, network DNS probe OK; stopped: 6 passed / 5 skipped; Safe mode: 9 passed / 2 skipped (share round-trip, port forwards).
- **Fix / Re-run (98):** renamed `C:\Users\asus\AnyOS\My-Linux-PC` away; Re-run Shared folders showed "1 shared folder(s) need a fix: My Linux PC: shared folder has not been created yet…" with a Fix button; Fix recreated the folder, repaired permissions inside Linux and the row returned to "1 shared folder(s) exist and are writable from Windows." Doctor score returned to 100.
- **Component repairs (105):** Repair shared folders → "Shared folder repaired for My Linux PC — Windows and Linux can both write to it now."; Repair guest agent → "Guest agent reinstalled on My Linux PC and answering again. Shared-folder sync restarted." (each followed by a passing self-test); Repair engine while running refused ("Stop My Linux PC first — the engine files are in use…"); Repair engine while stopped took 16.1 s → "AnyOS Engine was downloaded, verified and reinstalled (version 0.5.1)."; Repair Workbench while stopped took 90.2 s → "AnyOS Workbench was downloaded, verified and reinstalled (version 0.5.1)." and the existing machine booted from the reinstalled base with SSH up and agent health OK.
- **Robustness found and fixed during verification:** a window reload while Workbench repair had reset the content marker dropped the app into first-run setup and started a second setup run on the same download folder (chunk error). Fixes: repairs take the exclusive setup lock (`run_setup_exclusive`, `setup_busy`), and an existing installation (engine + machines) opens the Library instead of SetupScreen on reload (`store.ts init`, `App.tsx`). Re-verified: with the Workbench marker missing, the app opened Library, doctor showed "Setup content" error (score 89, repairable), and the repeated Workbench repair resumed from the existing chunks and finished in 90.2 s.
- **Safe mode (104):** from the card confirm → started with `safe_mode=true`, `use_gl=false`, a "Safe mode" pill in the desktop toolbar, no startup notes; configured forward 8123→18123 was not listening; a host probe file did not appear in Linux after 7 s; agent answered from the previous boot (agent install skipped, not removed), health badge Healthy + safe_mode; self-test skipped share round-trip and port forwards. After stop (`safe_mode=false`) and a normal start, the forward listened again and folder sync worked (probe file synced within seconds of agent install).
- **Health badges and Why is this slow? (108):** Library badge showed "Needs attention · Guest agent is not answering yet" during boot, then "Healthy"; "Check for bottlenecks" returned "Looks healthy" with acceleration, display, vCPU/RAM, CPU, memory and disk findings; under a real memory-pressure test (guest hog, 7% memory free) it reported "Some slowdowns found — Main finding: Linux is almost out of memory (7% free)." with a Tune action and the card badge turned Needs attention (reason "Linux is low on memory (7% free)"), then recovered to Healthy.
- **What's new:** on upgrade from the stored 0.5.1 version the "What is new in AnyOS 0.6.0" dialog appeared once with the six v0.6.0 highlights and closed with "Start exploring" (screenshot `docs/media/v06-whats-new.png`).
- **Checks:** `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` (75 passed), `npm run build` (tsc + Vite), `python -m py_compile` for the guest agent and PTY bridge, and a live `metrics()` call of the agent module under Python.
- **Screenshots:** `docs/media/v06-machine-insights.png`, `v06-insights-processes.png`, `v06-insights-storage.png`, `v06-insights-selftest.png`, `v06-selfcare-fix.png`, `v06-repair-components.png`, `v06-library-health.png`, `v06-safe-mode.png`, `v06-whats-new.png`.

### Release v0.6.0
- Version 0.6.0 in `package.json`, `package-lock.json`, `src-tauri/Cargo.toml`, `Cargo.lock`, `src-tauri/tauri.conf.json`, frontend fallbacks, scripts and release workflow defaults; updater notes in `release.yml` and What's-new highlights updated for 0.6.0.

### v0.6.0 published

- Commit `304767e` on `main` ("v0.6.0: machine insights, self-test and repairs, health badges and Safe mode"); annotated tag `v0.6.0`. CI run `52360409679` passed (Web build, Catalog/agent/secret checks, Rust tests and lints). Release workflow run `52360428401` succeeded: Workbench image job 7m36s, installer and content job 13m21s.
- Release published at <https://github.com/geethudinoyt/AnyOS/releases/tag/v0.6.0> on 2026-12-28T19:03:21Z with 8 assets: `AnyOS_0.6.0_x64-setup.exe` 14,053,477 bytes (`6aa3733c9490f92c7a4ab76557bf9108a2d3cc7c64aeaab6323f58a03e420d7b`), `AnyOS_0.6.0_x64_en-US.msi` 16,068,608 bytes (`83755970197149cd5776973b704e6218cc552250b84077b466c1c1a92cf3fdce`), `anyos-engine-0.6.0.zip` 88,318,756 bytes (`0c185c07ba23fdbd40941315ed39c24663278dd452388d89466841e4f3bc34e4`), `anyos-workbench-0.6.0.qcow2` 1,976,520,704 bytes / 1.84 GiB (`08e8dad71223368741d8be0237ba393318a1149b471ccbaf3432f7d76b9ba1a7`), plus `.sig` files, `latest.json` (1,875 bytes) and `bootstrap.json` (1,182 bytes).
- Public `/releases/latest/download/bootstrap.json` and `latest.json` return 200 and report version 0.6.0; component sizes/hashes match the bootstrap manifest (`engine` sha256 `0c185c07…`, `workbench` sha256 `08e8dad7…`); HEAD requests for setup.exe, MSI, engine zip, Workbench qcow2, bootstrap.json and latest.json all return 200 with matching lengths. The release body was updated with the v0.6.0 highlights and the draft was published.
- Remaining honest notes: the local debug app verified the code with the v0.5.1 Workbench content and the v3 guest agent installed at start-up (the same agent source shipped in the v0.6.0 Workbench image); the v0.6.0 assets were built and published by CI and verified through public manifests and asset HEAD requests; the v0.6.0 Workbench qcow2 itself was not booted locally.

## v0.8.0: files, sharing & privacy (2026-12-29)

A fifth batch of 13 shipped items from the 150 roadmap (see `docs/ROADMAP.md`; now 13 shipped in v0.8.0, 11 in v0.7.0, 10 in v0.6.0, 15 in v0.5.1, 11 in v0.5.0, 5 earlier, 13 partial, 72 planned): items 53 and 111 (per-VM offline practice network kill switch), 62 (built-in file browser), 63 (shared-folder sync controls), 64 (sync activity log), 67 ("Send to PC" Thunar action), 70 and 118 (clipboard history, auto-clear timer and never-remember-secrets rule), 74 (shared-folder health check and repair), 75 (move files to another machine), 112 (ephemeral machines), 120 (secure wipe on delete) and 125 (secret warnings on backups and config export).

### Backend
- `src-tauri/src/store.rs`: `VmRecord` new fields `offline`, `ephemeral`, `sync_paused`, `sync_interval_secs` (default 3, clamped 2-60) and `sync_excludes`; defaults added in `vm.rs` create and `backups.rs` restore.
- `src-tauri/src/agent.rs`: `sync_loop` re-reads the record every tick (pause, interval, excludes), `wait_for_next` wakes early on a nudge, `excluded_by` matches whole path components case-insensitively, sync events appended to `sync-log.jsonl` (newest 200: time, sent, received, deleted, conflicts, bytes, errors, duration), `sync_activity(id, limit)` and `sync_now(id)` (refuses when stopped or paused), `local_manifest` accepts extra excludes, unit test for excludes.
- `src-tauri/src/fileshare.rs` (new): SSH-based Python programs (base64-encoded, stdin for uploads, `ANYOS_OK`/`ANYOS_ERR` protocol) for `guest_list_dir`, `guest_read_file` (≤64 KB preview, binary detection), `guest_mkdir`, `guest_rename`, `guest_delete`, `guest_upload_file` (≤256 MB), `guest_download_file` (≤256 MB) with writes confined to the Linux home folder; `install_guest_extras` installs `/usr/local/bin/anyos-send-to-pc` and an idempotent "Send to PC (AnyOS)" Thunar `uca.xml` action at boot; `apply_offline_policy`/`apply_offline_policy_retry` manage the `inet anyos_offline` nftables output-drop table (loopback, established/related, `tcp sport 22` and IPv6 neighbour discovery allowed; finds nft in `/usr/sbin`); `list_share_files`, `transfer_share_files` (validated paths, ≤50 files, ≤512 MB each, `from-<slug>/` destination, nudges target sync, audit `share.transfer`); `share_health` (Windows folder exists/writable, file count, and while running SSH + guest helper port + guest `~/AnyOS` write probe, last sync time) and `repair_share_folder`; unit tests for share path validation, slug and size formatting.
- `src-tauri/src/vm.rs`: `reset_overlay` + `reset_vm_now` + `set_vm_ephemeral` (fresh qcow2 overlay from the base image, clears `sync-state.json` so kept shared files are pushed back); ephemeral reset on stop in `stop_vm_inner` with `vm.ephemeral_reset` audit; `set_vm_offline` (live firewall toggle on a running machine, saved for the next start, audit `vm.offline`); `set_sync_controls` (clamps interval, sanitises up to 20 exclude names); `delete_vm(id, shred)` with `shred_file` (pseudo-random overwrite + flush of every `.qcow2`/`.img` before removal) and secure-wipe audit; boot thread runs `install_guest_extras` + `apply_offline_policy_retry`; unit test `shred_overwrites_a_file_before_removal`.
- `src-tauri/src/clipboard.rs`: local clipboard history (`clipboard-history.json`, max 30) recorded by `clipboard_write_text`/`clipboard_read_text`; `looks_secret` heuristic (password/token/key/bearer/private-key markers, `ghp_`/`gho_`/`xoxb-`, long mixed-class tokens, 32+ hex keys); `prune_history` respects `clipboard_clear_minutes` (0 = keep); `clipboard_history()` and `clipboard_clear_history()` commands; unit tests for secret detection and pruning.
- `src-tauri/src/settings.rs`: `clipboard_clear_minutes` (default 5, max 1440).
- `src-tauri/src/lib.rs`: `mod fileshare`; registers `clipboard_history`, `clipboard_clear_history`, all `fileshare` commands, `sync_activity`, `sync_now`, `set_vm_offline`, `set_vm_ephemeral`, `reset_vm_now`, `set_sync_controls`.

### Frontend
- `InsightModal.tsx`: two new tabs **Files** and **Sharing** (order: Performance, Processes, Files, Sharing, Storage & disk, Self-test); `InsightTab` type extended.
- `FilesTab.tsx` (new): path bar with up/refresh, New folder, Upload (native dialog), list with size/date, text preview panel, Download, Rename, confirm-first Delete, notes on limits and binary/truncated previews.
- `SharingTab.tsx` (new): shared-folder health card with pills and Repair folder; sync controls (Pause/Resume, interval picker, skip names editor, Sync now); sync activity list; Send files to another machine (checkbox file list, target picker, status).
- `TuneModal.tsx`: "Practice & privacy" section with Offline practice machine and Ephemeral machine checkboxes (Reset disk now with inline confirm when stopped); saves via `set_vm_offline`/`set_vm_ephemeral`; live toast when offline changes on a running machine.
- `Library.tsx`: Offline, Ephemeral and Sync paused chips on machine cards; delete confirm now includes a "Securely erase the disk (overwrites data first)" checkbox and "Erase & delete" button.
- `ClipboardHistoryCard.tsx` (new) + `Settings.tsx`: "Clipboard & privacy" section with Forget-copied-text-after select, never-remember rule note, entries with age, copy-back and confirm-first Clear history; Settings version fallback 0.8.0.
- `BackupsModal.tsx` + `MaintenanceCenter.tsx`: amber `.secret-warning` notes (unencrypted backups / home archive; config export cleaned, disks not exported).
- `lib/api.ts`, `types.ts`, `lib/store.ts`: new commands/types (`deleteVm(id, shred)`); `styles/global.css`: v0.8.0 styles for chips, file browser, sharing, clipboard card, warnings.

### Verified in the real debug app (fresh data dir, downloaded v0.7.0 Workbench, WHPX, running VM)
- **Offline practice (53, 111):** `set_vm_offline(true)` returned in 0.1 s and installed the nftables `anyos_offline` table (`policy drop`, `oif "lo" accept`, `ct state established,related accept`, `tcp sport 22 accept`, ICMPv6 ND); guest TCP to `1.1.1.1:443` timed out and `10.0.2.2:80` timed out while SSH (`id -un` → anyos) and guest→host sync of `~/AnyOS/offline-from-linux.txt` still worked; toggle off in 0.2 s removed the table and `1.1.1.1:443` connected again; restarting with `offline=true` re-applied the table at boot; UI Tune checkbox uncheck + Save showed the live toast and saved `offline=false`; Library chip rendered. Fixed during verification: nft lives in `/usr/sbin` (found explicitly) and the SSH session that enables the table was cut off by conntrack until `tcp sport 22 accept` was added.
- **Files browser (62):** backend and UI verified live (list, mkdir, upload, preview, rename, download byte-identical, binary detection, 64 KB truncation, delete, path-confinement rejections, errors); UI browsed `/home/anyos/AnyOS` and previewed `kept-file.txt`.
- **Sync controls (63):** excluding `skipme` kept `skipme/ignored.txt` off Linux; pause stopped delivery and `sync_now` returned "Folder sync is paused for this machine. Resume it first."; resume with interval 2 delivered `while-paused.txt`; interval 999 → 60; excludes `["a/b", "../x", "okname", "OkName", ""]` → `["okname"]`; UI Resume sync and Sync now toasts confirmed.
- **Activity log (64):** `sync_activity` returned events for host→guest (sent 1, 11-18 B), guest→host (received 1, 17-18 B) with duration ms; UI listed 9 events newest-first.
- **Share health (74):** `share_health` returned ok with Folder exists / Windows writable / SSH / Linux ~/AnyOS / Guest helper pills, 4 files 70 B, last sync time, and "Sync paused" while paused; Sharing tab rendered the summary and pills.
- **Transfer (75):** created second Workbench VM "Test Box" (2 vCPU, 4 GB, 40 GB); `transfer_share_files` sent 4 files (70 B) into `Test Box\from-my-linux-pc\`; after booting Test Box, `~/AnyOS/from-my-linux-pc` contained all four files with identical contents and target health reported 4 files / 70 B; bad path, same-machine and empty selections rejected.
- **Send to PC (67):** helper and `uca.xml` (515 bytes, "Send to PC (AnyOS)", `/usr/local/bin/anyos-send-to-pc %F`) present after boot; running the helper on `/tmp/send-test.txt` printed `ANYOS_SEND_TO_PC ok=1 fail=0` and the file appeared in `~/AnyOS/From Linux` and synced to the Windows share (`From Linux\send-test.txt`). Honest note: the Thunar context menu itself was not clicked.
- **Clipboard history (70, 118):** plain note and URL stored, `password=hunter2` and a `ghp_…` token skipped, duplicate re-written moved to top, `clipboard_read_text` stored, clear emptied history; UI card listed 3 entries with ages, copy-back put entry 1 on the clipboard, Clear history → confirm emptied UI and `clipboard-history.json`; timer 5 → 15 saved (`clipboard_clear_minutes=15`) with toast and restored to 5; unit tests 3 passed in `clipboard.rs`.
- **Ephemeral (112):** first run showed a pre-fix bug (fresh overlay deleted host shared files because the old sync baseline was kept); fixed by removing `sync-state.json` in `reset_overlay`. Re-verified: marker file erased, host files kept and re-synced into `~/AnyOS` + `~/AnyOS/sub` after fresh boot, disk 197,632 B before boot → ~70 MB after, `vm.ephemeral_reset` audit entries, Tune checkbox and Ephemeral chip verified.
- **Secure delete (120):** "Shred Me" (40 GB overlay) deleted from the UI with the checkbox ticked in 2.8 s → audit "Deleted Shred Me with a secure wipe (disk overwritten first)"; earlier direct `delete_vm(shred=true)` of 71 MB Test Box took 2.7 s; unit test proves the file bytes are overwritten.
- **Secret warnings (125):** Backups dialog showed 2 `.secret-warning` notes and Maintenance Center 1; `config-export.json` contained `guest_password: ""`, no agent token, no key material, machine keys limited to resources/display/ports/profile.
- **Checks:** `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` (92 passed), `npm run build` (tsc + Vite).
- **Screenshots:** `docs/media/v08-library-chips.png`, `v08-tune-privacy.png`, `v08-insight-files.png`, `v08-insight-sharing.png`, `v08-insight-sharing-activity.png`, `v08-settings-clipboard.png`, `v08-backups-secret-warning.png`, `v08-settings-secret-warning.png`.

### Honest notes
- Offline mode is an in-guest nftables firewall (Workbench includes nftables); it blocks guest-originated IPv4/IPv6 traffic except loopback, established/related flows, SSH replies and IPv6 neighbour discovery. Guests without nftables get a plain error.
- The Send to PC Thunar action was verified by running the installed helper and checking `uca.xml`; the Xfce right-click menu was not exercised.
- Secure erase is a single overwrite pass on the host-side `.qcow2` files; SSD wear-levelling and host filesystem journaling are outside AnyOS's control.
- The sync activity log stores per-tick counts/sizes/durations (not per-file history); Sync now is the retry action.
- File browser upload/download is capped at 256 MB per file; previews show the first 64 KB.

### Release v0.8.0
- Version 0.8.0 in `package.json`, `package-lock.json`, `src-tauri/Cargo.toml`, `Cargo.lock`, `src-tauri/tauri.conf.json`, frontend fallbacks, scripts and release workflow defaults; updater notes in `release.yml` and What's-new highlights updated for 0.8.0.

### v0.8.0 published

- Commit `ba92f6e` on `main` ("v0.8.0: files, sharing & privacy - offline practice kill switch, VM file browser, sync controls/activity/health, Send to PC, clipboard history with secret rule, ephemeral reset, secure wipe delete, secret warnings"); annotated tag `v0.8.0`. CI run `52447507719` passed (Web build, Catalog/agent/secret checks, Rust tests and lints). Release workflow run `52447519663` succeeded: Workbench image job 9m09s, installer and content job 13m16s.
- Release published at <https://github.com/geethudinoyt/AnyOS/releases/tag/v0.8.0> on 2026-12-29T04:41:25Z with 8 assets: `AnyOS_0.8.0_x64-setup.exe` 14,143,940 bytes (`7ff90038824713e9b8bb715aa82f4e1ba39f402c5b059aa8cbfade4dca5e4d3a`), `AnyOS_0.8.0_x64_en-US.msi` 16,191,488 bytes (`b006e09be66fbb794d22cdbbeb5d8c9c1c362ad53646f1d563571c156d696d54`), `anyos-engine-0.8.0.zip` 88,318,756 bytes (`88a6cc3fc13cf7278cba33933e3d2a9d13c413d0ef528a2d680ca5ba4782d28b`), `anyos-workbench-0.8.0.qcow2` 1,977,318,912 bytes / 1.84 GiB (`27f911b915615d22ca33402a9498901e70d3d384436c2d4dcd3aeff5085a4863`), plus `.sig` files (432 bytes each), `latest.json` (1,974 bytes) and `bootstrap.json` (1,182 bytes).
- Public `/releases/latest/download/bootstrap.json` and `latest.json` return 200 and report version 0.8.0 with the new notes and `pub_date` 2026-12-29T04:38:16Z; component sizes/hashes match the bootstrap manifest; HEAD requests for setup.exe, MSI, both `.sig` files, engine zip, Workbench qcow2, bootstrap.json and latest.json all return 200 with matching lengths. The release body was updated with the v0.8.0 highlights and the draft was published.
- Remaining honest notes: the local debug app verified the code with the v0.7.0 Workbench content and the v3 guest agent installed at start-up; the v0.8.0 assets were built and published by CI and verified through public manifests, asset digests and HEAD requests; the v0.8.0 Workbench qcow2 itself was not booted locally.

## v0.7.0: graphics, power & responsiveness (2026-12-29)

A fourth batch of 11 shipped items from the 150 roadmap (see `docs/ROADMAP.md`; now 11 shipped in v0.7.0, 10 in v0.6.0, 15 in v0.5.1, 11 in v0.5.0, 5 earlier, 13 partial, 85 planned): items 48 (guest volume/mute control), 51 (remembered window size and position), 76 (native GPU/3D presenter made reliable), 77 (GPU compatibility check with per-app guidance), 78 (performance modes Low/Balanced/High), 82 (automatic idle suspend/resume), 83 (power-aware pause on battery / resume on AC), 85 (background preload of Workbench), 89 (restore-point retention policy), 93 (host CPU load guard) and 95 (quiet mode).

### Backend
- `src-tauri/src/power.rs` (new): `power_status` (Win32 `GetSystemPowerStatus`: AC/battery, percent, charging, Battery Saver; debug builds honour `ANYOS_FAKE_POWER` and `fake-power.txt` in the data folder for verification); the background power watcher (`spawn_watcher`, every 2.5 s): idle away tracking via `qemu::foreground_is_self`, pause/resume with `suspend_reason` "idle"/"battery", priority control for quiet mode, Battery Saver and the host-load guard (`LoadTracker` with 5-sample hysteresis at 85 % / 65 %), events `anyos://power`, `anyos://power-event`, `anyos://host-load`; `apply_guest_perf` toggles Xfce compositing through the session's own D-Bus address; `guest_audio_status` and `set_guest_audio` drive PulseAudio over SSH (`parse_audio_output`). Pure decision helpers and unit tests for idle/battery/priority/audio parsing.
- `src-tauri/src/qemu.rs`: `PriorityClass`, `set_process_priority`, `process_priority`, `foreground_is_self` (treats minimised/invisible windows as away), `perf_preset_for`/`perf_preset` command, GL window fixes: `win32::find` always prefers the exact `QEMU (<name>-0)` window even when hidden, `hide_helper_windows`, `gl_fit` command (re-asserts the GL window rect), unit tests for presets.
- `src-tauri/src/vm.rs`: `start_vm` reads `perf_mode` (High + Auto display mode tries Hardware 3D; guest compositing applied in the start thread; quiet/Battery Saver engines start at below-normal priority; GL helper windows hidden on GL start; SDL runs with `SDL_WINDOWS_DPI_AWARENESS=permonitorv2` and `SDL_WINDOWS_DPI_SCALING=0`); `suspend_with_reason`/`resume_auto_suspended`; stop clears `suspend_reason`; `update_vm_resources(..., perf_mode)`; new records default to balanced.
- `src-tauri/src/display.rs`: `fit_mode_for` caps the auto-fit pixel budget to 1280x800 in Low mode; `fit_guest_display` uses the machine's mode.
- `src-tauri/src/insight.rs`: `host_cpu_percent()` shared with the power watcher.
- `src-tauri/src/gpu.rs`: `guidance_for` + `gpu_app_guidance` command (six app rows from detected GPU, VRAM, CUDA and host threads), unit tests for RTX-like, small-VRAM and no-GPU cases.
- `src-tauri/src/safety.rs`: `tags_to_prune`/`prune_restore_points` retention on `create_restore_point` (`restore.prune` audit), unit test.
- `src-tauri/src/settings.rs`: `auto_suspend_idle` (true), `idle_suspend_minutes` (10, 1-120), `keep_running_while_away` (false), `pause_on_battery` (false), `host_load_guard` (true), `quiet_mode` (false), `preload_workbench` (false), `restore_points_keep` (0, max 50).
- `src-tauri/src/store.rs`: `VmRecord.perf_mode`, `VmRecord.suspend_reason`, `normalized_perf_mode`.
- `src-tauri/src/lib.rs`: `mod power`, spawns the power watcher at launch, registers `power_status`, `guest_audio_status`, `set_guest_audio`, `perf_preset`, `gpu_app_guidance`, `gl_fit`.
- `src-tauri/capabilities/default.json`: window permissions for set-size/set-position/inner-size/outer-position/scale-factor/current-monitor (needed by the window-bounds restore).

### Frontend
- `TuneModal.tsx`: Performance mode picker (Low/Balanced/High) with presets from `perf_preset`, updated Display & 3D Auto wording (follows performance mode), saves `perf_mode`.
- `Gpu.tsx`: "What can this PC run?" guidance card (verdict chips, where to run, detail, numbered steps).
- `Settings.tsx`: new "Power & performance" section (live power source pill, away pause + timeout + keep-running, pause on battery, quiet mode, host-load guard, preload Workbench, restore points to keep).
- `Display.tsx`: Machine sound popover (mute toggle, volume slider with debounce, unavailable note), GL window geometry re-assertion every 600 ms via `gl_fit`.
- `lib/windowBounds.ts` (new) + `App.tsx`: remember/restore window size and position, clamped to the current monitor; optional Workbench preload at launch; toasts for power-watcher events.
- `BackupsModal.tsx`: retention note when a keep-newest-N policy is active.
- `lib/api.ts`, `types.ts`: new commands and types; `lib/store.ts` listens for power/host-load events.
- `WhatsNewModal.tsx`: v0.7.0 highlights; version fallbacks 0.7.0; `global.css`: guidance cards, audio popover, settings select styles.

### Verified in the real debug app (fresh data dir, downloaded v0.5.1 content, WHPX, Xfce desktop, RTX 4060 Laptop GPU)
- **Performance modes (78):** Low preset 3 GB / 2 vCPU saved from Tune; Low start used VNC, guest compositing false (xfwm4 `use_compositing`), 1900x1080 auto-fit capped to 1336x760 (desktop at 1272x800). High preset 12 GB / 8 vCPU; High start selected Hardware 3D (`use_gl=true`, no fallback), guest compositing true, fit 1896x1080. Balanced preset 8 GB / 8 vCPU; VNC, compositing false, fit 1896x1080.
- **Hardware 3D (76):** after fixing window selection, DPI scaling and geometry re-assertion, the first-open role dialog flow was retested: the exact `QEMU (My Linux PC-0)` window is embedded (the `-1` text console stays hidden), the desktop fills the full 2560x1535 display area at 1704x1016, geometry is kept through a modeset to 1280x800 (gl_fit re-asserts within 600 ms), two Win+D focus-away/back cycles, and the display keeps repainting (a magenta Tk window launched in the guest was captured with 11,620 matching sample pixels). Clean screenshot `docs/media/v07-hardware3d-high-mode.png`.
- **GPU guidance (77):** `gpu_app_guidance` on the real RTX 4060 Laptop GPU (8188 MB, CUDA 13.5, 32 threads): cuda-ml great, blender good, cad good, gaming not-recommended (Windows), video good, everyday great; six cards rendered on the GPU & CUDA page.
- **Idle suspend/resume (82):** with 1-minute timeout, minimising AnyOS paused the machine with reason `idle`; bringing AnyOS back to the foreground (foreground had moved to another app, so the watcher correctly kept it paused until AnyOS really returned) resumed it, cleared the reason and agent health answered OK; Keep running while I'm away kept it running for 80 s away; a manual `suspend_vm` pause stayed paused while AnyOS was in front.
- **Battery (83):** `fake-power.txt` = `battery` ? paused in 2.0 s with reason `battery` and toast "Paused My Linux PC ? this PC is running on battery power"; `ac` ? resumed in 2.0 s with toast "Charger connected ? My Linux PC is running again", agent OK; `pause_on_battery=false` ? not paused on fake battery. Real Win32 status read `on_ac=true, has_battery=true, percent=100`.
- **Quiet mode (95):** `quiet_mode=true` ? QEMU priority below-normal after 0.8 s, false ? above-normal after 2.4 s; fake `saver` (AC online, Battery Saver on) ? below-normal after 2.4 s with the machine not paused; removing it restored above-normal.
- **Host-load guard (93):** a deliberate 27-worker Python CPU hog drove host CPU to ~86 %; priority lowered to below-normal after 14.4 s with toast "Windows is busy (86% CPU) ? Linux machines were lowered in priority so Windows stays responsive", restored to above-normal 12 s after the hog ended with toast "Windows load is back to normal ? Linux machine priority restored"; the machine stayed running and healthy.
- **Preload (85):** with `preload_workbench=true` and the machine stopped, relaunching started Workbench with no click and Open attached to the already-running desktop in 0.6 s (Live pill; guest SSH ready). Switch reset to off afterwards.
- **Audio (48):** `guest_audio_status` 75 % unmuted; set 40 %, mute, unmute; UI popover showed "Sound on ? 40%", Muted after the mute button, slider to 60 % reflected by the backend; restored 75 %; popover closes with its button.
- **Window bounds (51):** moving the window to 1500x900 at (160,110) stored `{"w":985,"h":591,"x":107,"y":73}` in `anyos.window.bounds`; after a real relaunch the window reopened at (161,110,1500,900); storing (5000,4000) and reloading clamped it to (2260,1420) so 200x120 CSS pixels stay reachable; storing (120,80) reopened at (180,120). Capability permissions added.
- **Retention (89):** `restore_points_keep=2`, cleared old points, created first/second/third/fourth ? lists of 2 newest each time, on-disk `qemu-img snapshot -l` showed 2 snapshots, two `restore.prune` audit entries ("Retention removed 1 older restore point(s) on My Linux PC (keeping the newest 2)"), Backups dialog showed the retention note; policy reset to keep-all.
- **Checks:** `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` (84 passed), `npm run build` (tsc + Vite), catalog validation, secret scan, agent + PTY bridge `py_compile`, workflow YAML parse.
- **Screenshots:** `docs/media/v07-gpu-guidance.png`, `v07-tune-performance-modes.png`, `v07-hardware3d-high-mode.png`, `v07-audio-volume-mute.png`, `v07-settings-power.png`, `v07-backups-retention.png`.

### Honest notes
- Battery transitions were verified with the debug-only fake power source (the test laptop was plugged in) plus the real Windows power status; the watcher logic is unit-tested and the AC path ran against real hardware status.
- Hardware 3D was verified on this RTX 4060 Laptop host; other GPUs may still fall back to VNC, which is automatic and recorded in `gpu_note`. Hardware 3D (GL) has no VNC clipboard paste; the VNC presenter stays the default.
- High performance mode follows the live Windows display arrangement for choosing Hardware 3D when Display & 3D is Auto; Low and Balanced always use VNC.

### Release v0.7.0
- Version 0.7.0 in `package.json`, `package-lock.json`, `src-tauri/Cargo.toml`, `Cargo.lock`, `src-tauri/tauri.conf.json`, frontend fallbacks, scripts and release workflow defaults; updater notes in `release.yml` and What's-new highlights updated for 0.7.0.

### v0.7.0 published

- Commit `0395150` on `main` ("v0.7.0: graphics, power & responsiveness ? performance modes, reliable Hardware 3D, GPU guidance, idle/battery pausing, quiet mode, load guard, preload, audio, window memory, retention"); annotated tag `v0.7.0`. CI run `52387454062` passed (Web build, Catalog/agent/secret checks, Rust tests and lints). Release workflow run `52387478116` succeeded: Workbench image job 7m43s, installer and content job 11m39s.
- Release published at <https://github.com/geethudinoyt/AnyOS/releases/tag/v0.7.0> on 2026-12-28T21:38:00Z with 8 assets: `AnyOS_0.7.0_x64-setup.exe` 14,078,650 bytes (`017274396c8c1e1aa487d4ce8c71bdb3a9009615a1cc0d4472b6959759d462b5`), `AnyOS_0.7.0_x64_en-US.msi` 16,105,472 bytes (`5b1d04dbd6d57efc3f2f7479b2f136e19fad4f9e35c1e8c56b79b870075cc747`), `anyos-engine-0.7.0.zip` 88,318,756 bytes (`af6f14b2dfc8d160466e1efc801778a104eed9b8a913fbe7b8a14d4470bc37d0`), `anyos-workbench-0.7.0.qcow2` 1,979,932,160 bytes / 1.84 GiB (`3005003beae908bb233b863a2e8e36eb4686c5a48655036e23a4cb266c87eef4`), plus `.sig` files, `latest.json` (1,891 bytes) and `bootstrap.json` (1,182 bytes).
- Public `/releases/latest/download/bootstrap.json` and `latest.json` return 200 and report version 0.7.0 with the new notes; component sizes/hashes match the bootstrap manifest; HEAD requests for setup.exe, MSI, engine zip, Workbench qcow2, bootstrap.json and latest.json all return 200 with matching lengths. The release body was updated with the v0.7.0 highlights and the draft was published.
- Remaining honest notes: the local debug app verified the code with the v0.5.1 Workbench content and the embedded v3 guest agent; the v0.7.0 assets were built and published by CI and verified through public manifests and asset HEAD requests; the v0.7.0 Workbench qcow2 itself was not booted locally.

## v0.9.0: Library-first setup, AnyOS Build, security and polish (2027-01-01)

Version 0.9.0 is the current source release on `main` (not yet tagged/published on GitHub; v0.8.0 remains the last published tag). It rolls up three rounds on top of v0.8.0:

- **Library-first onboarding and AnyOS Build** (commits `2b005cb`, `c6f5382`): setup installs only the 84 MB engine and hands off to the Library picker (10 options, Workbench explicit with inline download progress); `anyos-build` CLI and MCP server run a headless Linux builder with Rust/Node/Go/Python auto recipes, custom `anyos.build.yaml`, `connect --write` for OpenCode, Google Antigravity, Gemini CLI, Claude Code/Desktop, Cursor, VS Code, Windsurf, Codex and generic clients, plus `install` and `doctor`.
- **Security and bug hunt** (`5abeed6`): zip 2.6.1 -> 9.9.0 (GHSA-m665-v7pm-7grj, GHSA-q7v9-x93c-xqv3, GHSA-8hxf-qr8p-62x4), serde_json 1.0.157, serde 1.0.230, zbus 5.19.3, zvariant 5.15.2, field-offset 0.3.8; serde_yaml -> serde-saphyr 3.2.0; rust-version 1.94; Windows QEMU pipe-inheritance hang fixed with `CreateProcessW` `bInheritHandles = FALSE`; BSD/sidecar/versioned checksum fallback; strict YAML recipes; atomic agent config writes with unique backups; doctor blockers vs warnings; picker stale-event/double-click fixes; MCP protocol negotiation.
- **Polish round (this commit):** React 19.3.1, Vite 8.4.6 (Rolldown/Oxc), TypeScript 7.1.2, @vitejs/plugin-react 6.4.0, framer-motion 15.1.0, lucide-react 1.98.0, Tauri CLI 2.13.1, zustand 5.1.1; lazy screens/terminal/display/dialogs cut initial JS from 1,164.89 kB (324.53 kB gzip) to 278.86 kB (86.61 kB gzip); Settings account form (no password warning), Escape closes every dialog, command palette combobox ARIA + focus restore, renderer ErrorBoundary crash guard, dark `color-scheme`; internal single-instance guard replaces tauri-plugin-single-instance (zbus chain gone), chrono replaced by time 0.3 and fatfs default chrono feature disabled; cargo audit 0 vulnerabilities and 0 unignored warnings (`.cargo/audit.toml` documents the unactivated optional serde_with chrono entry). Version 0.9.0 in package.json, package-lock.json, Cargo.toml, Cargo.lock, tauri.conf.json, in-app fallbacks and release workflow defaults.

**Verification:** 116 Rust tests pass (+1 ignored live vendor-checksum test, passes with `--ignored`), clippy `-D warnings`, fmt check, npm ci/build, npm audit 0, cargo audit 0, catalog validation, guest helper py_compile, secret scan (374 files). Playwright over WebView2 CDP checked all main screens at 1708x1068 and 900x560, all dialogs open/Escape-close, command palette focus restore, live ErrorBoundary, VM Start -> noVNC display -> role picker Escape -> xterm terminal -> Stop, second-instance exit 0 in 0.6 s with one process left, and release app launch showing "What is new in AnyOS 0.9.0" and Settings "AnyOS 0.9.0" with zero console warnings/errors. Installed release helper `doctor` ready and piped `build --json` returned 0 in 16.6 s with `anyos-hello`.

**Local unsigned release artifacts:** `AnyOS_0.9.0_x64-setup.exe` 15,080,204 bytes (`24e83db47569cdebbd7760f45ac86ec772beae5802d997e175754b2de232dba9`), `AnyOS_0.9.0_x64_en-US.msi` 17,489,920 bytes (`aaaff105bc90f2ea8b179cfb63bf42a93c06b5072e4f33a1dc3a7e3e86a96976`), `anyos-build.exe` 2,143,744 bytes (`2b9bd601a9267c91c2bcef38a5f78262c7a65cd9e05d87c4ca0b029743bfa2a0`), `anyos.exe` 15,648,768 bytes (`1288a7090f0c2a1d12ea0a4313ca4020d863da83c9db7e653f9d1f81ef24d12b`). No tag/release or content assets were published for v0.9.0.

## v0.10.0: next feature batch (2027-01-01)

Audited all 150 roadmap items against the codebase, corrected stale partial rows (#48/#51/#76/#103 are shipped; #109/#145 partial), and shipped 15 new items. Counts in BUILD_LIST.md/ROADMAP.md are now 80 done / 11 partial / 59 planned.

**Shipped in v0.10.0:**
- #6 Contextual Help buttons on every main screen -> Learn sections `#/learn/<topic>` with scroll + highlight.
- #8 First-run PC check wizard (4 steps: RAM, CPU, disk, recommended machine; auto-opens once, reopens from Check this PC).
- #23 Find a Linux alternative search in Apps (22 Windows apps/aliases; Apps catalog/Flatpak/Pack/Built-in/Web options; Show in Apps).
- #30 One-click Flatpak + Flathub setup on apt machines + live status strip.
- #32 Starter essentials pack (recommended first).
- #35 Post-install Open <app> toast action via launch_app, launching on the guest desktop.
- #37 Distro filters (Family, Desktop, Difficulty, Purpose) and sorting + result count + Clear filters.
- #38 Best for beginners badges + difficulty labels.
- #39 Per-distro compatibility pills (Agent, Files, Clipboard, Resize, Snapshots) with honest cloud/ISO notes.
- #40 Custom ISO URL auto-detection suggestions with Use suggestions.
- #109 In-app Release notes & update history viewer (app versions + Engine/Workbench content notes; Settings, command palette).
- #119 Update signing key panel in Settings (Minisign Ed25519, key ID AD8CB2CB55CC8F1D, update_signing_info, unit test).
- #132 Guest port auto-preview toast with Open preview (common dev ports; adds forward + opens browser).
- #144 Interactive Learn first-hour lessons with checkable steps, progress bar and completion badge.
- #145 Terminal Explain selection button + automatic Explain action on every error toast, prefilling offline Linux Coach.

**Verification (debug app + Workbench VM + release app):**
- First-run fresh data dir (junctioned runtime/images + manifest): What's New 0.9.0 dismissed, PC check wizard 4 steps -> summary 8 GB / 8 vCPU / 64 GB -> seen flag, reopened from Check this PC, Escape closed; Help nav `#/learn/first-hour` + learn-focus class; lesson toggle -> 1/5 stored [0]; Catalog filters 9->5 Debian->5 Debian+Beginner, size sort first Debian, clear -> 9/9, 5 beginner badges, 45 compat pills; distro detail compat strip; Add distro Ubuntu 24.04.2 URL -> name Ubuntu, version 24.04.2, family Debian, desktop Live desktop; alternatives Photoshop -> GIMP/Krita/Photopea; signing key displayed; release notes 7 versions + 2 content cards; zero console warnings/errors.
- Workbench VM: Starter essentials installed (marker starter.list, UI Installed); Meld installed -> toast with Open Meld -> launch recorded `/usr/bin/meld`; Flatpak setup -> Flatpak 1.16.6 + flathub, UI ready; python3 -m http.server 8000 -> auto-preview toast -> Open preview added tcp 8000->8000 and Windows HTTP 200 directory listing; Terminal `ls --no-such-flag-xyz` -> select + Explain -> Coach prefilled; error toast -> Explain -> Coach prefilled; port forward cleaned up; VM stopped; zero console errors.
- Release app v0.10.0: What's New title "What is new in AnyOS 0.10.0", Settings shows AnyOS 0.10.0, signing box shows key ID, release notes v0.10.0 current, Catalog 5 selects, Help -> #/learn/choose, zero console errors.
- Gates: npm ci + tsc/Vite build (initial JS 295.54 kB / 91.59 kB gzip), 119 Rust tests pass (+1 ignored network test), clippy -D warnings, fmt, cargo audit 0 vulnerabilities / 0 unignored warnings, npm audit 0, catalog validation, py_compile, secret scan 383 files. Release artifacts: NSIS 15,104,048 B (`c1f613b47c53824b6351a9ccf68c92f0dae71c735e574ed7d8fb47f5fc544668`), MSI 17,518,592 B (`7489dc1403a5d156fdbe9a286a6d988f3fcc437f7450bd10907fa7765d1b2678`), anyos-build.exe 2,143,744 B (`54cc19fe7052ba954f82e4d62cabaf08d5d6b63bc45c1dcf34393cb804440ec0`), anyos.exe 15,688,192 B (`2f2e498ce7582cfc8a5df11b30eb6195a513004c6d207d04e52d35e957358491`); helper reinstalled and pipe test returned 0 in 16.6 s. Not tagged/published on GitHub; v0.8.0 remains the last published release.

## v0.11.0: sharing, pack updates, Library shortcuts and offline Help Center (2027-01-01)

Continued through the remaining 150-item roadmap and completed 9 more items (4 partial -> done, 5 planned -> done). Counts now 89 done / 7 partial / 54 planned.

**Completed in v0.11.0:**
- #11 Guided shared-folder demo: Learn → Try the shared folder; share_demo_push writes hello-from-windows.txt into ~/AnyOS, share_demo_pull writes hello-from-linux.txt inside Linux and collects it to Windows.
- #14 Did-you-know tips in loading (Splash, PageLoading, SetupScreen), empty (Apps, Packs, Catalog, Learn) and success (Setup ready) states.
- #18 Pack Update button (update_pack: apt-get update + install --only-upgrade for pack packages; streams output; confirmation shows changed-only download and pack sizes).
- #20 Pack removal modal: Keep shared dependencies (default, no autoremove) vs Deep clean (also runs apt-get autoremove); audit records mode; both script paths unit tested.
- #26 Hardware-aware pack recommendations using hostCapacity RAM/CPU/disk, VM memory, free space and installed packs; inline warning when variant does not fit.
- #27 Library shortcuts for installed GUI apps (launch_app + openDisplay); only apps with exec metadata.
- #106 Offline Help Center in sidebar and command palette: 12 searchable bundled guides with grouped list and article reader.
- #149 Shell starter milestone requires terminal.command (first newline typed per session) instead of terminal.open.
- #150 Personalised What's New filtered by machines/running state with Tailored to this PC banner and pointer to Release notes.
- Extra polish: Help Center responsive layout, tailored banner, inline pack disk warning, release workflow notes for v0.11.0.

**Verification:**
- Debug app (Playwright/CDP): What's New 0.11.0 with tailored banner and machine-specific items; Help Center open from sidebar, search 'port', read Ports guide, Escape closes; Catalog empty filter shows DidYouKnow; Learn shows DidYouKnow and share demo empty prompt; Workbench running: Library Meld shortcut launched /usr/bin/meld and opened display; Share demo push created host + guest hello-from-windows.txt (guest read confirmed) and pull collected hello-from-linux.txt into host share folder; Packs recommendation showed 'Good fit for this 32-thread / 32 GB PC'; Starter essentials Update completed ('pack is up to date'); Remove modal showed Keep shared dependencies / Deep clean, keep path removed marker and kept packages, reinstall restored marker starter.list; terminal echo logged terminal.command and Shell starter milestone became done; zero console errors.
- Release app 0.11.0: What's New 0.11.0 tailored, Help Center 12 guides, search backup results, Settings AnyOS 0.11.0, zero console errors.
- Gates: npm ci + npm run build (main JS 314.12 kB / 97.53 kB gzip), cargo fmt --check, cargo clippy --all-targets -- -D warnings, cargo test 120 passed (+1 ignored network checksum test passed separately), cargo audit 0 vulnerabilities / 0 unignored warnings, npm audit 0, catalog validation, py_compile, secret scan 386 files. Release artifacts: NSIS 15,119,035 B (d477abd4...), MSI 17,534,976 B (85b9aa92...), anyos-build.exe 2,143,744 B (d89a9ab4...), anyos.exe 15,711,232 B (7338bd87...). Helper reinstalled and pipe test returned 0 in 16.6 s. Not tagged/published; v0.8.0 remains last published release.

## v0.12.0: install previews, catalog check, glossary, update history and cached images (2027-01-01)

Another roadmap batch: 5 more items completed (3 partial -> done, 2 planned -> done). Counts now 94 done / 4 partial / 52 planned of 150.

**Completed in v0.12.0:**
- #29 Exact app install preview (`preview_app_install`): resolves download/disk sizes inside the machine with `sudo -n env LC_ALL=C DEBIAN_FRONTEND=noninteractive apt-get install --assume-no $NEED` (newer apt 3.x hides the "Need to get / After this operation" summary in `--simulate`), reports already-installed packages without download, and detects packages missing from the repositories. Apps confirmations show "This needs about X to download. This needs about Y inside Linux; Z free." with the not-enough-room warning only when disk need exceeds free space; missing packages stop before install with an error toast. Packs confirmations and cards use "This needs about X inside Linux; Y free." and no longer compare MB*1024 to MB.
- #34 App catalog refresh check (`check_app_catalog`): runs `sudo -n apt-get update -qq` then `apt-cache show` for every unique catalog package name; Apps → Check catalog shows a dismissible banner and toast with checked app/package counts and any missing names, or an honest unsupported note on non-apt machines.
- #5 Plain-language "What does this mean?" glossary: `src/data/glossary.ts` (17 terms with plain definition and "Why this matters"), `GlossaryModal` (searchable list + detail with highlighted Why this matters callout), `TermHelp` ? buttons in Tune (memory, processors, disk, performance mode, display & 3D, offline practice, ephemeral = 7) and Settings (auto-extend, quiet mode, host-load guard, restore point = 4), command palette entry, Escape stack so nested dialogs close top-most first (`useEscape.ts`).
- #101 Update history: `updates.rs` persists `update-history.json` (newest first, max 50, deduped) with version, UTC date, kind (app/content), channel, signed flag and notes; `install_app_update` appends app entries and `bootstrap_install_update` appends content entries. Release notes modal gains a "This PC's update history" tab with empty state, Signature verified badges, dates and notes.
- #42 Cached-image reuse: `catalog::cached_images` lists cached image filenames and sizes; Distros cards show an "On this PC" badge and "Reuse cached" button; distro details show the badge and "Reuse cached <name>" with a native "Reuse cached Linux image" confirmation; the Library picker marks cached distros "On this PC - reuse without downloading", removes their download from the size estimate and explains the verified reuse.

**Verification:**
- Debug app (Playwright/CDP): What's New 0.12.0 tailored banner with 5 machine-relevant items; Tune showed 7 TermHelp buttons, Memory ? opened "What does this mean?" with Memory (RAM) + Why this matters, first Escape closed only the glossary and second closed Tune; palette entry opened 17 terms and search flatpak showed the term detail; Release notes → This PC's update history showed the empty state, then two seeded entries with versions, dates, Signature verified, channel and notes; installed update-history.json was removed afterwards; Catalog empty state unaffected; zero console errors.
- Workbench VM (Debian 13, running): Apps → Check catalog reported "1 package name was not found in this machine's repositories: anki" (all other catalog packages available). Install preview read through Windows UI Automation: Blender dialog "This needs about 89 MB to download. This needs about 390 MB inside Linux; 51.9 GB free." (no false low-space warning); VLC and GIMP were already installed (Starter/previous packages) and showed "All packages for this app are already installed - no download is needed."; Anki stopped with an error toast "anki was not found in this machine's repositories - it may need a different distro or the Flatpak apps panel." and no confirm dialog. Packs Containers confirmation read "Download: about 38 MB. This needs about 164 MB inside Linux; 51.9 GB free." with zero `.pack-space-warn` cards after the MB/MB fix. VM was stopped cleanly through the Library card.
- Cached-image reuse: with an image file present in the shared cache, the Distros Alpine card showed the "On this PC" badge and a "Reuse cached" button; the detail page showed the badge and "Reuse cached Alpine"; clicking it opened the native dialog titled "Reuse cached Linux image", answered No via the dialog helper; the temporary cache file was removed. The Library picker's cached badge/note shares the same `cached_images` response and logic but was not exercised live in a zero-personal-machine state.
- Release app 0.12.0: What's New title "What is new in AnyOS 0.12.0" (tailored, 5 items), Settings showed AnyOS 0.12.0 twice, Release notes current v0.12.0 with This PC's update history empty state, palette glossary opened with 17 terms and closed with Escape, zero console errors.
- Gates: npm ci + npm run build (main JS 326.99 kB / 101.55 kB gzip), cargo fmt --check, cargo clippy --all-targets -- -D warnings, cargo test 123 passed (+1 ignored vendor-checksum network test run separately: passed in 67.71 s), cargo audit 0 vulnerabilities / 0 unignored warnings, npm audit 0, catalog schema validation (--skip-network) valid (online URL check passed 8/9; mirrors.kernel.org for fedora-45 timed out / unreachable from this network), py_compile, secret scan 389 files with no secret-like content. Release artifacts: NSIS 15,139,061 B (`62bf7ec2de3a18b1e9a17042e5c006a72713db97e2e2c1501d7a258f1766da81`), MSI 17,555,456 B (`7e535697c911ed4e5f01298cb5391076f3d8223486db99de0ba0b467987ac85f`), anyos-build.exe 2,143,744 B (`f35053928d33aa8457623c23b1149445b479db0492531d97cb2bdca39308155f`), anyos.exe 15,752,704 B (`b7f5330fd27b8ab4315754e75cf6a3b68bd59ff73dbade198106ac8a1248a6f4`). Helper reinstalled to 0.12.0, doctor ready; piped `build --json` returned exit 0 with valid JSON in 20.4 s. Not tagged/published; v0.8.0 remains last published release.

## v0.12.0 continuation: milestone instructions, handoff and distro verification start (2027-01-01)

- Added permanent `AGENTS.md` milestone delivery protocol (push every verified milestone, publish a GitHub Release, keep `docs/HANDOFF.md` current, gates and artifact record requirements) and `docs/HANDOFF.md` resume point.
- #36 progress: Linux Mint 22 (already in catalog) **live boot verified** in the release app 0.12.0: cached ISO 2,907,832,320 B matched catalog SHA-256 `7a04b54830004e945c1eda6ed6ec8c57ff4b249de4b331bd021a849694f29b8f`; New virtual machine dialog opened for Linux Mint 22 — Cinnamon; Create & Start booted the Cinnamon live desktop with panel, menu, apps and the "Install Linux Mint" desktop icon. Library showed "Needs attention — Guest agent is not answering yet" (expected for an ISO live session before installation). Test VM stopped and deleted; ISO kept in the local image cache. No catalog/UI code changes for #36 yet; remaining 7 distros tracked in `docs/HANDOFF.md` with official URL/size/SHA-256 metadata (elementary blocked on a stable direct URL).
- Published v0.12.0 on GitHub: Release workflow run `53091607504` succeeded (Workbench job 9m25s, installer/content job 9m38s) and draft release `v0.12.0` was verified and published at <https://github.com/geethudinoyt/AnyOS/releases/tag/v0.12.0> (2027-01-01T05:20:38Z) with signed setup/MSI + `.sig`, `latest.json`, `bootstrap.json`, `anyos-engine-0.12.0.zip` (88,318,756 B, SHA-256 `21eb3639...`) and `anyos-workbench-0.12.0.qcow2` (1,971,526,656 B, SHA-256 `b9886e8c...`). The first tag run (`53091241354`) failed because Debian's rolling `trixie/latest` image no longer matched the hard-coded SHA-512 in `scripts/build-workbench.sh`; commit `47dfc2f` fixed the script to fetch and verify the current official `SHA512SUMS`, and the tag was recreated (no release existed from the failed run). The `47dfc2f` CI run failed only on a transient AlmaLinux TLS timeout; `scripts/validate_catalog.py` now retries transient network failures up to 3 times.

## v0.13.0: six more verified distros, UEFI boot and Gaming/Security filters (2027-01-01)

Scope: advance roadmap item **#36 More verified desktop distros** (Planned -> **Partial**, now **7 of 8** named distros verified) and add the firmware support required by Bazzite. No other roadmap item changed status. Checklist: **94 done / 5 partial / 51 planned** of 150.

### Backend
- `src-tauri/catalog.json`: added 15-entry catalog with six new verified desktop entries - `opensuse-tumbleweed` (GNOME Live, 1,315,579,904 B, `72648445ac3a33143b42792a3648ed328f4caf045bb0f21e162eab23fd41419d`), `fedora-workstation-45` (2,925,092,864 B, `68338c6bfe4f0d64151f2e47efe9f44a8855ad05b460e56b844fb3fa2c9a3beb`), `popos-2404` (3,265,167,360 B, `49567ae95aedbfc0fd238893447df9b2dde3bc6eb7f28653257785a4a067d0b7`), `cachyos` (261123, 3,230,695,424 B, `bb9d4c4091ef6445e78f1a67052d9d3f22bdff2608f3b2e226bac99bb0b708ec`), `bazzite` (8,075,264,000 B, `d09e9db8d3feb1979b5ebd32ece460960033ff7672c4023d1215ef6ee37a7cc5`, `firmware: "uefi"`) and `kali` (2026.4 installer, 4,912,717,824 B, `d5adef136e9d94ab207dd4d12418907b839692ceb759516cd2eeb65bef7da56e`). Every URL/checksum was matched against the vendor's official listing/checksum file.
- `src-tauri/src/catalog.rs`: `Distro.firmware` (serde default empty) carries optional `"uefi"` metadata.
- `src-tauri/src/vm.rs`: `CreateVmRequest.firmware` optional; `firmware_mode` normalizes `"uefi"` (case-insensitive) or empty BIOS; `VmRecord.firmware` stored; `start_vm` maps the portable engine's `share/edk2-x86_64-code.fd` read-only as QEMU pflash (`if=pflash,format=raw,readonly=on,file=...`) when `firmware == "uefi"` and an ISO is attached, with an actionable error if the firmware file is missing. Legacy records and non-UEFI images keep SeaBIOS. Unit test `uefi_firmware_mode_is_normalized_and_legacy_records_use_bios` checks normalization, legacy record parse and the Bazzite catalog entry.
- `src-tauri/src/store.rs`, `src-tauri/src/backups.rs`, `src-tauri/src/builder.rs`: new `firmware` record field (default empty) and constructor updates.

### Frontend
- `src/data/distro-meta.ts`: metadata for all six entries (difficulty, beginner, purposes, compatibility); purposes add **Gaming** and **Security**.
- `src/data/distro-facts.ts`: fact cards for openSUSE Tumbleweed, Fedora Workstation, CachyOS and Bazzite (Pop!_OS and Kali facts already existed).
- `src/data/distro-media.json` + `public/distros/cachyos/logo.svg` + `public/distros/bazzite/logo.svg`: bundled CachyOS (Simple Icons) and Bazzite icons; `src/lib/media.ts` aliases Fedora Workstation -> fedora-42 media, openSUSE Tumbleweed -> opensuse-leap media, and adds documentation links.
- `src/screens/Catalog.tsx` / `src/screens/Distro.tsx`: **UEFI** badge on cards and **UEFI boot** chip on detail pages.
- `src/screens/CreateModal.tsx`: passes `distro.firmware`; boot hint now distinguishes a live desktop, an installer ISO (Kali, Fedora Workstation) and a UEFI live image (Bazzite).
- `src/types.ts`: optional `firmware` on Distro, VM, CreateVmRequest.
- `src/components/WhatsNewModal.tsx` and `src/data/release-notes.ts`: v0.13.0 tour and release notes.

### Real-app and real-VM verification (debug app, bundled QEMU 11.2 + WHPX)
Each new image was placed in `%LOCALAPPDATA%\AnyOS\images`, matched the catalog SHA-256, appeared as **On this PC**, and was started through the real UI flow (Distros -> Reuse cached -> native "Reuse cached Linux image" Yes -> New virtual machine -> Create & Start -> first-open role launcher skipped -> noVNC display). Test VMs were stopped and deleted after capture; the catalog UI showed 15 of 15.

| Distro | Tested size / display | Observed result | Evidence |
| --- | --- | --- | --- |
| openSUSE Tumbleweed GNOME Live | 4 GB RAM, 8 vCPU | GNOME desktop with top bar, overview/search, dock (Firefox, Files, Help, etc.) and the “Ahoy, this is openSUSE” welcome tour | `docs/media/v013-opensuse-tumbleweed.jpg` |
| Fedora Workstation 45 | 4 GB RAM, 8 vCPU | GRUB 2.12 -> Fedora initial setup -> Anaconda “Fedora Linux 45 (Workstation Edition) installation”; storage configuration completed, software installation reached 46% then “Software installation complete”, system configuration “Installing boot loader” | `docs/media/v013-fedora-workstation-45.jpg` |
| Pop!_OS 24.04 build 29 | 4 GB RAM, 8 vCPU | COSMIC live desktop (top bar, dock, wallpaper) with the “Install Pop!_OS 24.04 LTS” language window | `docs/media/v013-popos-2404.jpg` |
| CachyOS 261123 | 4 GB RAM, 8 vCPU | KDE Plasma live desktop with taskbar and CachyOS Hello “Welcome to CachyOS!” window | `docs/media/v013-cachyos.jpg` |
| Bazzite Stable | 8 GB RAM, 8 vCPU | First SeaBIOS run failed with “Could not read from CDROM (code 0003)” / “No bootable device”. After adding UEFI OVMF pflash support, the same UI flow booted to the KDE Plasma desktop with Bazzite Portal, “Install to Hard Drive” icon and wallpaper text “UEFI: YES” | `docs/media/v013-bazzite.jpg` |
| Kali Linux 2026.4 installer | 4 GB RAM, 8 vCPU | Text-mode Debian installer language-selection list (78 languages, prompt `?` for help, default 20 English) | `docs/media/v013-kali.jpg` |

Catalog/filter verification in the same app session: Distros showed “15 operating systems, one click each” and 15 of 15 cards; the Bazzite card showed UEFI and its detail page showed `UEFI boot`, the Bazzite fact tagline and Documentation link; Purpose **Gaming** -> 3 cards (Pop!_OS, CachyOS, Bazzite), Purpose **Security** -> 1 (Kali); category **Performance** -> CachyOS, **Gaming** -> Bazzite, **Security** -> Kali; console errors none.

Honest gaps: elementary OS has no stable direct HTTPS ISO URL (official downloads use expiring token links), so #36 is not complete; Fedora Workstation 45 was observed in its installer through boot-loader setup but the installed desktop was not reached within the test window; live/installer ISO sessions do not run the guest agent before an OS installation (Library may show “Needs attention - Guest agent is not answering yet”).

### Gates and local artifacts
- Gates: `npm ci` (39 packages), `npm run build` (main JS 329.46 kB / 102.37 kB gzip), `npm audit` 0 vulnerabilities, `cargo fmt --check` pass, `cargo clippy --all-targets -- -D warnings` pass, `cargo test` 124 passed / 0 failed / 1 ignored (+ the `--ignored` live vendor-checksum test passes in 13.33 s), `cargo audit --file src-tauri/Cargo.lock` 0 vulnerabilities (528 dependencies, 1728 advisories), `python scripts/validate_catalog.py` 15/15 URLs HTTP 200, `python -m py_compile image/anyos-welcome.py` pass, `python scripts/scan-secrets.py` 399 files no secret-like content.
- Release app 0.13.0 (embedded frontend): What's New title `What is new in AnyOS 0.13.0` with tailored 5 items (six desktops, UEFI boot, gaming/security filters, boot hint, exact install sizes) and `lastSeenVersion` updated to 0.13.0; Distros showed 15 of 15 cards and Bazzite's UEFI badge; Settings showed `AnyOS 0.13.0` twice; zero console errors.
- Local unsigned release artifacts: `AnyOS_0.13.0_x64-setup.exe` 13,707,406 B (`7d8418ae3b16e274804ecdeb3f074cd9a570e61c363e2c8536fd9b3cb058816b`), `AnyOS_0.13.0_x64_en-US.msi` 15,126,528 B (`990a6892c584d48f51049d7f21da8531e8ed72c8cdc98493f33334c91b7a426f`), `anyos-build.exe` 2,144,256 B (`ee4b1b3e904d6629b5d89606b345583b1ed4b3a6be15a3b76b8321ea07356a7a`), `anyos.exe` 15,771,648 B (`0be1961f63eb312136c7d0481cab0b82213e629a9b5e987287f0345990ee967a`). Helper installed to `%LOCALAPPDATA%\AnyOS\bin\anyos-build.exe` (old 0.12.0 binary renamed aside while the MCP host held it), `doctor` reported ready (engine 11.2.0, WHPX available, Workbench installed, Builder stopped), piped `build --project <temp node project> --json` returned exit 0 in 18.9 s with JSON (job `b-20270101-213703-7a96fa`, 1 artifact `dist/out.txt` 30 B, SHA-256 `b0f9c659e775f03cdeeb19d6881713f67e4b6f422953b847b3c07207b40ca560`), and the builder VM was stopped with `env stop --wait 60`.
- Published release: commit `3f86661` CI run `53163579962` passed; tag `v0.13.0` Release workflow run `53164341010` passed (Workbench 6m29s, installer/content 12m16s); draft assets verified against `bootstrap.json`/`latest.json`; published on 2027-01-01T16:34:13Z at <https://github.com/geethudinoyt/AnyOS/releases/tag/v0.13.0> with all 8 assets. Public manifests report 0.13.0 and all 8 public asset HEAD requests returned HTTP 200 with matching sizes. The CI-built 0.13.0 Workbench image was verified by manifest hash/size only and not booted locally.


## v0.14.0: every partial item completed plus image library and pre-download storage checks (2027-01-01)

Scope: finish all five Partial roadmap items and ship two Planned storage items. Checklist: **101 done / 0 partial / 49 planned** of 150 (7 shipped in this release).

### Backend
- `image/anyos-tour.py` + `image/anyos-tour-launcher.desktop` + `src-tauri/src/onboarding.rs`: four-step Tkinter desktop tour (Applications menu, Terminal, Files, Start Here) with four always-on-top borderless highlight strips, Finish/Skip state in `~/.config/anyos/tour.json`, installed/updated over SSH by `install_guest_checklist` along with a Desktop/Applications launcher; `anyos-welcome --once` launches `anyos-tour --once` after 650 ms and the checklist has a "Take the desktop tour" button. New Workbench builds install both scripts/launchers via `scripts/build-workbench.sh`.
- `src-tauri/catalog.json` + metadata: `zorin-18` (Zorin OS 18.2 Core, 4,227,858,432 B, SHA-256 `af074bb908490b31a9ccb0ae728b77a0928c8b53b35d0a527e772c94b01bbeac`, `https://mirrors.edge.kernel.org/zorinos-isos/18/Zorin-OS-18.2-Core-64-bit.iso`) replaces elementary OS in the #36 list with the owner's approval; catalog now has 16 entries.
- `src-tauri/src/store.rs`/`vm.rs`/`backups.rs`: `mac_address` (random 52:54:00:xx:xx:xx for new machines), `network_model` (`virtio` default, `e1000e`), `usb_enabled` (default true); QEMU uses `e1000e` or `virtio-net-pci`, adds `mac=` when stored and conditionally adds `qemu-xhci` + `usb-tablet`; `update_vm_resources` accepts `network_model` and `usb_enabled`; `firmware_mode`/`network_model_mode` normalizers and tests.
- `src-tauri/src/bootstrap.rs`: `bootstrap_install_update` snapshots the previous manifest, markers and Workbench pointer (`content-manifest.previous.json`, `installed/*.previous.json`, `images/workbench.previous`); new commands `bootstrap_rollback_info`, `bootstrap_rollback_content` swap engine directory/Workbench pointer/markers/manifest back one-way, remove the newer engine copy and snapshot companions, keep newer Workbench images, append update history and audit `content.rollback`; unit tests cover Workbench and engine rollback and snapshot/info.
- `src-tauri/src/vm.rs`: `VmView.crashed` (`machine_crashed` = not running, pid non-zero, not builder), `crash_report(id)` (summary with error hint, disk presence, emulator/console log tails capped at 12 KB), `dismiss_crash(id)` (clears stale pid, audit `vm.crash_dismiss`), unit test for crash detection.
- `src-tauri/src/imagelib.rs` (new, registered in `lib.rs`): `list_image_library`, `verify_cached_image`, `rename_cached_image`, `delete_cached_image`, `download_preflight`. Lists cached images with size, catalog identity, expected checksum and used-by names (machines + Workbench base); hashes for verification (SHA-256/512); refuses rename/delete for in-use files; audit `image.rename`/`image.delete`; debug-only `fake-disk-free-mb.txt` override for low-space testing; unit tests for preflight math and hashing.

### Frontend
- `TuneModal.tsx`: Network adapter radio group (Virtio / Intel e1000e) with read-only MAC, USB controller checkbox, save/toasts, apply-next-start warning.
- `SelfCare.tsx`: modal Content update progress dialog driven by fresh `anyos://setup` events (phase/title/message/progress bar/bytes/speed), Roll back last content update row with confirmation dialog, rollback progress and automatic update re-check.
- `CrashRecoveryModal.tsx` + `App.tsx`: crash dialog with disk/PID pills, Show logs/Hide logs, emulator and console log blocks, Copy logs, Restart & reopen display, Dismiss; Escape dismisses through backend.
- `ImageLibraryModal.tsx`, `DownloadSpaceModal.tsx`, `Catalog.tsx` (new Image library button + preflight before download), `Distro.tsx` (preflight before download), `Settings.tsx` (Storage -> Image library / Manage images).
- `types.ts`, `lib/api.ts`, `lib/media.ts`, `data/distro-meta.ts`, `data/distro-facts.ts`: types/bindings and Zorin OS metadata/media/docs aliases.

### Verified in the real debug app (bundled QEMU 11.2 + WHPX, Workbench My Linux PC)
- **#12 desktop tour:** installed automatically into Workbench by the updated helper (Desktop/Applications launchers present). Reset checklist/tour state, launched `anyos-welcome --once`: checklist opened and tour launched 650 ms later at step 1/4 with a blue outline around the Applications menu; Right x3 advanced to step 4/4 "Start Here and the checklist" with the outline around the Start Here.txt desktop icon; Finish set `{"started":true,"step":3,"done":true,"finished_as":"done"}` and no tour process remained. A fresh tour closed with Escape recorded `finished_as:"skipped"`; a third `anyos-tour --once` exited immediately with zero processes.
- **#36 Zorin OS 18.2 Core:** cached image SHA-256 matched `af074bb9...`; UI flow Distros -> Reuse cached -> New virtual machine (4 GB, 8 vCPU) -> Create & Start -> role launcher skipped -> noVNC connected; at t=100 s Zorin OS live desktop wallpaper; at t=160 s the "Install / Try Zorin OS" welcome window (English + language list). Test VM stopped and deleted; screenshot saved as `docs/media/v014-zorin-18.jpg`.
- **#44 hardware editor:** baseline Virtio + xHCI (`enp0s2 52:54:00:12:34:56`, `00:05.0 USB controller: QEMU XHCI Host Controller`). Saved USB off + network model Intel e1000e via Tune UI while stopped (toast "Network and USB hardware saved"); after start, `lspci` showed `Intel Corporation 82574L Gigabit Network Connection` with no USB controller and SSH worked. Restored Virtio + USB on via Tune; Tune screenshot `docs/media/v014-tune-hardware.jpg`. (A first attempt exposing an editable MAC was replaced because changing a cloud image MAC broke its MAC-matched netplan; the adapter-model editor keeps the hardware address stable and is verified working.)
- **#97 content update + rollback:** with a local debug-only manifest server (`ANYOS_CONTENT_MANIFEST_URL=http://127.0.0.1:8765/bootstrap-test.json`) offering Workbench 0.14.0-test (tiny valid qcow2), Settings showed "Content 0.14.0-test is available (you have 0.8.0)"; Install update opened the progress dialog ("Updating Engine & Workbench", 0%/Preparing captured), then toast "Content update installed and verified" and Roll back row Workbench 0.8.0. Files after update: current=workbench-0.14.0-test.qcow2, marker=0.14.0-test, prev pointer=workbench-0.8.0.qcow2, prev marker=0.8.0, cached=0.14.0-test, previous manifest=0.8.0. Confirmation dialog listed Engine not part / Workbench 0.8.0; Roll back now showed the rollback progress dialog, toast "Rolled back the last content update (Workbench)", update re-offered, rollback row gone, files restored (current 0.8.0, marker 0.8.0, cached 0.8.0, previous companions absent, test image kept). Test image/update-history removed afterwards.
- **#100 crash recovery:** started My Linux PC, killed its QEMU process (`Stop-Process -Force`), within one poll the Crash recovery dialog appeared: "My Linux PC stopped unexpectedly", summary, Disk intact, "Emulator PID ... exited", buttons; Show logs showed 1,335 chars of emulator log and 4,196 chars of console log (Copy logs present), screenshot `docs/media/v014-crash-logs.jpg`. Restart & reopen display closed the dialog, toast "My Linux PC is running again - the display has been reopened", VM running with a new pid and VNC "Connecting" overlay.
- **#41 image library:** opened Settings -> Manage images. Rows included Zorin OS 4,032 MB (catalog, unused), Mint 2,773 MB, Workbench 0.8.0 (catalog-less, "In use by AnyOS Builder, AnyOS Workbench (new machines), My Linux PC"; Rename/Delete disabled), test files. Fake `alpine-3.23-cloud.qcow2` (23 B) -> Verify reported "Checksum mismatch! (expected f85d04d25be39260..., got 1892760fc072857f...)"; `rename-me.iso` renamed to `renamed-image.iso` and deleted after inline confirm; Re-download on Alpine removed the fake and downloaded the real 159.4 MB file from the catalog URL (row updated to "Alpine 3.23"); genuine Zorin OS ISO Verify took 72.9 s and reported "Verified: matches the published SHA-256 checksum. (SHA-256: af074bb908490b31...)"; Workbench lock confirmed. Test files, Alpine image and leftover test Workbench image were deleted through the UI afterwards; screenshots `docs/media/v014-image-library.jpg`.
- **#107 storage alert:** wrote debug-only `fake-disk-free-mb.txt` = 500 and two old dummy files in `downloads/`. Get on Fedora Workstation 45 opened "Not enough free space for Fedora Workstation 45" with "needs about 3.7 GB... only 0.5 GB is free", free/needed bar, "Test mode: free space is simulated...", cleanup candidates and "Free 8.0 MB & continue". Clicking it deleted both dummy files and kept the alert with "Freed 8.0 MB, but Fedora Workstation 45 still needs about 3.24 GB more." Second run with a new 4 MB dummy, selecting only it and writing simulated 20 GB before clicking `Free 4.0 MB & continue` closed the alert with toast "Freed 4.0 MB - enough room for Fedora Workstation 45" and reached the native "Download Linux image" dialog (answered No; no Fedora image present; real Zorin/Mint/qemu.previous left untouched). Fake file removed after tests. Screenshot `docs/media/v014-storage-alert.jpg`.

### Honest notes / limits
- Content rollback requires snapshot companions created by a 0.14.0+ content update; pre-existing installs without a recorded previous state show no rollback button (the 0.14.0 verification used a local debug test manifest; no production content update was downloaded).
- Image Verify reads the entire file, so a 4 GiB ISO takes about 73 s in a debug build; the UI shows a spinner.
- Crash recovery restarts the machine after an unexpected emulator exit (the disk is preserved); it cannot keep a dead QEMU process alive. Renderer reloads keep the separate QEMU process running and use the existing display reconnect.
- The storage-alert low-space path was verified with the debug-only simulated free-space file, not by filling the real 150 GB free test drive; real cleanup-delete and real native confirmation were exercised.

### Gates and artifacts
- Gates: `npm ci` (39 packages) + `npm run build` (main JS 336.47 kB / 104.51 kB gzip) + `npm audit` 0 vulnerabilities; `cargo fmt --check` pass; `cargo clippy --all-targets -- -D warnings` pass; `cargo test` 130 passed / 1 ignored; ignored live vendor-checksum test passed in 5.03 s; `cargo audit --file src-tauri/Cargo.lock` 0 vulnerabilities (528 dependencies, 1728 advisories); `python scripts/validate_catalog.py` 16/16 URLs OK (15 HTTP 200, Fedora Workstation 206); `python -m py_compile image/anyos-welcome.py image/anyos-tour.py src-tauri/agent/anyos-agent.py` pass; `python scripts/scan-secrets.py` 414 files, no secret-like content.
- Release app 0.14.0 (embedded frontend): What's New title `What is new in AnyOS 0.14.0` with 6 highlights (desktop tour, hardware editor, content progress + rollback, crash recovery, Zorin OS/all 8 distros, image library + storage checks) and `lastSeenVersion` updated to 0.14.0; Distros showed 16 of 16 cards with Zorin OS 18.2 Core (Best for beginners, Featured); Image library modal from Distros showed "8.49 GB in 3 images" (Zorin, Mint, workbench-0.8.0) and "150.66 GB free"; Settings showed `AnyOS 0.14.0` twice and the Image library section; zero console errors.
- Local unsigned release artifacts: `AnyOS_0.14.0_x64-setup.exe` 13,741,596 B (`1ae35a0ed4cd140acf696cc1115352d635613c66491a021da4f2aa44a2831bd9`), `AnyOS_0.14.0_x64_en-US.msi` 15,171,584 B (`58e37a85ef66c42edf11143ed5399118ac61e5d6e5a5c75a3e651bf6d6a0f18e`), `anyos-build.exe` 2,148,352 B (`e48966575af7bc9baa5f6c5d14b65f43e719ae2e988369195ae1dbadc024f1a2`), `anyos.exe` 15,862,272 B (`fe5bbb4e75c37ce285f4874b9540e2487337ad188c5d3bf8c2dc6b00577e916f`). Helper installed to `%LOCALAPPDATA%\AnyOS\bin\anyos-build.exe` 0.14.0 (old 0.13.0 binary moved aside while the MCP host held it), `doctor` ready; piped `build --project <temp node project> --json` returned exit 0 in 18.4 s with valid JSON (job `b-20270101-235105-386814`, 1 artifact `dist/out.txt` 30 B, SHA-256 `45987900a28b5ba5fb0185cfef92ac24a9ee8262f0de11d9125f5b217c6ff403`); builder stopped with `env stop --wait 60`.
- Published release: commit `762629c` CI run `53179871553` passed; tag `v0.14.0` Release workflow run `53180677380` passed (Workbench image job 8m55s, installer/content job 9m17s); draft assets verified against `bootstrap.json` (1,190 B, SHA-256 `6efaaf2c...`) and `latest.json` (1,842 B, SHA-256 `b6289b65...`); body replaced with v0.14.0 highlights; published 2027-01-01T18:50:34Z at <https://github.com/geethudinoyt/AnyOS/releases/tag/v0.14.0> with all 8 assets. Public manifests report 0.14.0 and all 8 public asset HEAD requests returned HTTP 200 with matching sizes. The CI-built 0.14.0 Workbench image (with the tour scripts baked in) was verified by manifest hash/size only and not booted locally; the tour was verified on the existing 0.8.0 Workbench overlay via the helper install path.

## v0.15.0: machine tools, role presets, setup recipes, sharing safety and local automation (2027-01-02)

Scope: nine Planned roadmap items - #3 role presets, #33 setup recipes save/restore, #43 machine clone/rename/export/import, #65 conflict resolver, #66 shared-folder trash/version history, #131 project templates, #134 shareable machine presets, #139 local automation API, #148 recipe import from URL with preview. Checklist: **110 done / 0 partial / 40 planned** of 150.

### Backend
- `src-tauri/src/vmmgmt.rs` (new): `rename_vm`, `clone_vm` (stopped-only; compressed standalone qcow2 via `qemu-img convert -c`, fresh ports/token/MAC/share folder, seed copy, shared-folder recursive copy, audit `vm.clone`), `export_vm_archive` / `import_vm_archive` (portable `.anyosvm` zip with flattened compressed disk + vm.json + seed; manifest schema/kind validation; import as new stopped machine), `export_vm_ova` / `import_ova` (OVF + stream-optimized VMDK + `anyos-vm.json` tar via bundled `qemu-img` and Windows `tar.exe`; path validation and conversion back to qcow2), `export_vm_preset` / `read_vm_preset` / `create_vm_from_preset` (shareable `anyos-vm-preset` JSON: distro, RAM, CPU, disk, firmware, NIC model, USB, performance, role, port forwards; no disk/password/token/MAC/path; Workbench and cached-cloud presets create machines with fresh identities), archiving through `qemu-img convert -c -O qcow2` with zstd/plain/uncompressed fallbacks.
- `src-tauri/src/recipes.rs` (new): `SetupRecipe` schema/kind validation, dedupe, BOM-tolerant JSON, URL guard (https or localhost only, 256 KB streaming cap, 15 s timeout), `export_setup_recipe` (running machine's installed packs/apps/role, no secrets), `read_setup_recipe_file`, `fetch_setup_recipe` preview with unknown-id listing, `apply_setup_recipe` background apply of selected known packs/apps/role with `RecipeEvent` streaming log and disk-size task registration. Helpers `packs::recipe_install_plan` and `apps::recipe_install_script`/`catalog_entry` reused existing install scripts.
- `src-tauri/src/templates.rs` (new): six embedded templates (React + Vite, Python + FastAPI, Rust CLI, Go HTTP service, Embedded PlatformIO, Data notebook) with safe folder-name validation, no-overwrite rule, `list_project_templates`, `create_vm_project` writing to `<share>/Projects`, sync nudge and audit; JSON templates validated in unit tests.
- `src-tauri/src/agent.rs`: sync slot now generation-based (a new loop supersedes an old one even if it was waiting in a request during pause/stop), 60 s sync timeout, skips network I/O while suspended; `TrashEntry`/`ConflictEntry`/`ConflictPair`; per-machine `trash/` snapshots for deleted and edited files from both Windows and Linux (200 entries / 2 GB cap, 200 MB per file), `conflicts.json` records for both-edited conflicts, `list_share_trash`/`restore_share_trash`/`delete_share_trash_entry`/`clear_share_trash`, `list_share_conflicts`/`read_conflict_pair`/`resolve_conflict` (`keep_both`, `keep_windows`, `keep_linux`), audit `share.restore`/`share.conflict`. Pull path refactored through `pull_remote_to` so conflict files get recorded.
- `src-tauri/src/automation.rs` (new): localhost-only HTTP server on 127.0.0.1 (default 38471, ephemeral fallback), token file `automation.json` (created lazily, never exported), constant-time bearer comparison, non-localhost Host and browser Origin rejection, no-store JSON responses, recent-call ring (50); endpoints `GET /v1/health`, `/v1/status`, `/v1/vms`, `/v1/vms/{id}`, `POST /v1/vms/{id}/start|stop`; commands `automation_status`, `automation_recent`, `set_automation_enabled`, `regenerate_automation_token`; auto-start at app setup when enabled; audit enable/disable/rotate.
- `src-tauri/src/onboarding.rs`: five role presets (Student, Developer, Creator, Tinkerer, Office) with starter files, role-specific SVG wallpaper, recommended pack lists and legacy role id mapping (`learn`/`study` -> student, `code`/`build` -> developer, `write` -> creator, `tinker` -> tinkerer); `list_role_presets`, `role_info`, `normalize_role`; `apply_role_preset` writes files + `wallpaper.svg` + `role.json`, applies Xfce wallpaper through `xfconf-query` (detects desktop process environment/session bus, XRandR monitor names, creates missing backdrop properties, reloads xfdesktop, matches local mtime so sync sees identical bytes), audit `role.apply`.
- `src-tauri/src/settings.rs`: `automation_enabled` setting (default false) preserved by `save_settings` so only the automation command toggles it.
- `src-tauri/src/lib.rs`: registered modules, commands and `automation::init` in setup; `tools.rs` privacy report lists `automation.json` as local-only.

### Frontend
- `MachineToolsModal.tsx` (new): per-machine tabs **Machine** (rename, clone, export archive/OVA/preset, save setup recipe), **Role & starter kit** (RolePresetGrid), **Starter project** (template chooser, folder name, create + result); `ImportMachineModal` (archive/OVA path + optional name, preset JSON path + preview + create); `Library.tsx` header **Recipes** / **Import** buttons and per-card Machine tools button.
- `RecipesModal.tsx` (new): running-machine target selector, URL fetch + file picker, preview summary/unknown warning, checkboxes for packs/apps and role, Apply button with streaming progress log and final status; `RolePresets.tsx` (new) shared grid; `RoleWelcomeModal.tsx` uses it.
- `Packs.tsx`: role-recommended pack badges (`For Developer`, etc.) based on the machine's role preset.
- `SharingTab.tsx`: Resolve conflicts section (list, side-by-side Windows/Linux pre blocks or binary flag, Keep both/Windows/Linux) and Trash & versions section (list with origin/kind/time/size, Restore, delete one, Clear all with confirm); polling refresh; imports.
- `AutomationCard.tsx` (new) + `Settings.tsx`: Automation section with Enable/Disable, status, endpoint/token/example copy, New token, endpoints, recent calls; `Settings.tsx` fallback version.
- `types.ts` / `lib/api.ts`: bindings for all new commands/types; `release-notes.ts` and `WhatsNewModal.tsx` v0.15.0 notes and six highlights; version fallbacks 0.15.0.

### Verified in the real debug app (bundled QEMU 11.2 + WHPX, Workbench My Linux PC)
- **#3 role presets:** Machine tools -> Role & starter kit showed 5 presets with files and pack names. Applied Developer (toast, role=developer on VM, files + role.json + wallpaper.svg; Packs showed `For Developer` badges on starter/containers/rust). On a fresh Xfce channel (deleted backdrop properties via SSH), applied Student: toast "Wallpaper applied on the desktop", real `xfconf-query` showed `/backdrop/screen0/monitorVirtual-1/workspace0..3/last-image` = `/home/anyos/AnyOS/Starter/wallpaper.svg`, host/guest wallpaper sizes matched and no conflict files were created; re-applying Developer matched too. Evidence `docs/media/v015-role-tools.jpg`, `v015-role-student.jpg`, `v015-role-packs.jpg`.
- **#131 project templates:** UI template list showed 6; created `live-fastapi` from Python + FastAPI (6 files); shared folder showed files; waited for sync and ran `python3 -m py_compile app/main.py tests/test_main.py` in Workbench -> ok. Evidence `docs/media/v015-project-template.jpg`.
- **#33/#148 setup recipes:** served recipe JSON over `python -m http.server 8766` on 127.0.0.1; Recipes modal previewed 1 pack + 1 app + Developer role, 3 checkboxes, and applied all 3 steps with streamed log ending "Recipe Workbench Developer Recipe finished - 3 steps applied"; guest markers `packs/containers.list` and `apps/git.list` appeared; export after apply produced `packs: [containers, starter]`, `apps: [git, meld]`, `role: developer`, no password/token strings; non-localhost HTTP URL rejected with the https-only message; UTF-8 BOM local file preview fixed. Evidence `docs/media/v015-recipe-preview.jpg`, `v015-recipe-applied.jpg`.
- **#65 conflict resolver:** with sync paused, edited `conflict-test.txt` on both sides, resumed + Sync now; Sharing listed `conflict-test.txt` and compare showed `windows edit` vs `linux edit`; Keep both left both files synced. Fresh conflicts verified Keep Linux (host became Linux copy, old Windows copy recorded as `edit:linux` trash entry) and Keep Windows (host/conflict file removed and guest converged). Evidence `docs/media/v015-conflict-compare.jpg`.
- **#66 trash/versions:** host edit of `trash-test.txt` saved the older Linux version (`edit:windows:12`); deleting host file snapshotted/removed the guest copy (`delete:windows:12`), guest file gone; Sharing -> Trash & versions Restore recreated host file "version two" and synced it to guest; trash list dropped to the remaining entry. Evidence `docs/media/v015-share-care.jpg`.
- **#139 automation API:** Settings -> Automation Enable showed Running at http://127.0.0.1:38471; raw HTTP tests: no token 401, bad token 401, `Host: evil.example` 403, `Origin: https://evil.example` 403, health 200, status 200 (version, 1 machine, 1 running, role developer), `/v1/vms` 200, unknown machine 404, POST start on running machine 200; automation API POST stop stopped My Linux PC in 1.9 s and POST start started it again; enabled state/client token persisted across app restart. Evidence `docs/media/v015-automation.jpg`.
- **#43/#134 machine tools:** Machine tools -> rename My Linux PC -> "My Linux PC Renamed" then back (records updated); clone produced a stopped VM with disk/seed/shared copy and different identity, then deleted. Export archive 2.4 GB in 74.3 s; UI Import of archive took 11.8 s and disk was standalone zstd qcow2 (no backing file, 2.42 GiB); export OVA 2.4 GB in 216.5 s; UI Import OVA took 64.4 s and the imported disk booted through LightDM/SSH (console log). Preset export 435 B with no secrets; UI preset preview and Create made an 8 GB / 8 vCPU / 64 GB Developer machine; test VMs deleted afterwards. Evidence `docs/media/v015-import-preset.jpg`, `v015-library-many.jpg`.
- **Sync robustness found and fixed during live tests:** a sync loop waiting on a request while a machine was paused could hold its slot and prevent the restarted machine from syncing; replaced HashSet slot with generation map (new loop supersedes old), reduced sync timeout to 60 s, skipped I/O while suspended, and verified sync activity/log updates resumed. Also reduced role wallpaper sync conflicts by matching file bytes and mtime on the guest copy.

### Honest notes / limits
- OVA import accepts AnyOS-exported OVAs (`anyos-vm.json` + `machine.vmdk`); generic third-party OVA OVF descriptors are not parsed.
- Exporting the 2.4 GB My Linux PC archive/OVA took 74 s / 216 s (debug hardware, QEMU 11.2, streamOptimized VMDK conversion); archive import 11.8 s, OVA import 64.4 s. Exported files contain machine disks and login details; UI warns to keep them private.
- Machine exports/clones require the machine stopped; presets can be exported while running; preset creation supports Workbench and cached cloud images (ISO installer presets need the installer media).
- Recipe URL import allows plain http only for localhost; downloading and applying packs/apps still needs the running guest and internet/repositories; old recipe-unknown ids are listed and skipped.
- Role presets never overwrite existing starter files; switching roles leaves earlier role files in place and replaces wallpaper.svg/role.json.
- Automation API is off by default and binds 127.0.0.1 only; tests used raw Node HTTP requests; it was disabled again after verification.
- Shared-folder history is capped at 200 entries / 2 GB with 200 MB per file; conflicts files are normal synced files so the Linux copy travels back to Linux too.

### Gates and artifacts
- Gates: `npm ci` (39 packages) + `npm run build` (main JS 341.53 kB / 106.36 kB gzip) + `npm audit` 0 vulnerabilities; `cargo fmt --check` pass; `cargo clippy --all-targets -- -D warnings` pass; `cargo test` 141 passed / 0 failed / 1 ignored; ignored live vendor-checksum test passed in 5.33 s; `cargo audit --file src-tauri/Cargo.lock` 0 vulnerabilities (528 dependencies, 1729 advisories, exit 0); `python scripts/validate_catalog.py` 16/16 URLs OK; `python -m py_compile image/anyos-welcome.py image/anyos-tour.py src-tauri/agent/anyos-agent.py` pass; `python scripts/scan-secrets.py` 433 files, no secret-like content.
- Release app 0.15.0 (embedded frontend): What's New title `What is new in AnyOS 0.15.0` with 6 highlights (role presets, machine tools, setup recipes + automation API, conflict resolver, trash & versions, starter project templates) and `lastSeenVersion` 0.15.0; Library showed Recipes, Import and Machine tools button; Machine tools tabs Machine / Role & starter kit / Starter project and 6 templates; Distros 16 of 16 cards; Settings showed `AnyOS 0.15.0` twice and Local automation API Enable card; zero console errors.
- Local unsigned release artifacts: `AnyOS_0.15.0_x64-setup.exe` 13,859,030 B (`6e802bdd14770a97566e3f469178c5f4cdf0843dfd2351d9391c6970c0d0c51a`), `AnyOS_0.15.0_x64_en-US.msi` 15,331,328 B (`42559ecd2a45a1e8001873d77b4033ee3d27fc4341fb6e8b0018eff49d380ee6`), `anyos-build.exe` 2,148,864 B (`54f8fe54dda04b01958ffc818cf02b87c09cd5a5a4b8c584b194415ae50ee100`), `anyos.exe` 16,214,528 B (`6bb1cc32f1cf463a8064bc910503627e85dcfccfefe3949de8e02cddc55416a7`).
- Helper `%LOCALAPPDATA%\AnyOS\bin\anyos-build.exe` updated to 0.15.0 (previous 0.14.0 binary renamed `anyos-build-0.14.0.old.exe` while the MCP host held it); `doctor` ready (engine 11.2.0, WHPX, Workbench installed, Builder stopped); piped `build --project <temp node project> --json` returned exit 0 in 18.5 s (job `b-20270102-020026-0d4933`, 1 artifact `dist/out.txt` 30 B, SHA-256 `3435e28acfffea1cf484c059bfcf775525292088821b6073039bde0db8d1b07c`); builder stopped with `env stop --wait 60`.
- - Published release: commit `a9b904f` CI run `53195592530` passed; tag `v0.15.0` Release workflow run `53196324813` passed (Workbench image job 8m02s, installer/content job 11m51s); draft assets verified against `bootstrap.json` (1,190 B, SHA-256 `9baf865c...`) and `latest.json` (1,789 B, SHA-256 `2a822a7d...`); body replaced with v0.15.0 highlights; published 2027-01-01T21:00:41Z at <https://github.com/geethudinoyt/AnyOS/releases/tag/v0.15.0> with all 8 assets. Public manifests report 0.15.0 and all 8 public asset HEAD requests returned HTTP 200 with matching sizes. The CI-built 0.15.0 Workbench image was verified by manifest hash/size only and not booted locally; features were verified on the existing 0.8.0 Workbench overlay.

## v0.16.0: scheduled care, screenshots, permission review, tutorial VM, editors and offline action planner (2027-01-02)

Scope: seven Planned roadmap items - #7 resettable first-hour tutorial VM, #54 scheduled restore points + pre-action restore prompts, #68 auto-export guest screenshots into Pictures\AnyOS, #121 shared-folder read-only/two-way permission review, #129 VS Code/Cursor/Zed Remote-SSH helper, #138 scheduled project/config backups, #143 offline natural-language action planner. Checklist: **117 done / 0 partial / 33 planned** of 150.

### Backend
- `src-tauri/src/scheduled.rs` (new): 10-second background watcher (`scheduled::spawn_watcher`) running due jobs when `snapshot_schedule_minutes` / `backup_schedule_minutes` elapse; `is_due` treats 0 as off and a never-run job as due at the next tick; snapshot job saves `anyos-<stamp>-scheduled` restore points on stopped machines via `safety::create_restore_point` (running machines skipped) and writes `schedule-state.json`; backup job writes `AnyOS/Backups/scheduled/anyos-scheduled-<stamp>.zip` with `manifest.json`, `tools::build_config_file()` sanitized config, and `projects/<slug>/` shared files (skips `.git`, `node_modules`, `target`, cache dirs, files >100 MB and total >2 GB), retention `backup_keep`, audit `backup.scheduled`; commands `maintenance_status`, `run_scheduled_snapshot_now`, `run_scheduled_backup_now`; busy guard; unit tests for due math/slugs.
- `src-tauri/src/screenshots.rs` (new): `export_from_share` copies new/changed image files from `<share>/Screenshots` into `Pictures\AnyOS` preserving mtime, audit `screenshot.export`; `export_screenshots_now`, `screenshots_folder`; if Windows Controlled Folder Access blocks Rust writes, falls back to `powershell` Copy-Item + mtime + Move-Item and gives allow-AnyOS guidance when both are blocked. Hooked at the end of each sync tick when `screenshots_auto_export` is on; unit test for extension filtering and copy/skip behavior.
- `src-tauri/src/editors.rs` (new): detects VS Code (`code.cmd` under LOCALAPPDATA/ProgramFiles), Cursor and Zed; `remote_ssh_info`, `write_remote_ssh_config` (idempotent managed block in `~/.ssh/config`, other hosts preserved, one-time `config.anyos.bak`), `install_editor_remote_extension` (runs editor CLI `--install-extension ms-vscode-remote.remote-ssh --force`), `open_in_editor` (writes config, opens `ssh-remote+<alias>` remote path for VS Code/Cursor, `ssh://` URL for Zed); audit `editor.ssh_config`/`editor.extension`/`editor.open`; unit tests for block rendering/merge idempotency and alias slugs.
- `src-tauri/src/planner.rs` (new): deterministic offline parser `plan_with_context`, `plan_request`, `execute_action_plan`; recognized intents: Python web-server setup (Workbench + Developer role + FastAPI project), generic Workbench/distro machine by name with GB/vCPU parsing and cached-image check, tutorial, install apps from Apps catalog or packs on a running machine (stopped machine warning), apply role, restore point on a machine (running warning), backup now, unknown guidance. Fixed validated step kinds and parameters only; no shell commands from text; `PlanStep`/`ActionPlan`/`PlanResult`; no network/AI; 6 unit tests.
- `src-tauri/src/vm.rs`: new record fields `share_mode` (default `sync`, normalized `sync`/`readonly-linux`/`readonly-windows`) and `tutorial` (default false); commands `set_share_permissions` (save + audit `share.permissions` + sync nudge), `create_tutorial_vm` / `create_tutorial_vm_record` (reuse or create 4 GB/4 vCPU/40 GB Workbench machine named Try Linux - Tutorial with `tutorial` + `ephemeral` + Student role files, audit `vm.tutorial`); `create_vm_inner` initializes new fields; `backups.rs` restore record initializes them.
- `src-tauri/src/agent.rs`: sync loop enforces `share_mode`: `readonly-windows` pulls Linux copy over Windows edits/deletes and restores files after Windows delete/edited-delete; `readonly-linux` pushes Windows copy over Linux edits/deletes and restores files after Linux delete/edited-delete; new files on read-only side are ignored; normal/conflict modes unchanged; after each tick calls `screenshots::export_from_share(&host_dir, false)`.
- `src-tauri/src/settings.rs`: new fields `snapshot_schedule_minutes` (0), `backup_schedule_minutes` (0), `backup_keep` (5, 1-100), `screenshots_auto_export` (true), clamped on save.
- `src-tauri/src/fileshare.rs`: `install_guest_extras` now also installs `~/.local/bin/anyos-screenshot-sync` (Python watcher scanning `~/Pictures` every 2 s and copying new/changed images into `~/AnyOS/Screenshots`), its autostart `.desktop` file, and launches it when not running.
- `src-tauri/src/lib.rs`: registered `scheduled`, `screenshots`, `editors`, `planner` modules, commands and `scheduled::spawn_watcher()` in setup; `tools::build_config_file` made `pub(crate)`.

### Frontend
- `ScheduleCard.tsx` (new) + `Settings.tsx` Care & schedules section: restore-point schedule minutes, backup schedule minutes + keep count, Run now buttons, screenshot auto-export checkbox and folder button, scheduler status (last runs/notes, scheduled backup count/bytes/path, screenshots folder), 10 s status poll.
- `PlannerModal.tsx` (new) + `Library.tsx` Plan header buttons: request textarea, example chips, Propose steps, numbered plan with warnings/offline privacy note, Run plan, result messages; planner and tutorial lazy dialogs.
- `Library.tsx`: Tutorial header button (empty and populated Library) creates/reuses and starts the tutorial VM; tutorial card shows badge/note and a Reset tutorial button (stops then resets overlay); Plan button opens PlannerModal.
- `SharingTab.tsx`: Permissions review section with three radio options (Two-way, Windows read-only, Linux read-only), current-access summary, Save permissions calling `set_share_permissions`.
- `MachineToolsModal.tsx`: new Editors tab listing detected editors with Installed/Not found, Install Remote-SSH extension and Open in VS Code/Cursor/Zed buttons, folder target select, SSH config path/alias preview, Write/update SSH config and Open config folder.
- `TuneModal.tsx`: before applying resource/hardware/disk/perf/GPU changes to a stopped machine, native prompt "Save a restore point before this?"; Yes calls `create_restore_point` label "before changes" and continues; failure offers a continue prompt; No continues without a snapshot.
- `types.ts` / `lib/api.ts`: bindings and types for maintenance status/backups, editors/Remote-SSH, planner plans, tutorial, share permissions, screenshots; Settings fields; release notes/What's New v0.16.0; version fallbacks 0.16.0.

### Verified in the real debug app (bundled QEMU 11.2 + WHPX, Workbench My Linux PC)
- **#7 tutorial VM:** Library Tutorial created `Try Linux - Tutorial` with `tutorial: true`, `ephemeral: true`, role student, 4096 MB/4 vCPU/40 GB, Student starter files (README, study-plan, flashcards, notes, role.json, wallpaper.svg); agent health OK; stop; Library showed "Tutorial (resets on shutdown)" badge and Reset tutorial button; clicking Reset produced toast "Try Linux - Tutorial was reset to a clean disk (fresh 40 GB disk from workbench-0.8.0.qcow2)"; test VM deleted. Evidence `docs/media/v016-tutorial.jpg`, `v016-library-tutorial.jpg`.
- **#54/#138 schedulers + #54 prompt:** Settings Care & schedules UI set snapshot=1, backup=1, backup_keep=2 and saved; background watcher ran both automatically: `maintenance_status` showed last snapshot at 04:56:36Z "Saved 1 scheduled restore point (0 running machines skipped)" and last backup same time "Backed up 8 project file(s) from 1 machine(s) and all machine configs (4.3 KB)" path `C:\Users\asus\AnyOS\Backups\scheduled\anyos-scheduled-20270102-045637.zip`; restore points listed `anyos-20270102-045637-scheduled`; zip had 10 entries (`manifest.json`, `config.json`, `projects/my-linux-pc/...`), config had blank `guest_password`, no agent token/private key. Tune prompt on stopped My Linux PC: dialog "Save a restore point first?" with Yes/No; Yes created `anyos-...-before-changes` and applied USB off; second change with No applied USB on without adding a point; USB restored.
- **#68 screenshots:** guest extras created `~/.local/bin/anyos-screenshot-sync` and ran it (pid checked); PNG saved to guest `~/Pictures/anyos-shot-test.png` appeared in guest `~/AnyOS/Screenshots`, host share `Screenshots`, and `C:\Users\asus\Pictures\AnyOS\anyos-shot-test.png` (69 B). The test PC has Windows Controlled Folder Access enabled, which made direct Rust copies to Pictures fail with error 2; added PowerShell fallback confirmed by `export_screenshots_now` and automatic sync path; test files cleaned with PowerShell + guest SSH.
- **#121 share permissions:** UI Sharing -> Permissions review showed three modes and access summary; saved readonly-linux then back to sync via UI (vm.share_mode verified). Live sync matrix: with readonly-windows, host edit reverted to Linux copy, host delete restored, Linux edit pulled, Linux delete synced; with readonly-linux, guest edit reverted to host copy, guest delete restored, host edit pushed, host delete synced; restored two-way sync. Evidence `docs/media/v016-share-permissions.jpg`.
- **#129 editors:** Machine tools -> Editors showed VS Code Installed (CLI path), Cursor/Zed Not found; Write/update SSH config created `~/.ssh/config` with `Host anyos-my-linux-pc`, HostName 127.0.0.1, Port 54637, User anyos, IdentityFile `C:/Users/asus/AppData/Local/AnyOS/keys/id_ed25519`; Remote-SSH extension install command ran and `code --list-extensions` then showed `ms-vscode-remote.remote-ssh`, `ms-vscode-remote.remote-ssh-edit`, `ms-vscode.remote-explorer`; Open in VS Code launched an "AnyOS - Visual Studio Code" window. Test VS Code processes closed and test SSH config removed. Evidence `docs/media/v016-editors.jpg`.
- **#143 planner:** Library -> Plan proposed 3 steps for "Set up a Python web-server machine" and Run plan created Python Web Server (4 GB/4 vCPU/40 GB, role developer, Starter files + Projects/python-web-server with app/main.py); "Make a 4 GB Ubuntu machine" proposed Ubuntu Machine 4 GB/2 vCPU/20 GB with warning Ubuntu not downloaded; "Install Git and Meld on My Linux PC" ran both app install scripts and `list_installed_apps` returned `git,meld`; unknown request returned examples. Test VM/markers cleaned. Evidence `docs/media/v016-planner.jpg`.

### Honest notes / limits
- Scheduled restore points only apply to stopped machines: WHPX cannot save running CPU/RAM state safely, so running machines are skipped and picked up after shutdown. Minimum interval 1 minute is allowed for testing/advanced use; default is off.
- Scheduled backups skip heavy churn folders and files >100 MB (2 GB total cap) and keep the newest `backup_keep` zips; the config export has blank passwords and no tokens/keys but project files are copied as-is.
- Windows Controlled Folder Access blocks direct app writes (and deletes) in `Pictures` on this test PC; screenshot export uses a PowerShell copy fallback preserving timestamps. If both direct and shell copies are blocked, the error explains how to allow AnyOS.
- Read-only shared-folder modes ignore new files created on the read-only side and rewrite edits/deletes on existing files from the writer; switching back to two-way sync resumes normal behaviour.
- Tutorial uses the installed Workbench base image and resets on shutdown/Reset; it starts stopped and opens when started.
- VS Code was verified live; Cursor and Zed were not installed on this PC (detection and launch code paths exist). SSH config rewriting keeps other hosts; test config removed afterwards. Test VS Code extension remains installed on the dev machine.
- Planner is keyword-based and covers the documented intents only; newly created machines start stopped; missing cloud/ISO images or stopped machines for install produce warnings and disable Run plan.

### Gates and artifacts
- Gates: `npm ci` (39 packages) + `npm run build` (main JS 346.20 kB / 107.92 kB gzip) + `npm audit` 0 vulnerabilities; `cargo fmt --check` pass; `cargo clippy --all-targets -- -D warnings` pass; `cargo test` 154 passed / 0 failed / 1 ignored; ignored live vendor-checksum test passed in 5.40 s; `cargo audit --file src-tauri/Cargo.lock` exit 0, 0 vulnerabilities (528 dependencies, 1729 advisories); `python scripts/validate_catalog.py` 16/16 URLs OK; `python -m py_compile image/anyos-welcome.py image/anyos-tour.py src-tauri/agent/anyos-agent.py` pass; `python scripts/scan-secrets.py` 439 files, no secret-like content.
- Release app 0.16.0 (embedded frontend): What's New title `What is new in AnyOS 0.16.0` with 6 highlights (scheduled care, screenshots, permissions, tutorial, editors, planner) and `lastSeenVersion` 0.16.0; Library showed Tutorial/Plan/Recipes buttons; Plan modal showed 3 steps and privacy note; Settings showed Care & schedules card with restore/backup/screenshot fields and `AnyOS 0.16.0` twice; zero console errors.
- Local unsigned release artifacts: `AnyOS_0.16.0_x64-setup.exe` 13,922,693 B (`cd6d17c52dbb50f0def6125743e464f4379584d1767aa7f63a3c166246bcf8ce`), `AnyOS_0.16.0_x64_en-US.msi` 15,417,344 B (`eb55d4f7ccf457f84f05c21ef7d7c0997d5b5939a39630bd171a93da26d3cfbf`), `anyos-build.exe` 2,150,912 B (`18deefaaedd739e5bf5ebbcbf277e159c2246e91019be8370f7bbdf528e57be6`), `anyos.exe` 16,397,312 B (`b427e3a5cc674fb8431612af5987a9fbf347918a439a793cc93b46dcc3b5f51c`).
- Helper `%LOCALAPPDATA%\AnyOS\bin\anyos-build.exe` updated to 0.16.0 (previous 0.15.0 binary renamed `anyos-build-0.15.0.old.exe`); `doctor` ready (engine 11.2.0, WHPX, Workbench installed, Builder stopped); piped `build --project <temp node project> --json` returned exit 0 in 19.3 s (job `b-20270102-103726-8b5003`, 1 artifact `dist/out.txt` 30 B, SHA-256 `fc5839a109e313f7918df9b3fb69a9252b57b4b1313cfa0652230e9310f49adb`); builder stopped with `env stop --wait 60`.
- - Published release: commit `4da2840` CI run `53252329561` passed; tag `v0.16.0` Release workflow run `53252888606` passed (Workbench image job 7m22s, installer/content job 13m27s); draft assets verified against `bootstrap.json` (1,190 B, SHA-256 `9f0d7e9f...`) and `latest.json` (1,657 B, SHA-256 `906250c8...`); body replaced with v0.16.0 highlights; published 2027-01-02T05:40:01Z at <https://github.com/geethudinoyt/AnyOS/releases/tag/v0.16.0> with all 8 assets. Public manifests report 0.16.0 and all 8 public asset HEAD requests returned HTTP 200 with matching sizes. The CI-built 0.16.0 Workbench image was verified by manifest hash/size only and not booted locally; features were verified on the existing 0.8.0 Workbench overlay.

## Roadmap extension: 168 features (2027-01-02, docs only)

Adopted 18 new extension ideas as roadmap items 151-168 after checking that none duplicates the original 150 items. Updated `BUILD_LIST.md` (working checklist), `docs/ROADMAP.md` (extension table + summary counts), `README.md` (roadmap extension section + checklist reference), `docs/HANDOFF.md` and this file. No application code, dependencies, prompts, version numbers, tags or releases changed; the latest published release remains v0.16.0. Totals are now **168 total = 117 done / 0 partial / 51 planned** (150 core: 117 done / 33 planned; 18 extension: 0 done / 18 planned). Effort tags and honest feasibility notes are recorded per item; #156 (hibernate) and #159 (single-file snapshot restore) are explicitly marked for feasibility spikes first (WHPX cannot save running RAM today; ext4-in-qcow2 restore pairs with #158 rescue boot), and #167 (.test trusted certificates) needs an admin/certificate constraints check.
