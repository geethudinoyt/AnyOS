# AnyOS handoff and current progress

This file is the **resume point** for every new session. Read it first after
`git fetch origin` and `git log -5 --oneline`. Permanent delivery rules live in
[AGENTS.md](../AGENTS.md).

Last updated: 2027-01-01 (v0.14.0: all partial items completed + image library + pre-download storage checks).

## Current state

- **Current release:** v0.14.0 - code at commit `762629c` on `main`; annotated
  tag `v0.14.0` points at that commit and the GitHub Release is **published**
  at <https://github.com/geethudinoyt/AnyOS/releases/tag/v0.14.0> (published
  2027-01-01T18:50:34Z, Release workflow `53180677380`). It completes **every
  Partial roadmap item** (#12, #36, #44, #97, #100), ships two Planned storage
  items (#41, #107), and leaves **no Partial items**.
- **CI:** code run `53179871553` passed all three jobs on `main` at `762629c`
  (Rust tests/lints, Web build, Catalog/agent/secret checks). The docs-only
  release-record commit `203a3d6` also passed all three jobs in CI run
  `53183548019`. The final handoff-note commit on top only updates this file;
  confirm its latest CI on `main` with `gh run list --repo geethudinoyt/AnyOS`.
- **Roadmap:** **101 done / 0 partial / 49 planned** of 150 (`BUILD_LIST.md`,
  `docs/ROADMAP.md`).
- **Previous release:** v0.13.0 is published at
  <https://github.com/geethudinoyt/AnyOS/releases/tag/v0.13.0> (tag `v0.13.0`
  on commit `3f86661`, Release workflow `53164341010`, published
  2027-01-01T16:34:13Z).
- **Next feature priorities (all Planned now):** pick from the 49 remaining
  items in `BUILD_LIST.md` — strong candidates are #43 VM clone/rename/export,
  #47 USB passthrough, #52 network mode picker, #54 scheduled snapshots +
  pre-action restore prompts, #65 shared-folder conflict resolver UI, #66
  shared-folder trash/version history, #84 fast-start snapshot, #113 encrypted
  VM disks, #127 CLI companion, #139 local automation API.
- **Owner decision recorded this session:** elementary OS was **replaced by
  Zorin OS 18.2 Core** in #36 with the owner's explicit approval (via the
  question prompt) because elementary's official site now only issues expiring
  token links and no stable direct HTTPS ISO URL works.

## What shipped in v0.14.0

| # | Item | What shipped + live verification |
| --- | --- | --- |
| 12 | Dismissible desktop tour on first Xfce login | New `image/anyos-tour.py` + `image/anyos-tour-launcher.desktop`, installed/updated over SSH by `onboarding::install_guest_checklist` and baked into new Workbench images. `anyos-welcome --once` shows the checklist and launches `anyos-tour --once` after 650 ms; four steps outline the Applications menu (menu, Terminal, Files) and Start Here icon with four always-on-top borderless highlight strips; Finish/Skip state in `~/.config/anyos/tour.json`; checklist has "Take the desktop tour" and Desktop/Applications launcher reopens with `--reset`. Checklist now opens at `x=120,y=56` so the desktop icon column stays visible. Verified live on Workbench: auto-start, steps 1-4, highlight frames, Finish (`finished_as: done`), Escape skip (`finished_as: skipped`), third `--once` run exited immediately, no lingering process. Evidence `docs/media/v014-tour-step1.jpg`, `v014-tour-step4.jpg`. |
| 36 | 8 verified desktop distros | **Zorin OS 18.2 Core** (`zorin-18`, 4,227,858,432 B, SHA-256 `af074bb908490b31a9ccb0ae728b77a0928c8b53b35d0a527e772c94b01bbeac`, `https://mirrors.edge.kernel.org/zorinos-isos/18/Zorin-OS-18.2-Core-64-bit.iso`) added with meta/facts/media aliases/docs; booted in the debug app via Reuse cached -> Create & Start -> noVNC to its live desktop wallpaper and "Install / Try Zorin OS" welcome window. All 8 named distros are now verified (Mint, openSUSE, Fedora Workstation, Pop!_OS, CachyOS, Bazzite, Kali, Zorin). Evidence `docs/media/v014-zorin-18.jpg`. |
| 41 | Image library manager | New `src-tauri/src/imagelib.rs`: `list_image_library`, `verify_cached_image`, `rename_cached_image`, `delete_cached_image`, `download_preflight`; new `ImageLibraryModal.tsx` opened from Settings -> Storage -> Manage images and Distros -> Image library. Shows total/free space, catalog identity, owning machines, Verify, Rename/Delete unused, Re-download catalog images, in-use lock. Verified live: fake Alpine caught as "Checksum mismatch!", test image renamed/deleted, real Alpine re-downloaded (159.4 MB) from catalog URL, genuine Zorin ISO verified SHA-256 in 72.9 s, Workbench base locked when in use. Evidence `docs/media/v014-image-library.jpg`. |
| 44 | VM hardware editor while stopped | Tune adds Network adapter (Virtio / Intel e1000e) + USB controller (xHCI + tablet) alongside RAM/vCPU/disk/display; record fields `mac_address` (random per new VM), `network_model`, `usb_enabled`; QEMU chooses `virtio-net-pci`/`e1000e`, optional `mac=`, conditional `qemu-xhci` + `usb-tablet`. Verified live: baseline Virtio + xHCI -> USB off removed xHCI while network worked; e1000e appeared as `Intel Corporation 82574L Gigabit Network Connection` with SSH healthy; restored Virtio + USB. Evidence `docs/media/v014-tune-hardware.jpg`. |
| 97 | Content update progress dialog + rollback | `bootstrap_install_update` snapshots current manifest/markers/Workbench pointer before touching files; new `bootstrap_rollback_info` + `bootstrap_rollback_content` commands; `SelfCare.tsx` shows a modal Content update progress dialog and a Roll back last content update row + confirmation + rollback progress. Rollback is one-way: swaps engine dir / Workbench pointer / markers / cached manifest back, removes newer engine copy + snapshot files, keeps newer Workbench image, appends history, audits `content.rollback`. Verified live with a local debug manifest serving a tiny valid qcow2 as Workbench 0.14.0-test: progress dialog, update, rollback confirmation, rollback progress, restored pointer/markers/manifest to 0.8.0, rollback row gone, update re-offered; unit tests cover Workbench and engine rollback. Evidence `docs/media/v014-content-progress.jpg`, `v014-content-rollback.jpg`. |
| 100 | Crash recovery with logs | `VmView.crashed` = stale pid + not running + not builder; `crash_report(id)` (summary + error hint + disk presence + emulator/console log tails) and `dismiss_crash(id)`; new `CrashRecoveryModal.tsx` rendered from App with logs/copy/restart/dismiss. Verified live: started My Linux PC, killed its QEMU process, crash dialog appeared (1,335 char emulator log + 4,196 char console log, "Disk intact"), Restart & reopen display brought the VM back and reopened the display. Unit test covers crash detection. Evidence `docs/media/v014-crash-logs.jpg`. |
| 107 | Storage alerts before downloads + one-click cleanup | `download_preflight(size_bytes)` checks image + 1 GB headroom (debug-only `fake-disk-free-mb.txt` override for tests); Catalog/Distro Get runs the check before the native confirm and opens new `DownloadSpaceModal.tsx` when short: exact shortfall, free/needed bar, safe cleanup candidates with checkboxes, one-click "Free X & continue", rescan when still short, proceeds to the normal confirm when enough. Verified live: simulated 500 MB -> Fedora Workstation 45 alert ("needs about 3.7 GB... only 0.5 GB is free"), freed 8 MB dummies -> "still needs about 3.24 GB more"; simulated 20 GB + 4 MB dummy -> "Freed 4.0 MB - enough room", alert closed and native confirm opened (answered No; no image downloaded; Zorin/Mint/qemu.previous untouched). Evidence `docs/media/v014-storage-alert.jpg`. |

### Honest notes / limits

- Content rollback needs snapshot files created by a 0.14.0+ content update;
  installs that have never installed such an update show no rollback row. The
  live check used a local test manifest (no production content update downloaded).
- Image verification reads the entire file: Zorin's 4.0 GB ISO took 72.9 s in a
  debug build (spinner shown).
- Crash recovery restarts the machine after an unexpected emulator exit (disk
  kept); a dead QEMU process cannot stay alive. Renderer reloads leave the
  separate QEMU process running and use existing display reconnect.
- Low-storage alert was tested with the debug-only simulated free-space file,
  not by filling the real drive; real cleanup-delete and native confirmation
  were exercised.
- The original edit-MAC idea was dropped after a live test showed changing a
  cloud image's MAC broke its MAC-matched netplan networking; the shipped
  network hardware editor selects the adapter model while keeping the hardware
  address stable.

### Gates and local artifacts (v0.14.0)

- `npm ci` (39 packages), `npm run build` (main JS 336.47 kB / 104.51 kB gzip),
  `npm audit` 0 vulnerabilities.
- `cargo fmt --check` pass; `cargo clippy --all-targets -- -D warnings` pass.
- `cargo test` 130 passed / 0 failed / 1 ignored; ignored live vendor-checksum
  test passed in 5.03 s.
- `cargo audit --file src-tauri/Cargo.lock`: 0 vulnerabilities (528 crate
  dependencies, 1728 advisories; cargo-audit 0.23.0 installed in
  `C:\Users\asus\.cargo\bin`).
- `python scripts/validate_catalog.py`: 16/16 URLs OK (15 HTTP 200, Fedora
  Workstation 206); schema valid.
- `python -m py_compile image/anyos-welcome.py image/anyos-tour.py
  src-tauri/agent/anyos-agent.py` pass; `python scripts/scan-secrets.py`: 414
  files, no secret-like content.
- Local unsigned builds: `AnyOS_0.14.0_x64-setup.exe` 13,741,596 B (`1ae35a0ed4cd140acf696cc1115352d635613c66491a021da4f2aa44a2831bd9`), `AnyOS_0.14.0_x64_en-US.msi` 15,171,584 B (`58e37a85ef66c42edf11143ed5399118ac61e5d6e5a5c75a3e651bf6d6a0f18e`), `anyos-build.exe` 2,148,352 B (`e48966575af7bc9baa5f6c5d14b65f43e719ae2e988369195ae1dbadc024f1a2`), `anyos.exe` 15,862,272 B (`fe5bbb4e75c37ce285f4874b9540e2487337ad188c5d3bf8c2dc6b00577e916f`).
- Release app 0.14.0 (embedded frontend) verified: What's New 0.14.0 with 6 highlights and `lastSeenVersion` 0.14.0; Distros 16/16 with Zorin card; Image library modal from Distros showed "8.49 GB in 3 images | 150.66 GB free"; Settings showed AnyOS 0.14.0 twice + Image library row; zero console errors.
- Helper `%LOCALAPPDATA%\AnyOS\bin\anyos-build.exe` updated to 0.14.0 (old 0.13.0 binary renamed to `anyos-build-0.13.0.old.exe` while the MCP host held it); `doctor` ready; piped `build --project <temp node project> --json` returned exit 0 in 18.4 s (job `b-20270101-235105-386814`, artifact `dist/out.txt` 30 B, SHA-256 `45987900a28b5ba5fb0185cfef92ac24a9ee8262f0de11d9125f5b217c6ff403`); builder stopped via `env stop --wait 60`.

## Release publishing status (v0.14.0)

- **v0.14.0 is published.** Release workflow run `53180677380` passed for tag
  `v0.14.0` (Workbench image job 8m55s, installer/content job 9m17s).
- The draft release had all 8 assets. `bootstrap.json` (1,190 B, SHA-256
  `6efaaf2c27712683c7f7694be31f96562a61d17ca31eea055b10d0bc2b5933c6`) reported
  version 0.14.0 with engine SHA-256 `6eaa483dbf1b2b330512e04b636af858cba931f059572176a486bf5843298d3c`
  (88,318,756 B) and workbench SHA-256 `a675aa1f727486aa86af7cb339730dabc506e3861e0c731db9053dd067a35f13`
  (1,971,234,816 B), matching the GitHub asset digests. `latest.json` (1,842 B,
  SHA-256 `b6289b65589cace7104fa2222064a4fa50d76655f33695513243de3b0bd52ba4`)
  reported 0.14.0 with both signed updater platforms and the v0.14.0 notes.
- The release body was replaced with the v0.14.0 highlights and published with
  `gh release edit v0.14.0 --draft=false` on 2027-01-01T18:50:34Z. Published
  assets: signed NSIS setup `AnyOS_0.14.0_x64-setup.exe` (15,180,665 B) + `.sig`
  (436 B), MSI `AnyOS_0.14.0_x64_en-US.msi` (17,604,608 B) + `.sig` (436 B),
  engine zip, Workbench qcow2, `bootstrap.json` and `latest.json`; hashes are
  in `docs/release.md`.
- Post-publish checks passed: `/releases/latest/download/latest.json` and
  `bootstrap.json` return HTTP 200 and report 0.14.0; HEAD requests for all
  eight assets under `/releases/download/v0.14.0/` return HTTP 200 with
  matching `Content-Length`.
- Honest note: the 0.14.0 Workbench image was built and published by CI
  (including the new tour scripts) and verified by manifest hash + asset size;
  it was not booted locally. The tour was verified live on the existing 0.8.0
  Workbench overlay via the helper install path that updates existing machines.
- **Next version rule:** per `AGENTS.md`, the next milestone bumps to v0.15.0
  and must be tagged and published the same way.

## Previous release (v0.13.0)

- Published at <https://github.com/geethudinoyt/AnyOS/releases/tag/v0.13.0>
  on 2027-01-01T16:34:13Z; tag `v0.13.0` at commit `3f86661`; Release workflow
  `53164341010` (Workbench 6m29s, installer/content 12m16s); 8 assets. Details
  in `docs/release.md`.

## Verification recipes used this session

- **Cargo/rustup env:** `RUSTUP_HOME=C:\Users\asus\.rustup`,
  `CARGO_HOME=C:\Users\asus\.cargo`,
  `PATH=C:\Users\asus\.cargo\bin;...` (default env points at a toolchain-less
  `D:\games\rih-dev`).
- **Debug app:** `npm run dev -- --host 127.0.0.1` + `src-tauri\target\debug\anyos.exe`
  with `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9229`;
  connect Playwright over CDP to `http://127.0.0.1:9229`, page
  `contexts()[0].pages()[0]`. Native Tauri `ask` dialogs are Win32 `#32770`
  windows with buttons `&Yes|&No` (helper `dialog-clicker.ps1` posts BM_CLICK).
  Dismiss the role launcher with "Skip for now" and What's New with "Start
  exploring" before driving the Library/Catalog UI.
- **Workbench guest access:** My Linux PC id `7e60c2ef-6c0f-4990-9eb7-54f9a2aca52f`,
  SSH port came up as 54637 (read from `vm.json`), key
  `%LOCALAPPDATA%\AnyOS\keys\id_ed25519`, user `anyos`. Use `cmd /c "ssh -i ...
  anyos@127.0.0.1 bash -s < script.sh"` (LF script file) to avoid PowerShell
  quoting/newline issues; `scp -P <port>` to copy files. Workbench idle auto-suspend
  paused the VM during long tests — disable `auto_suspend_idle` temporarily via
  `save_settings` (and restore it after) or keep the window foreground.
- **Tour:** scp `image/anyos-welcome.py`/`anyos-tour.py` to `/tmp`, install to
  `/usr/local/bin` via sudo; set `DISPLAY=:0 XAUTHORITY=/home/anyos/.Xauthority
  XDG_RUNTIME_DIR=/run/user/1000`; clear `~/.config/anyos/{tour,checklist}.json`;
  `nohup /usr/local/bin/anyos-welcome --once &`; drive with `xdotool search
  --name "AnyOS - Desktop tour" windowactivate --sync <wid> key Right` (xdotool
  was apt-installed inside the dev Workbench overlay only for testing).
- **Content rollback:** create a tiny valid qcow2 with `qemu-img create -f qcow2
  test.qcow2 256M`, serve a manifest (only `workbench` required, `kind: file`,
  `urls: ["file:///..."]`, `dest: images/workbench-0.14.0-test.qcow2`) from
  `python -m http.server 8765`, launch the debug app with
  `ANYOS_CONTENT_MANIFEST_URL=http://127.0.0.1:8765/bootstrap-test.json`, then
  use Settings -> Self care -> Install update -> Roll back. Clean up the test
  image and `update-history.json` afterwards and reset the cache manifest via
  rollback.
- **Crash:** start a VM, read `pid` from `vm.json`, `Stop-Process -Id <pid>
  -Force`, wait ~7 s for the crash dialog, Show logs, Restart & reopen display.
- **Storage alert:** write debug-only `%LOCALAPPDATA%\AnyOS\fake-disk-free-mb.txt`
  (`500`), create old dummy files in `downloads/` (mtime 2 h ago), then click
  Get on an uncached distro (Fedora Workstation 45). Uncheck real cleanup
  candidates before deleting. Delete the fake file after tests.
- **Zorin test image:** cached as `%LOCALAPPDATA%\AnyOS\images\Zorin-OS-18.2-Core-64-bit.iso`
  (4,227,858,432 B). Mint ISO and Workbench 0.8.0 base remain too.

## Session log (2027-01-01, v0.14.0 milestone)

- Asked the owner about elementary OS (#36); owner chose **"Swap in another
  verified distro"**. Chose Zorin OS 18.2 Core from the official kernel.org
  mirror (stable URL, official SHA256SUMS entry), downloaded, SHA-256 matched
  and boot-tested in the debug UI.
- Built and live-verified all five partial completions and both planned
  storage items as described above, including real Workbench VM tests for the
  tour, network/USB hardware and crash recovery.
- Added 9 new evidence JPGs under `docs/media/v014-*.jpg`.
- Updated version 0.14.0 across app/Cargo/Tauri/package/workflow/script
  defaults, What's New and release-notes data, README, ROADMAP, BUILD_LIST,
  PLAN, AGENT_BUILD and release docs.
- Gates and local release artifacts recorded above; commit/push/CI/tag/release
  and docs-follow-up recorded below.

## Docs follow-up

- Docs-only commit `203a3d6` ("docs(release): record published v0.14.0
  release, assets and verification") updated `README.md`, `docs/release.md`,
  `docs/PLAN.md` and this handoff with the published release record.
- CI run `53183548019` passed all three jobs on `203a3d6` (Rust tests/lints,
  Web build, Catalog/agent/secret checks).
- A final handoff-only commit updates this section with those references; its
  own CI is the latest run on `main` and does not change any code or the
  published `v0.14.0` tag/release (the tag remains at `762629c`).

## Machine state at pausing

- Debug app, dev server, local manifest HTTP server, test VMs and QEMU are
  stopped at pausing; Workspace `git status` clean.
- `My Linux PC` VM is stopped (same record, disk preserved). Its record now
  has `network_model: virtio`, `usb_enabled: true`, empty `mac_address` (QEMU
  default) restored after testing. The dev overlay contains `xdotool` (only in
  this dev VM, not in any image/repo).
- Image cache: `workbench-0.8.0.qcow2`, `linuxmint-22-cinnamon-64bit.iso`,
  `Zorin-OS-18.2-Core-64-bit.iso` remain; the fake Alpine, rename/delete test
  files and test Workbench image were removed. Test `update-history.json` was
  removed; `content-manifest.json` is back to 0.8.0 with no previous files.
  No `fake-disk-free-mb.txt`, no `downloads/cleanup-test-*`, no temp
  `anyos-content-test` directory remain.
- `%LOCALAPPDATA%\AnyOS\bin\anyos-build.exe` is 0.14.0 (old 0.13.0 binary
  renamed to `anyos-build-0.13.0.old.exe` while the MCP host held it; an older
  `anyos-build-0.12.0.old.exe` may also remain). `doctor` is ready and the
  builder VM is stopped.
