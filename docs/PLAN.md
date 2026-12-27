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
  logical work area (shrinking on 1366?768@125% / 1080p@150% instead of opening off-screen); min
  window is 900?560. Added responsive breakpoints at 1120/1020/940px width and 700px height,
  raised `--text-3` contrast, added global `:focus-visible` rings, reduced-motion override,
  high-contrast token fallback, text selection for page content, dialog roles, aria-labels on
  icon-only controls, aria-live for progress/log/toasts, Space/Enter keyboard handling for
  cards/screenshots and proper roles/labels on search, selects, ranges and progress bars.
  Mock-backed browser audit across 7 screens at 900?560, 1024?640, 1280?720 and 1440?900 found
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
PulseAudio/PipeWire/ALSA tools ? only `libpulse0` and the Xfce panel plugin. Even when an HDA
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
