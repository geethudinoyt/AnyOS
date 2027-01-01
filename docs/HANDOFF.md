# AnyOS handoff and current progress

This file is the **resume point** for every new session. Read it first after
`git fetch origin` and `git log -5 --oneline`. Permanent delivery rules live in
[AGENTS.md](../AGENTS.md).

Last updated: 2027-01-01 (v0.13.0 distro milestone: six more verified desktops, UEFI boot, release publishing).

## Current state

- **Current release:** v0.13.0 — code at commit `3f86661` on `main`; annotated
  tag `v0.13.0` points at that commit and the GitHub Release is **published**
  at <https://github.com/geethudinoyt/AnyOS/releases/tag/v0.13.0> (published
  2027-01-01T16:34:13Z, Release workflow `53164341010`). It advances #36 (More
  verified desktop distros) from Planned to **Partial** (7 of 8 verified), adds
  automatic UEFI (OVMF pflash) boot for UEFI-only ISOs such as Bazzite, and adds
  Gaming and Security distro purposes/categories plus clearer boot hints.
- **CI:** code run `53163579962` passed all three jobs on `main` at `3f86661`
  (Rust tests/lints, Web build, Catalog/agent/secret checks). The docs-only
  release-record commit `7d58768` also passed all three jobs in CI run
  `53166889816`. The final handoff-note commit on top only updates this file;
  confirm its latest CI on `main` with `gh run list --repo geethudinoyt/AnyOS`.
- **Previous release:** v0.12.0 is published at
  <https://github.com/geethudinoyt/AnyOS/releases/tag/v0.12.0> (tag `v0.12.0`
  on commit `47dfc2f`, Release workflow `53091607504`).
- **Roadmap:** 94 done / **5 partial** / 51 planned of 150 (`BUILD_LIST.md`,
  `docs/ROADMAP.md`). Partial items: #12 guest desktop tour, #36 verified
  distros (7/8; elementary OS pending), #44 VM hardware editor, #97 content
  rollback button, #100 crash recovery flow.
- **Next feature priorities:** finish #36 once a stable direct elementary OS
  ISO URL exists (or drop it from the list with the team's agreement), then
  pick from the planned items in `BUILD_LIST.md` (for example #41 image
  library manager, #43 VM clone/export, #54 scheduled snapshots, #65 conflict
  resolver, #84 fast-start snapshot, #107 storage alerts before downloads).

## What shipped in v0.13.0

### Catalog: 15 distros total (6 new, all boot-tested)

| id | Version / desktop | Image bytes | SHA-256 | Live result |
| --- | --- | ---: | --- | --- |
| `opensuse-tumbleweed` | GNOME Live | 1,315,579,904 | `72648445ac3a33143b42792a3648ed328f4caf045bb0f21e162eab23fd41419d` | GNOME live desktop + “Ahoy, this is openSUSE” welcome tour, dock |
| `fedora-workstation-45` | 45 / GNOME | 2,925,092,864 | `68338c6bfe4f0d64151f2e47efe9f44a8855ad05b460e56b844fb3fa2c9a3beb` | GRUB 2.12 -> Anaconda “Fedora Linux 45 (Workstation Edition) installation”; auto-install completed storage + software steps and reached “Installing boot loader” |
| `popos-2404` | 24.04 / COSMIC | 3,265,167,360 | `49567ae95aedbfc0fd238893447df9b2dde3bc6eb7f28653257785a4a067d0b7` | COSMIC live desktop + “Install Pop!_OS 24.04 LTS” language window |
| `cachyos` | 261123 / KDE Plasma | 3,230,695,424 | `bb9d4c4091ef6445e78f1a67052d9d3f22bdff2608f3b2e226bac99bb0b708ec` | KDE Plasma live desktop + CachyOS Hello |
| `bazzite` | Stable / KDE Plasma, **UEFI** | 8,075,264,000 | `d09e9db8d3feb1979b5ebd32ece460960033ff7672c4023d1215ef6ee37a7cc5` | KDE Plasma desktop + Bazzite Portal + “Install to Hard Drive”; wallpaper shows “UEFI: YES” |
| `kali` | 2026.4 installer / Xfce | 4,912,717,824 | `d5adef136e9d94ab207dd4d12418907b839692ceb759516cd2eeb65bef7da56e` | Text-mode Debian installer language-selection screen |
| `linux-mint-22` | 22 / Cinnamon | 2,907,832,320 | `7a04b54830004e945c1eda6ed6ec8c57ff4b249de4b331bd021a849694f29b8f` | Verified earlier on v0.12.0: Cinnamon live desktop + “Install Linux Mint” icon |

Evidence screenshots: `docs/media/v013-opensuse-tumbleweed.jpg`,
`v013-fedora-workstation-45.jpg`, `v013-popos-2404.jpg`, `v013-cachyos.jpg`,
`v013-bazzite.jpg`, `v013-kali.jpg`.

Honest gaps:
- **elementary OS** is the only one of the eight #36 names still missing. Its
  official site only offers expiring token download links
  (`https://ams3.dl.elementary.io/download/<token>/elementaryos-8.1-stable-amd64.20260219.iso`);
  GitHub releases carry no ISO assets. #36 therefore stays Partial.
- Fedora Workstation 45 was observed in its installer; the installed desktop
  was not reached inside the test window.
- Live/installer ISO sessions still show “Guest agent is not answering yet”
  until an OS is installed in the VM.

### UEFI boot support (needed for Bazzite)

- Bazzite's first boot failed under SeaBIOS with `Could not read from CDROM
  (code 0003)` / `No bootable device`: the ISO has no legacy BIOS boot entry.
- `src-tauri/catalog.json` entry `bazzite` has `"firmware": "uefi"`.
- `src-tauri/src/catalog.rs` `Distro.firmware` (default empty);
  `CreateVmRequest.firmware` optional -> `VmRecord.firmware` (default empty)
  through `vm.rs`; `firmware_mode()` normalizes case-insensitive `uefi`.
- `start_vm` maps `share/edk2-x86_64-code.fd` from the portable engine as
  read-only QEMU pflash (`-drive if=pflash,format=raw,readonly=on,file=...`)
  when `firmware == "uefi"` and an ISO is attached; a missing firmware file
  returns a clear “Repair the engine in Settings” error. Legacy records and
  all other images keep SeaBIOS.
- UI: Catalog cards show a `UEFI` badge, distro details show `UEFI boot`, and
  the New virtual machine dialog distinguishes live desktop, installer ISO
  (Kali, Fedora Workstation) and UEFI live image (Bazzite).
- Unit test `uefi_firmware_mode_is_normalized_and_legacy_records_use_bios`
  covers normalization, legacy record default and the Bazzite catalog entry.

### Other UI/catalog changes

- `src/data/distro-meta.ts`: metadata for all six new entries; purposes add
  **Gaming** and **Security**.
- `src/data/distro-facts.ts`: fact cards for openSUSE Tumbleweed, Fedora
  Workstation, CachyOS and Bazzite (Pop!_OS and Kali already existed).
- `src/data/distro-media.json`, `public/distros/cachyos/logo.svg` (Simple
  Icons), `public/distros/bazzite/logo.svg` (official site icon),
  `src/lib/media.ts`: media aliases for Fedora Workstation -> `fedora-42`,
  openSUSE Tumbleweed -> `opensuse-leap`, docs links for the new entries.
- `src/components/WhatsNewModal.tsx`, `src/data/release-notes.ts`: v0.13.0
  tour and release notes. Version 0.13.0 is applied across `package.json`,
  `package-lock.json`, `src-tauri/Cargo.toml`, `Cargo.lock`,
  `src-tauri/tauri.conf.json`, in-app fallbacks, `scripts/build-workbench.sh`
  and `.github/workflows/release.yml` (including updater notes).

### Verified checks (real debug app, bundled QEMU 11.2 + WHPX)

- Catalog page: “15 operating systems, one click each”, 15 of 15 cards.
- Filters: Purpose Gaming -> Pop!_OS, CachyOS, Bazzite (3); Purpose Security
  -> Kali (1); categories Performance -> CachyOS, Gaming -> Bazzite, Security
  -> Kali. Bazzite card contains `UEFI`; detail page contains `UEFI boot`,
  the Bazzite fact tagline and a Documentation link.
- Each new image was placed in `%LOCALAPPDATA%\AnyOS\images`, matched the
  catalog SHA-256, showed **On this PC**, and was started through the real UI:
  Distros -> Reuse cached -> native `Reuse cached Linux image` dialog answered
  Yes -> New virtual machine -> Create & Start -> first-open role launcher
  “Skip for now” -> noVNC display. Test VMs were stopped/deleted afterwards.
  Note: the cached-image SHA-256 verification can take 30-100 s before the New
  virtual machine dialog appears (3-8 GB files in a debug build).
- Release app 0.13.0 (embedded frontend): What's New title `What is new in
  AnyOS 0.13.0` with 5 tailored highlights and `lastSeenVersion` saved as
  0.13.0; Distros 15 of 15 with Bazzite UEFI badge; Settings shows `AnyOS
  0.13.0` twice; zero console errors.

### Gates and artifacts

- `npm ci` (39 packages), `npm run build` (main JS 329.46 kB / 102.37 kB
  gzip), `npm audit` 0 vulnerabilities.
- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` pass.
- `cargo test` 124 passed / 0 failed / 1 ignored; the ignored live vendor
  checksum test passes (`--ignored`, 13.33 s).
- `cargo audit --file src-tauri/Cargo.lock`: 0 vulnerabilities (528 crate
  dependencies, 1728 advisories; cargo-audit 0.23.0 installed to
  `C:\Users\asus\.cargo\bin`).
- `python scripts/validate_catalog.py`: 15/15 URLs HTTP 200, schema valid.
- `python -m py_compile image/anyos-welcome.py` pass;
  `python scripts/scan-secrets.py`: 399 files, no secret-like content.
- Local unsigned builds (`createUpdaterArtifacts: false` override):
  - `AnyOS_0.13.0_x64-setup.exe` 13,707,406 B, SHA-256
    `7d8418ae3b16e274804ecdeb3f074cd9a570e61c363e2c8536fd9b3cb058816b`
  - `AnyOS_0.13.0_x64_en-US.msi` 15,126,528 B, SHA-256
    `990a6892c584d48f51049d7f21da8531e8ed72c8cdc98493f33334c91b7a426f`
  - `anyos-build.exe` 2,144,256 B, SHA-256
    `ee4b1b3e904d6629b5d89606b345583b1ed4b3a6be15a3b76b8321ea07356a7a`
  - `anyos.exe` 15,771,648 B, SHA-256
    `0be1961f63eb312136c7d0481cab0b82213e629a9b5e987287f0345990ee967a`
- Helper `%LOCALAPPDATA%\AnyOS\bin\anyos-build.exe` updated to 0.13.0 (the
  previous 0.12.0 binary was renamed to `anyos-build-0.12.0.old.exe` while the
  MCP host held it open). `doctor` reports ready; piped `build --project
  <temp node project> --json` returned exit 0 in 18.9 s with JSON (job
  `b-20270101-213703-7a96fa`, 1 artifact `dist/out.txt`, 30 B). Builder VM was
  stopped with `env stop --wait 60`.

## Release publishing status (v0.13.0)

- **v0.13.0 is published.** Release workflow run `53164341010` passed for tag
  `v0.13.0` (Workbench image job 6m29s, installer/content job 12m16s).
- The draft release had all 8 assets. `bootstrap.json` (1,190 B, SHA-256
  `83c105b7ca4e2269cd377452356e86e828f39a8198ad40fe39de97d63c1d7d21`) reported
  version 0.13.0 with engine SHA-256 `8ffa57450aa8098450eb9ec3d0d1f410033f0a7dace945c27461684330bfed35`
  (88,318,756 B) and workbench SHA-256 `97ae660b8d639e0ee2ae89c3c06ebc1e121aa5ce35b7c0644ff4a6ddf96bf84a`
  (1,974,212,096 B), matching the GitHub asset digests. `latest.json` (1,657 B,
  SHA-256 `c0089ea408340fa47319248d6699c31eddd151f3f093c50bb495516abf9367a0`)
  reported 0.13.0 and both signed Windows updater platforms.
- The release notes/body were replaced with the v0.13.0 highlights and the
  draft was published with `gh release edit v0.13.0 --draft=false` on
  2027-01-01T16:34:13Z. Published assets: signed NSIS setup
  `AnyOS_0.13.0_x64-setup.exe` (15,145,277 B) + `.sig` (436 B), MSI
  `AnyOS_0.13.0_x64_en-US.msi` (17,563,648 B) + `.sig` (436 B), engine zip,
  Workbench qcow2, `bootstrap.json` and `latest.json`; hashes are in
  `docs/release.md`.
- Post-publish checks passed: `/releases/latest/download/latest.json` and
  `bootstrap.json` return HTTP 200 and report 0.13.0; HEAD requests for all
  eight assets under `/releases/download/v0.13.0/` return HTTP 200 with
  matching `Content-Length`.
- Honest note: the 0.13.0 Workbench image was built and published by CI and
  verified by manifest hash + asset size; it was not booted locally in this
  session (the already-cached 0.8.0 Workbench stayed in the local data dir).
- **Next version rule:** per `AGENTS.md`, the next milestone bumps to v0.14.0
  and must be tagged and published the same way.

## Previous release (v0.12.0) status

- **Published:** <https://github.com/geethudinoyt/AnyOS/releases/tag/v0.12.0>
  on 2027-01-01T05:20:38Z, Release workflow `53091607504`, 8 assets with
  signed NSIS/MSI installers, `.sig` files, `latest.json`, `bootstrap.json`,
  `anyos-engine-0.12.0.zip`, `anyos-workbench-0.12.0.qcow2`.
- Construction note: its first tag run failed on the rolling Debian cloud
  image hash; fixed in `47dfc2f` by verifying against Debian's current
  `SHA512SUMS`, then the tag was recreated.

## How to test a distro in AnyOS (resume recipe)

1. Check `git status` is clean and read this file.
2. Download the image directly into `%LOCALAPPDATA%\AnyOS\images\<catalog
   filename>` with `curl.exe -L -C -` into a `.part` file, verify SHA-256
   against `src-tauri/catalog.json`, then rename into place. The app treats a
   matching cached file as **On this PC** and skips downloading. Use
   `docs/release.md`/vendor checksum files for the official URL. For test
   speed use a nearby mirror with the exact same file (our 2027-01-01 run
   used `mirrors.dotsrc.org` for openSUSE and Fedora, `iso.pop-os.org`,
   `mirror.cachyos.org`, `download.bazzite.gg`, `cdimage.kali.org`), but keep
   the catalog URL on the official stable endpoint.
3. Start the debug UI and app:
   - `npm run dev -- --host 127.0.0.1` (Vite, background)
   - `src-tauri\target\debug\anyos.exe` built with
     `cargo build --manifest-path src-tauri/Cargo.toml` and launched with
     `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9229`
   - Connect Playwright over CDP to `http://127.0.0.1:9229`;
     `browser.contexts()[0].pages()[0]` is the app.
   - Cargo toolchain lives in this environment behind
     `RUSTUP_HOME=C:\Users\asus\.rustup`, `CARGO_HOME=C:\Users\asus\.cargo`,
     `PATH=C:\Users\asus\.cargo\bin;...` (the default env vars point at
     `D:\games\rih-dev` and have no toolchain).
4. The cached-image confirmation is a native Windows dialog with buttons
   `&Yes|&No` titled `Reuse cached Linux image` (not OK/Cancel). A small
   Win32 helper that polls `#32770` windows and posts `BM_CLICK` to the Yes
   button works well. After Yes, verification takes 30-100 s (SHA-256 of the
   cache file) before `New virtual machine` opens. Click **Create & Start**;
   the first-open role launcher (“What do you want to do?”) appears over the
   display, so click **Skip for now** before expecting the noVNC canvas.
5. Capture the noVNC display canvas at intervals and inspect the final frame.
   Clean up through Tauri invokes (`stop_vm`, `delete_vm`) and reload the page.
   Leave no test VM or QEMU process running.
6. New catalog entries need:
   - `src-tauri/catalog.json`: exact `size_mb` (bytes / 1,048,576, rounded up),
     SHA-256, RAM/disk defaults, category/desktop/family/accent, and
     `"firmware": "uefi"` only for UEFI-only ISOs;
   - `src/data/distro-meta.ts`: difficulty, beginner, purposes, compatibility;
   - `src/data/distro-facts.ts`: tagline, highlights, package manager, release
     model, architecture, installer, init;
   - optional media via `src/data/distro-media.json` + `public/distros/<id>/`
     (or a `MEDIA_ALIASES` entry);
   - `verified: true` only after the live boot check passes.
7. Update `BUILD_LIST.md`, `docs/ROADMAP.md`, `docs/PLAN.md`, release notes,
   `docs/release.md` and this handoff; run the gates in `AGENTS.md`; bump the
   version for the next release; commit, push, tag and publish.

## Session log (2027-01-01, v0.13.0 distro milestone)

- Downloaded openSUSE Tumbleweed GNOME Live, Pop!_OS 24.04 build 29, Fedora
  Workstation 45, CachyOS 261123, Bazzite Stable and Kali Linux 2026.4 into
  the local image cache; every SHA-256 matched the official catalog value.
- Added the six catalog entries, metadata, facts, docs links and media.
- Boot-tested each image through the real debug UI; recorded evidence in
  `docs/media/v013-*.jpg`. Bazzite exposed the missing UEFI path; implemented
  OVMF pflash boot (`firmware: "uefi"`) and re-verified Bazzite to desktop.
- Ran all gates and local unsigned release builds; recorded hashes above and
  in `docs/release.md`.
- Verified the release app (What's New 0.13.0, 15-distro catalog with UEFI
  badge, Settings 0.13.0, zero console errors), rebuilt and installed the
  0.13.0 helper and ran the piped build test.
- Pushed commit `3f86661` to `main`; CI run `53163579962` passed all three
  jobs. Pushed tag `v0.13.0`; Release run `53164341010` passed (Workbench
  6m29s, installer/content 12m16s). Draft assets and manifests were verified,
  the body was replaced with the v0.13.0 highlights, and the release was
  published on 2027-01-01T16:34:13Z. Public manifest and HEAD checks for all
  eight assets passed. `docs/release.md`, `README.md`, `docs/PLAN.md` and this
  handoff were updated with the published record and pushed as the docs
  follow-up commit (CI run recorded below).

## Machine state at pausing

- The release app, debug app, dev server, all test VMs, AnyOS Builder and
  `qemu-system-x86_64.exe` are stopped; no `anyos.exe` or QEMU process is
  running.
- The `AnyOS Builder` and `My Linux PC` VM folders remain as usual under
  `%LOCALAPPDATA%\AnyOS\vms`; only test VMs created for this milestone were
  deleted (all `Test …` VMs removed).
- The six large test ISOs downloaded for this milestone (openSUSE, Fedora,
  Pop!_OS, CachyOS, Bazzite, Kali) were deleted from
  `%LOCALAPPDATA%\AnyOS\images` after verification to leave the machine clean.
  The earlier Mint ISO (`linuxmint-22-cinnamon-64bit.iso`), the cached
  `workbench-0.8.0.qcow2` base and `workbench.current` remain. The image cache
  is not part of the repo.
- The old helper binary `%LOCALAPPDATA%\AnyOS\bin\anyos-build-0.12.0.old.exe`
  is safe to delete after the next full restart (it was held open by the MCP
  host during replacement); `anyos-build.exe` is 0.13.0.
- Temp Playwright scripts/screenshots and the downloaded manifest verification
  copies live under `C:\Users\asus\AppData\Local\Temp\opencode` and are not
  part of the repo.

## Docs follow-up

- Docs-only commit `7d58768` ("docs(release): record published v0.13.0
  release, assets and verification") updated `README.md`, `docs/release.md`,
  `docs/PLAN.md` and this handoff with the published release record.
- CI run `53166889816` passed all three jobs on `7d58768` (Rust tests/lints,
  Web build, Catalog/agent/secret checks).
- A final handoff-only commit updates this section with those references; its
  own CI is the latest run on `main` and does not change any code or the
  published `v0.13.0` tag/release (the tag remains at `3f86661`).
