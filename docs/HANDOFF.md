# AnyOS handoff and current progress

This file is the **resume point** for every new session. Read it first after
`git fetch origin` and `git log -5 --oneline`. Permanent delivery rules live in
[AGENTS.md](../AGENTS.md).

Last updated: 2027-01-01 (session continuing #36 distro verification after v0.12.0).

## Current state

- **Current release:** v0.12.0 at commit `9d911e8`, pushed to `origin/main`.
- **CI:** run `53089618315` passed all three jobs (Web, Catalog/agent/secrets, Rust).
- **GitHub Release:** not published yet for v0.12.0 at the time this note was
  written; the last published release is v0.8.0. Publishing v0.12.0 is the next
  required release step (see "Publishing the pending v0.12.0 release" below).
- **Roadmap:** 94 done / 4 partial / 52 planned of 150 (`BUILD_LIST.md`,
  `docs/ROADMAP.md`). Remaining partial items: #12 guest desktop tour, #44 VM
  hardware editor, #97 content rollback button, #100 crash recovery flow.
- **Next feature priority:** #36 "More verified desktop distros" (Fedora
  Workstation, Pop!_OS, Linux Mint, elementary, openSUSE Tumbleweed, CachyOS,
  Bazzite, Kali). Work started in this session; details below.

## Distro status (#36)

Current catalog in `src-tauri/catalog.json` has **9** entries:

| id | Kind | Notes |
| --- | --- | --- |
| `ubuntu-2404` | cloud | Ubuntu 24.04 LTS |
| `ubuntu-2604` | cloud | Ubuntu 26.04 LTS |
| `debian-13` | cloud | Debian 13 Trixie (Workbench base) |
| `fedora-45` | cloud | Fedora 45 Cloud; URL uses `mirrors.kernel.org`, which was unreachable from the test network on 2027-01-01 (catalog URL check 8/9; schema valid) |
| `alpine-323` | cloud | Alpine 3.23 |
| `rocky-9` | cloud | Rocky Linux 9 |
| `almalinux-9` | cloud | AlmaLinux 9 |
| `ubuntu-desktop-2404` | iso | Ubuntu Desktop 24.04.4 LTS |
| `linux-mint-22` | iso | Linux Mint 22 Cinnamon; **live boot verified 2027-01-01** (see session log) |

### #36 list: what is where

| Distro | In catalog? | This session's finding |
| --- | --- | --- |
| Linux Mint | Yes (`linux-mint-22`) | **Live boot verified 2027-01-01**: cached ISO (SHA-256 matched catalog) reused in the release app 0.12.0, VM created and started, booted to the Linux Mint 22 Cinnamon live desktop with the "Install Linux Mint" launcher and panel; guest agent correctly reported as not answering yet (ISO live session, before manual install). Test VM was stopped and deleted. |
| Fedora Workstation | **No** | Metadata verified 2027-01-01: `https://download.fedoraproject.org/pub/fedora/linux/releases/45/Workstation/x86_64/iso/Fedora-Workstation-Live-45-1.4.x86_64.iso`, 2,925,092,864 bytes, SHA-256 `68338c6bfe4f0d64151f2e47efe9f44a8855ad05b460e56b844fb3fa2c9a3beb` (official `Fedora-Workstation-45-1.4-x86_64-CHECKSUM`). |
| Pop!_OS | **No** (old `popos-2404` existed in commit `7ab9c4a`; stale URL) | Current Pop!_OS 24.04 build 29: `https://iso.pop-os.org/24.04/amd64/generic/29/pop-os_24.04_amd64_generic_29.iso`, 3,265,167,360 bytes, SHA-256 `49567ae95aedbfc0fd238893447df9b2dde3bc6eb7f28653257785a4a067d0b7` (official `SHA256SUMS`). Media assets already exist in `public/distros/popos-2404` and `distro-media.json`. |
| elementary OS | **No** | Official site is pay-what-you-can and returns expiring token URLs (`https://ams3.dl.elementary.io/download/<token>/elementaryos-8.1-stable-amd64.20260219.iso`); no stable direct URL found yet. Unresolved. |
| openSUSE Tumbleweed | **No** (old catalog had `opensuse-leap` cloud) | `https://download.opensuse.org/tumbleweed/iso/` timed out from this network; `https://mirrorcache-us.opensuse.org/tumbleweed/iso/` works. GNOME Live: `openSUSE-Tumbleweed-GNOME-Live-x86_64-Current.iso` 951,834,624 bytes, SHA-256 `72648445ac3a33143b42792a3648ed328f4caf045bb0f21e162eab23fd41419d` (snapshot 20261229). KDE Live: 1,067,102,208 bytes, SHA-256 `202182fba6b84a9797d86a2465c7ff35de14299abba99ce2ca9fcc1829e0c620`. NET: 309,329,920 bytes. |
| CachyOS | **No** | Latest listing folder 2026-11-23: `https://mirror.cachyos.org/ISO/desktop/261123/cachyos-desktop-linux-261123.iso`, 3,230,695,424 bytes, SHA-256 `bb9d4c4091ef6445e78f1a67052d9d3f22bdff2608f3b2e226bac99bb0b708ec`. |
| Bazzite | **No** | `https://download.bazzite.gg/bazzite-stable-live-amd64.iso`, 8,075,264,000 bytes, SHA-256 `d09e9db8d3feb1979b5ebd32ece460960033ff7672c4023d1215ef6ee37a7cc5` (official `.iso-CHECKSUM`). NVIDIA-open variant also exists (8,079,671,296 bytes). Very large (~7.7 GiB). |
| Kali | **No** (old `kali` existed in `7ab9c4a`) | Kali 2026.4 installer: `https://cdimage.kali.org/current/kali-linux-2026.4-installer-amd64.iso`, 4,912,717,824 bytes, SHA-256 `d5adef136e9d94ab207dd4d12418907b839692ceb759516cd2eeb65bef7da56e`. Netinst: 765,460,480 bytes, SHA-256 `8ea71439566a95a8eee88ee169ecef7e2b570c96d9298ee49a891c5256980006`. `kali-linux-2026.4-live-amd64.iso` returned 404 at `cdimage.kali.org/current/` even though listed in `SHA256SUMS`; check the listing before using. Media assets exist in `public/distros/kali`. |

No catalog entries or app features changed for distros yet in this session;
only metadata collection and the Linux Mint live boot verification were done.
The Mint verification does not complete #36 because the other seven distros
are still not in the catalog.

### Suggested order for the next session

1. Add and boot-test the smallest candidates first to keep downloads short:
   openSUSE Tumbleweed GNOME Live (~908 MB), Pop!_OS 24.04 (~3.0 GiB),
   Fedora Workstation 45 (~2.7 GiB), CachyOS (~3.0 GiB), Kali installer
   (~4.6 GiB), Bazzite (~7.5 GiB). elementary OS is blocked on a stable direct
   URL (its site uses expiring token links).
2. For each: add the `catalog.json` entry + `distro-meta.ts` metadata, run the
   live boot test from the cached image, mark `verified: true` only after the
   desktop/installer screen is actually seen.
3. Update `BUILD_LIST.md`, `docs/ROADMAP.md`, `docs/PLAN.md`, release notes,
   bump to v0.13.0, run the gates and publish the GitHub Release.

## Publishing the pending v0.12.0 release

Per `AGENTS.md`, v0.12.0 must get a GitHub Release. Once the docs commits for
this session are pushed, tag the latest commit and let the Release workflow do
the signed build:

```powershell
git tag v0.12.0
git push origin v0.12.0
gh run list --workflow release.yml --limit 3
```

The workflow creates a **draft** release with signed NSIS/MSI installers,
`.sig` files, `latest.json`, `anyos-engine-0.12.0.zip`,
`anyos-workbench-0.12.0.qcow2` and `bootstrap.json`. After it succeeds, check
the assets and publish with `gh release edit v0.12.0 --draft=false`, then write
the published URL/date and asset sizes/hashes into `docs/release.md` and update
this handoff.

## How to test a distro in AnyOS (resume recipe)

1. Check `git status` is clean and read this file.
2. Download the image directly into `%LOCALAPPDATA%\AnyOS\images\<filename>`
   (use a `.part` file and `curl.exe -L -C -`, then verify SHA-256 against
   `src-tauri/catalog.json`; move it into place). The app treats a matching
   cached image as **On this PC** and skips re-downloading.
   - For ISO images, expect the live desktop/installer; AnyOS cloud-init/agent
     automation applies automatically only to cloud images. Installing from an
     ISO is manual inside the guest, so a boot-to-desktop/installer check is the
     honest live verification for ISO entries unless the full install is done.
3. Start the debug UI and app:
   - `npm run dev -- --host 127.0.0.1` (Vite, kept in background)
   - `src-tauri\target\debug\anyos.exe` with
     `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9229`
   - Connect Playwright over CDP to `http://127.0.0.1:9229`; the app page is
     `contexts[0].pages[0]`. Do not wrap `async_playwright()` inside a
     `for` loop with `break` (that closes the connection); retry only the
     `connect_over_cdp` call.
   - `page.reload()` after HMR changes; a React hook-order error from live HMR
     is an artifact of hot edits, not a product bug.
4. Verify the catalog/detail UI shows the cached badge, then choose **Reuse
   cached**, answer the native confirmation with a dialog helper, fill the New
   virtual machine dialog, create the VM and start it. Screenshot the display
   canvas/UI to confirm boot. Stop and delete the temporary test VM and remove
   the test image if it should not stay cached.
5. New catalog entries need:
   - `src-tauri/catalog.json`: exact `size_mb` (bytes / 1,048,576, rounded up),
     SHA-256, memory/disk defaults, category/desktop/family/accent;
   - `src/data/distro-meta.ts`: difficulty, beginner, purposes and
     compatibility (CLOUD or ISO presets);
   - optional media via `node scripts/scrape-distros.mjs --only <id>`;
   - `verified: true` only after the live boot check passes.
6. Update `BUILD_LIST.md`, `docs/ROADMAP.md`, `docs/PLAN.md`, release notes and
   this handoff, run the gates in `AGENTS.md`, bump the app version for the next
   release (v0.13.0), commit, push, tag and publish.

## Session log (2027-01-01 continuation)

- Added permanent `AGENTS.md` milestone delivery rules.
- Pushed this handoff document.
- Metadata for the #36 distro candidates gathered (see table above).
- Linux Mint 22 live boot test **passed**: downloaded
  `https://mirrors.edge.kernel.org/linuxmint/stable/22/linuxmint-22-cinnamon-64bit.iso`
  (2,907,832,320 bytes; SHA-256
  `7a04b54830004e945c1eda6ed6ec8c57ff4b249de4b331bd021a849694f29b8f` matched
  the catalog). Reusing the cached image in the release app 0.12.0 opened the
  New virtual machine dialog ("Linux Mint 22 — Cinnamon"), and Create & Start
  booted the live Cinnamon desktop (Xfce-style panel, Linux Mint menu,
  Firefox, file manager, terminal, "Install Linux Mint" icon on the desktop).
  The Library card showed "Needs attention — Guest agent is not answering yet",
  which is expected for a live ISO before installation. The test VM was then
  stopped and deleted; the ISO remains in `%LOCALAPPDATA%\AnyOS\images` as a
  verified cached image for the next session.
- Machine state at pausing: release app, test VM and dev server stopped; no
  `anyos.exe` or `qemu-system-x86_64.exe` processes left. Only the usual
  `vms` folders for Workbench and the builder exist. The `workbench-0.8.0`
  image and the new Mint ISO are in the image cache; no temporary test files
  were left in shared folders.
