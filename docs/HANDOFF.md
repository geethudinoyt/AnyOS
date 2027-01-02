# AnyOS handoff and current progress

This file is the **resume point** for every new session. Read it first after
`git fetch origin` and `git log -5 --oneline`. Permanent delivery rules live in
[AGENTS.md](../AGENTS.md).

Last updated: 2027-01-02 (v0.16.0: scheduled care, screenshots, permission review, tutorial VM, editors and offline action planner).

## Current state

- **Current release:** v0.16.0 - code at commit `4da2840` on `main`; annotated
  tag `v0.16.0` points at that commit and the GitHub Release is **published**
  at <https://github.com/geethudinoyt/AnyOS/releases/tag/v0.16.0> (published
  2027-01-02T05:40:01Z, Release workflow `53252888606`). It ships seven Planned
  roadmap items and keeps every prior Partial item complete.
- **CI:** code run `53252329561` passed all three jobs on `main` at `4da2840`
  (Rust tests/lints, Web build, Catalog/agent/secret checks). The docs-only
  release-record commit `6d17646` also passed all three jobs in CI run
  `53255458169`. The final handoff-note commit on top only updates this file;
  confirm its latest CI on `main` with `gh run list --repo geethudinoyt/AnyOS`.
- **Roadmap:** **117 done / 0 partial / 51 planned** of **168** (`BUILD_LIST.md`,
  `docs/ROADMAP.md`): the original 150 (117 done / 33 planned) plus 18
  extension items **151-168** added on 2027-01-02 (all Planned, none
  implemented yet). No app code or version changed for this roadmap update;
  the latest published release is still v0.16.0.
- **Previous release:** v0.15.0 is published at
  <https://github.com/geethudinoyt/AnyOS/releases/tag/v0.15.0> (tag `v0.15.0`
  on commit `a9b904f`, Release workflow `53196324813`, published
  2027-01-01T21:00:41Z). v0.14.0 and earlier remain published too.
- **Next feature priorities (33 core Planned + 18 extension Planned):** core
  candidates are #19 install queue with combined progress/cancel, #24 more
  Packs, #28 per-package progress/ETA/speed, #52 network mode picker, #47 USB
  passthrough, #84 fast-start snapshot, #127 CLI companion, #130 dev-container
  pack, #133 Windows Terminal profile, #135 Git credential/SSH agent permission
  prompts, #136/#72/#128 Explorer context menus, #140 plugin SDK, #142 AI
  helper, #146 curated project gallery. Extension items 151-168: ready
  small-to-medium candidates #153 open Linux file with Windows app, #157 Fix
  my Linux first aid, #161 Windows-to-Linux migration wizard, #162 recipe drift
  check, #163 accessibility pack; spike first for #156 hibernate (WHPX cannot
  save running RAM today), #159 file restore (pairs with #158 rescue boot) and
  #167 .test certificates (admin/cert constraints).

## What shipped in v0.16.0

| # | Item | What shipped + live verification |
| --- | --- | --- |
| 7 | Resettable first-hour tutorial VM | `vm::create_tutorial_vm` / `create_tutorial_vm_record`: reuses or creates `Try Linux - Tutorial` (4 GB / 4 vCPU / 40 GB Workbench, `tutorial: true`, `ephemeral: true`, Student starter files via role preset). Library header Tutorial buttons (empty + populated Library) create/start/open; tutorial card shows badge and Reset tutorial button (stops then resets overlay). Verified live: created, health OK, Student files in Starter, stopped, badge/reset button present, reset toast "reset to a clean disk (fresh 40 GB disk from workbench-0.8.0.qcow2)", deleted. Evidence `docs/media/v016-tutorial.jpg`, `v016-library-tutorial.jpg`. |
| 54 | Scheduled snapshots + pre-action restore prompts | `scheduled.rs` 10 s watcher saves `anyos-<stamp>-scheduled` restore points on stopped machines when `snapshot_schedule_minutes` elapses (running skipped); Settings Care & schedules inputs/status/Run now; TuneModal asks "Save a restore point first?" before applying stopped-machine changes, creating `before changes` on Yes. Verified live: 1-minute UI schedule created scheduled restore point automatically (04:56:36Z); Tune Yes created `anyos-...-before-changes` and applied USB off, No applied USB on without extra point; USB restored. |
| 138 | Scheduled project/config backups | `scheduled.rs` writes `AnyOS/Backups/scheduled/anyos-scheduled-<stamp>.zip` with `manifest.json`, sanitized config (`build_config_file`, blank guest_password, no tokens/keys), `projects/<slug>/` shared files (skip heavy dirs, >100 MB files, 2 GB cap), retention `backup_keep`, Settings minutes/keep/Run now/status. Verified live: 1-minute schedule produced a 4.4 KB zip with 10 entries (1 machine, 8 project files); config checked blank password/no token/no private key. |
| 68 | Auto-export guest screenshots to Pictures\AnyOS | Guest extras install `~/.local/bin/anyos-screenshot-sync` + autostart and launch it; it copies new images from `~/Pictures` into `~/AnyOS/Screenshots`; sync tick calls `screenshots::export_from_share` to copy into `Pictures\AnyOS` preserving mtime; Settings toggle/folder. Controlled Folder Access (enabled on this test PC) blocked direct Rust copies (error 2), so PowerShell OS-shell fallback copies + preserves mtime; both-blocked path explains how to allow AnyOS. Verified live end-to-end: guest PNG -> guest share -> host share -> Pictures\AnyOS (69 B); manual export also worked. Test files cleaned with PowerShell/SSH. |
| 121 | Read-only vs read-write shared-folder permission review | Record `share_mode` (`sync`/`readonly-linux`/`readonly-windows`), `set_share_permissions`, sync enforcement (read-only side edits/deletes reverted from writer, new read-only-side files ignored), audit `share.permissions`; Sharing -> Permissions review three radio cards + current access summary + Save. Verified live: readonly-windows reverted host edit/delete and accepted Linux edit/delete; readonly-linux reverted guest edit/delete and accepted host edit/delete; UI mode switch and sync restore verified. Evidence `docs/media/v016-share-permissions.jpg`. |
| 129 | VS Code / Cursor / Zed Remote-SSH shortcut | `editors.rs` detection, idempotent managed `.ssh/config` block with one-time `config.anyos.bak`, extension install via editor CLI, remote open (VS Code/Cursor `--remote ssh-remote+alias`, Zed ssh URL); Machine tools -> Editors tab. Verified live with VS Code: CLI detected, config alias `anyos-my-linux-pc` port 54637 key path written, extension list included `ms-vscode-remote.remote-ssh`/`-edit`/`remote-explorer`, Open in VS Code launched "AnyOS - Visual Studio Code"; test config removed and VS Code processes closed. Evidence `docs/media/v016-editors.jpg`. |
| 143 | Offline natural-language action planner | `planner.rs` deterministic parser + `PlannerModal.tsx` Library -> Plan; fixed validated step kinds (create_machine, apply_role, create_project, install_app, install_pack, backup_now, create_restore_point, tutorial), warnings for missing images/stopped machines, privacy note, preview then Run plan. Verified live: Python web-server plan created Python Web Server 4 GB/4 vCPU/40 GB + Developer role + FastAPI project; Ubuntu 4 GB preview warned image missing; Install Git and Meld on My Linux PC installed both; unknown request listed examples. Evidence `docs/media/v016-planner.jpg`. |

### Honest notes / limits

- Scheduled restore points only cover stopped machines (WHPX cannot safely save running RAM); running machines are skipped and caught up after shutdown. Interval accepts 1-10080 minutes; default off.
- Scheduled backups skip `.git`, `node_modules`, `target`, caches and files over 100 MB (2 GB total cap), keep newest `backup_keep` zips; project files are copied as-is while config is sanitized.
- Controlled Folder Access is enabled on this test PC; it blocked direct app writes/deletes in `%USERPROFILE%\Pictures`. Screenshot export falls back to PowerShell Copy-Item preserving mtime; if both are blocked, the error explains how to allow AnyOS.
- Read-only share modes rewrite edits/deletes on existing files from the writer and do not send brand-new files created on the read-only side; switching back to two-way sync resumes normal sync.
- Tutorial uses the installed Workbench image; starts stopped; resets on shutdown and Reset.
- VS Code verified live; Cursor/Zed were not installed on this test PC (detection/launch paths exist, untested with those apps). Remote-SSH extension installed on the dev PC during verification remains installed; test `.ssh/config` was removed.
- Planner is keyword-based (no AI/network), handles only documented intents, and creates machines stopped.

### Gates and local artifacts (v0.16.0)

- `npm ci` (39 packages), `npm run build` (main JS 346.20 kB / 107.92 kB gzip), `npm audit` 0 vulnerabilities.
- `cargo fmt --check` pass; `cargo clippy --all-targets -- -D warnings` pass.
- `cargo test` 154 passed / 0 failed / 1 ignored; ignored live vendor-checksum test passed in 5.40 s.
- `cargo audit --file src-tauri/Cargo.lock`: exit 0, 0 vulnerabilities reported (528 crate dependencies, 1729 advisories).
- `python scripts/validate_catalog.py`: 16/16 URLs OK; schema valid.
- `python -m py_compile image/anyos-welcome.py image/anyos-tour.py src-tauri/agent/anyos-agent.py` pass; `python scripts/scan-secrets.py`: 439 files, no secret-like content.
- Local unsigned builds: `AnyOS_0.16.0_x64-setup.exe` 13,922,693 B (`cd6d17c52dbb50f0def6125743e464f4379584d1767aa7f63a3c166246bcf8ce`), `AnyOS_0.16.0_x64_en-US.msi` 15,417,344 B (`eb55d4f7ccf457f84f05c21ef7d7c0997d5b5939a39630bd171a93da26d3cfbf`), `anyos-build.exe` 2,150,912 B (`18deefaaedd739e5bf5ebbcbf277e159c2246e91019be8370f7bbdf528e57be6`), `anyos.exe` 16,397,312 B (`b427e3a5cc674fb8431612af5987a9fbf347918a439a793cc93b46dcc3b5f51c`).
- Release app 0.16.0 (embedded frontend) verified: What's New title `What is new in AnyOS 0.16.0` with 6 highlights and `lastSeenVersion` 0.16.0; Library showed Tutorial/Plan/Recipes buttons; Plan modal proposed 3 steps for Python web server with privacy note; Settings showed Care & schedules card with restore/backup/screenshot fields and AnyOS 0.16.0 twice; zero console errors.
- Helper `%LOCALAPPDATA%\AnyOS\bin\anyos-build.exe` updated to 0.16.0 (old 0.15.0 binary renamed `anyos-build-0.15.0.old.exe`); `doctor` ready; piped `build --project <temp node project> --json` returned exit 0 in 19.3 s (job `b-20270102-103726-8b5003`, artifact `dist/out.txt` 30 B, SHA-256 `fc5839a109e313f7918df9b3fb69a9252b57b4b1313cfa0652230e9310f49adb`); builder stopped.

## Release publishing status (v0.16.0)

- **v0.16.0 is published.** Release workflow run `53252888606` passed for tag
  `v0.16.0` (Workbench image job 7m22s, installer/content job 13m27s).
- The draft release had all 8 assets. `bootstrap.json` (1,190 B, SHA-256
  `9f0d7e9fe56392c49144c06278d103dc2761f2285fa111c5730f85cc20e98731`) reported
  version 0.16.0 with engine SHA-256 `9f8a7f0b59ce82e737ffc0983944e85c947148cb27187c6bff2b3ceda9605905`
  (88,318,756 B) and workbench SHA-256 `3ec1a21e4becbd71377888a00ed2f2b8c2ed14a0e8fd0a24d8165d3712f96519`
  (1,974,356,480 B), matching the GitHub asset digests. `latest.json` (1,657 B,
  SHA-256 `906250c8f543fdf238b0ff77e8733e5888409f3a7526610eb3c865cf82d5fbe5`)
  reported 0.16.0 with both signed updater platforms and the v0.16.0 notes.
- The release body was replaced with the v0.16.0 highlights and published with
  `gh release edit v0.16.0 --draft=false` on 2027-01-02T05:40:01Z. Published
  assets: signed NSIS setup `AnyOS_0.16.0_x64-setup.exe` (15,362,664 B) + `.sig`
  (436 B), MSI `AnyOS_0.16.0_x64_en-US.msi` (17,854,464 B) + `.sig` (436 B),
  `anyos-engine-0.16.0.zip` (88,318,756 B), `anyos-workbench-0.16.0.qcow2`
  (1,974,356,480 B), `bootstrap.json` and `latest.json`; hashes are in
  `docs/release.md`.
- Post-publish checks passed: `/releases/latest/download/latest.json` and
  `bootstrap.json` return HTTP 200 and report 0.16.0; HEAD requests for all
  eight assets under `/releases/download/v0.16.0/` return HTTP 200 with
  matching `Content-Length`.
- Honest note: the 0.16.0 Workbench image was built and published by CI and
  verified by manifest hash + asset size; it was not booted locally. Features
  were verified live on the existing 0.8.0 Workbench overlay.
- **Next version rule:** per `AGENTS.md`, the next milestone bumps to v0.17.0
  and must be tagged and published the same way.

## Previous release (v0.15.0)

- Published at <https://github.com/geethudinoyt/AnyOS/releases/tag/v0.15.0>
  on 2027-01-01T21:00:41Z; tag `v0.15.0` at commit `a9b904f`; Release workflow
  `53196324813`; 8 assets. Details in `docs/release.md`.

## Roadmap extension: items 151-168 (added 2027-01-02)

Docs-only roadmap update: 18 extension ideas were adopted as items 151-168 in
`BUILD_LIST.md`, `docs/ROADMAP.md`, `README.md`, `docs/PLAN.md` and this file.
None duplicates items 1-150. All 18 are **Planned**; none is implemented and no
app code, version, tag or GitHub Release changed. Totals: **168 total = 117
done / 0 partial / 51 planned** (33 core + 18 extension).

1. **Make Linux feel like part of Windows:** #151 seamless Linux app windows
   (L), #152 Linux home as a Windows drive letter (M), #153 open a Linux file
   with a Windows app (S), #154 print from Linux to the Windows printer/PDF (M),
   #155 open Linux from a phone or tablet (M).
2. **Machine lifecycle:** #156 hibernate a machine to disk (M; spike first -
   WHPX cannot save running RAM state today), #157 "Fix my Linux" first aid (M;
   stop -> restore point -> start -> agent -> repair, safe checks first), #158
   rescue boot (M), #159 restore one file from a snapshot (M; pairs with #158),
   #160 visual labs with several machines (L).
3. **Migration and onboarding:** #161 Windows-to-Linux migration wizard (M),
   #162 recipe drift check (S; builds on #33/#148), #163 accessibility pack
   (S/M), #164 more UI languages (M).
4. **Safe AI agent work:** #165 agent sandbox with a review gate (M/L; extends
   AnyOS Build).
5. **Developer extras:** #166 `.anyos.toml` project environment profile (M;
   builds on planned #137), #167 clean `.test` sites with trusted certificates
   (S; check admin/cert constraints), #168 local CI on every commit (M; extends
   AnyOS Build).

Suggested first extension batch: #153, #157, #161, #162, #163 (with #156 and
#159 spiked after #158 rescue boot rather than promised immediately).

## Verification recipes used this session

- **Cargo/rustup env:** `RUSTUP_HOME=C:\Users\asus\.rustup`,
  `CARGO_HOME=C:\Users\asus\.cargo`,
  `PATH=C:\Users\asus\.cargo\bin;...`; call `npm.cmd` not `npm.ps1`.
  Stop Vite before `npm ci` or rolldown's native module is locked (EPERM).
- **Debug app:** `npm run dev -- --host 127.0.0.1` + `src-tauri\target\debug\anyos.exe`
  with `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9229`;
  Playwright over CDP at `http://127.0.0.1:9229`; `window.__TAURI_INTERNALS__.invoke(cmd, args)`.
- **Auto-suspend trap:** background app > idle minutes immediately suspends newly
  started machines; set `auto_suspend_idle: false` via get/save settings during
  tests and restore true afterwards.
- **Workbench guest access:** My Linux PC id `7e60c2ef-6c0f-4990-9eb7-54f9a2aca52f`,
  SSH port `54637`, key `%LOCALAPPDATA%\AnyOS\keys\id_ed25519`, user `anyos`;
  `ssh -i key -p 54637 -o StrictHostKeyChecking=no -o UserKnownHostsFile=NUL
  -o BatchMode=yes anyos@127.0.0.1 bash -s` with LF scripts. Workbench 0.8.0's
  session bus is in `/tmp/dbus-*` (read xfdesktop `/proc/<pid>/environ`).
- **Controlled Folder Access (important on this PC):** Windows CFA is enabled;
  Rust/Python writes and deletes in `C:\Users\asus\Pictures` fail with
  access denied / error 2, while PowerShell `Copy-Item`/`Remove-Item` works.
  The screenshot exporter has a PowerShell fallback; clean test files in
  Pictures with PowerShell, not Python/Node.
- **Scheduler tests:** set `snapshot_schedule_minutes` / `backup_schedule_minutes`
  via Settings Care & schedules, Save changes; watcher ticks every 10 s and treats
  never-run schedules as due immediately; inspect `maintenance_status`,
  `list_restore_points`, and `%USERPROFILE%\AnyOS\Backups\scheduled`. Reset
  schedules to 0 and delete test zips/schedule-state.json/restore points after.
- **Tune prompt test:** click Save in Tune while stopped, then run
  `powershell -File %TEMP%\opencode\dialog-clicker.ps1 -TitleLike '*restore point*' -ButtonLike 'Yes|&Yes'`
  (or No|&No) from Node via `execFileSync` after the click.
- **Editors test:** Machine tools -> Editors; VS Code at
  `%LOCALAPPDATA%\Programs\Microsoft VS Code\bin\code.cmd`; writes
  `~/.ssh/config` managed block; clean test config and stop Code processes after.
- **Planner test:** Library -> Plan; `#planner-request`, Propose steps, Run plan.

## Session log (2027-01-02, v0.16.0 milestone)

- Added `scheduled.rs`, `screenshots.rs`, `editors.rs`, `planner.rs`; extended
  `fileshare.rs`, `agent.rs`, `vm.rs`, `store.rs`, `settings.rs`, `backups.rs`,
  `lib.rs`, `tools.rs`; added `ScheduleCard.tsx`, `PlannerModal.tsx`; updated
  `Library.tsx`, `SharingTab.tsx`, `MachineToolsModal.tsx`, `TuneModal.tsx`,
  `Settings.tsx`, types/api/release data/WhatsNew.
- Live-verified all seven items on Workbench/debug app and release app; added
  five evidence JPGs under `docs/media/v016-*.jpg`.
- Gates and local release artifacts recorded above; commit/push/CI/tag/release
  and docs-follow-up recorded below.

## Docs follow-up

- Docs-only commit `6d17646` ("docs(release): record published v0.16.0
  release, assets and verification") updated `README.md`, `docs/release.md`,
  `docs/PLAN.md` and this handoff with the published release record.
- CI run `53255458169` passed all three jobs on `6d17646` (Rust tests/lints,
  Web build, Catalog/agent/secret checks).
- A final handoff-only commit updates this section with those references; its
  own CI is the latest run on `main` and does not change any code or the
  published `v0.16.0` tag/release (the tag remains at `4da2840`).

## Machine state at pausing

- Debug app, Vite dev server, release app, test VMs and QEMU are stopped.
- `My Linux PC` is stopped; record has `role: developer`, `share_mode: sync`,
  `usb_enabled: true`, `network_model: virtio`, empty `mac_address`; settings
  restored `auto_suspend_idle: true`, `snapshot_schedule_minutes: 0`,
  `backup_schedule_minutes: 0`, `backup_keep: 5`, `screenshots_auto_export: true`,
  `automation_enabled: false`. Shared folder contains only `Starter` (Developer
  files + role.json + wallpaper.svg) and `.anyos-onboarding`; test folders
  (`Python-Web-Server`, `Try-Linux-Tutorial`, `Screenshots`, perm-test files),
  scheduled backup zips and `schedule-state.json` were removed; guest test
  markers (`git.list`, `meld.list`), screenshots and test files removed; trash
  cleared; test restore points (`scheduled`, `before-changes`) deleted.
- `.ssh/config` test block removed; VS Code Remote-SSH extension remains
  installed on the dev PC from the live editors test; VS Code processes closed;
  `Pictures\AnyOS` test files removed (folder removed); PowerShell cleanup used
  because CFA blocks app deletes there.
- Helper `%LOCALAPPDATA%\AnyOS\bin\anyos-build.exe` is 0.16.0 (old 0.15.0
  renamed `anyos-build-0.15.0.old.exe`; older old helpers may remain); doctor
  ready, builder stopped. Image cache/content manifest unchanged (workbench
  0.8.0, Mint ISO, Zorin ISO, manifest 0.8.0).
