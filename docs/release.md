# Releasing AnyOS

AnyOS has two kinds of release artifacts:

1. **App release** — signed Tauri installers (`AnyOS_<ver>_x64-setup.exe`, `.msi`), updater signatures, `latest.json`.
2. **Content release** — the files first-run setup downloads from GitHub Release assets:
   - `anyos-engine-<ver>.zip` (portable QEMU runtime)
   - `anyos-workbench-<ver>.qcow2` (prebuilt Debian 13 + Xfce Workbench)
   - `bootstrap.json` (manifest with sizes, SHA-256, and mirror URLs)

All of these are attached to the same `v<version>` GitHub Release. The app's baked-in manifest
points at `https://github.com/geethudinoyt/AnyOS/releases/download/v<version>/...`.

## Signatures

| Signature | What it proves | Status |
|---|---|---|
| **Updater signature** (minisign) | The update was built by the project, not swapped in transit | Wired through `createUpdaterArtifacts` and `TAURI_SIGNING_PRIVATE_KEY` |
| **Content SHA-256** | Downloaded engine/Workbench archives are complete and untampered | Required for every component in `bootstrap.json` |
| **Authenticode** | Windows trusts the publisher and SmartScreen stops warning | Not purchased yet; see below |

The app falls back to the baked manifest if needed, verifies every downloaded byte, and refuses
anything whose hash does not match.

## One-time setup

The updater key pair was generated on the maintainer's machine:

```powershell
npx tauri signer generate -w $env:USERPROFILE\.tauri\anyos.key
```

Keep `%USERPROFILE%\.tauri\anyos.key` and its password file (`anyos.key.password`) private and
backed up offline. If they are lost, existing installs cannot accept future signed updates.

**Key rotation in 0.3.0:** the v0.3.0 release uses a freshly generated production key pair stored in
`%USERPROFILE%\.tauri\anyos.key` (public key embedded in `src-tauri/tauri.conf.json`) and in the
repository's encrypted Actions secrets. The earlier v0.1.0 preview used the previous key, so an
existing v0.1.0 install should be replaced by installing v0.3.0 once manually. Auto-updates built
from v0.3.0 onward verify with the new key.

Repository secrets required by `.github/workflows/release.yml`:

```
TAURI_SIGNING_PRIVATE_KEY           # key file contents or a path to it
TAURI_SIGNING_PRIVATE_KEY_PASSWORD  # its password
```

## Cutting a release

1. Bump the version in:
   - `package.json` and `package-lock.json`
   - `src-tauri/Cargo.toml` (and run `cargo check` so `Cargo.lock` updates)
   - `src-tauri/tauri.conf.json`
2. Update `README.md` and `docs/PLAN.md` if user-visible behavior changed.
3. Commit, run CI, and push a tag:

   ```powershell
   git tag v0.3.0
   git push origin v0.3.0
   ```

4. The **Release** workflow:
   - builds the Workbench image on Ubuntu (`scripts/build-workbench.sh`);
   - installs QEMU, fetches portable Win32-OpenSSH (`scripts/prepare-host-tools.ps1`);
   - packages engine + Workbench and writes `bootstrap.json` (`scripts/build-content.ps1 -InstallManifest`);
   - runs `npm run tauri build` with the signing secrets;
   - writes `latest.json` (`scripts/make-latest.ps1`);
   - opens a **draft** GitHub Release with installers, signatures, `latest.json`, content packs and
     `bootstrap.json`.
5. Check the draft: download the installer on a clean Windows machine with no QEMU/OpenSSH, install
   it, let first-run setup finish, confirm the Workbench desktop opens, then publish.

## Manual local build

```powershell
# Host helpers (small, bundled in the installer)
powershell -ExecutionPolicy Bypass -File scripts\prepare-host-tools.ps1

# Content packs (requires a local QEMU runtime and a built Workbench image)
powershell -ExecutionPolicy Bypass -File scripts\build-content.ps1 `
  -Version 0.3.0 `
  -EngineDir "C:\Program Files\qemu" `
  -WorkbenchImage "dist\content-src\anyos-workbench-0.3.0.qcow2" `
  -BaseUrl "https://github.com/geethudinoyt/AnyOS/releases/download/v0.3.0" `
  -InstallManifest

$env:TAURI_SIGNING_PRIVATE_KEY = Get-Content "$env:USERPROFILE\.tauri\anyos.key" -Raw
$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = Get-Content "$env:USERPROFILE\.tauri\anyos.key.password" -Raw
npm run tauri build
```

For local first-run testing before assets are hosted, point the app at a manifest that uses
`file://` URLs:

```powershell
$env:ANYOS_BOOTSTRAP_MANIFEST = "D:\anyos-content\bootstrap.json"
npm run tauri dev
```

`file://` URLs are accepted only when `ANYOS_BOOTSTRAP_MANIFEST` is set or in debug builds. Release
builds require HTTPS.

## Content manifest

`bootstrap.json` schema 1:

```json
{
  "schema": 1,
  "version": "0.3.0",
  "components": [
    {
      "id": "engine",
      "name": "AnyOS Engine",
      "description": "Portable QEMU runtime...",
      "version": "0.3.0",
      "kind": "zip",
      "size_bytes": 123456789,
      "extract_bytes": 308641972,
      "sha256": "<64 lowercase hex>",
      "urls": [
        "https://github.com/geethudinoyt/AnyOS/releases/download/v0.3.0/anyos-engine-0.3.0.zip"
      ],
      "dest": "runtime/qemu",
      "required": true
    },
    {
      "id": "workbench",
      "name": "AnyOS Workbench",
      "version": "0.3.0",
      "kind": "file",
      "size_bytes": 1234567890,
      "extract_bytes": 0,
      "sha256": "<64 lowercase hex>",
      "urls": [
        "https://github.com/geethudinoyt/AnyOS/releases/download/v0.3.0/anyos-workbench-0.3.0.qcow2"
      ],
      "dest": "images/workbench-0.3.0.qcow2",
      "required": true
    }
  ]
}
```

Add fallback mirrors by appending URLs to `urls` (or pass `-FallbackBaseUrl` to the pack script).

Workbench's destination is deliberately versioned. Existing machine overlays keep referencing the
base image they were created from; installing a new Workbench only updates `images/workbench.current`,
which new machines follow. The previous engine runtime is kept at `runtime/qemu.previous`.

### Content updates

The app's **Check content** action (`bootstrap_check_updates`) fetches the manifest from
`https://github.com/geethudinoyt/AnyOS/releases/latest/download/bootstrap.json` (override with
`ANYOS_CONTENT_MANIFEST_URL`). The published release must therefore include `bootstrap.json`,
`anyos-engine-<ver>.zip` and `anyos-workbench-<ver>.qcow2` as assets. Installing an update requires
all Linux machines to be shut down; the downloaded manifest is cached in
`%LOCALAPPDATA%\AnyOS\content-manifest.json` and used by later launches.

## v0.4.0 drawbacks round (features and release gates)

The v0.4.0 release rebuilds Workbench with `podman podman-compose uidmap passt pkg-config` added
(with a 2 GiB asset limit guard in `scripts/build-workbench.sh`). The Windows app adds resource
tuning (RAM/vCPU/disk + host-aware defaults), guest swap, live/persistent port forwarding, multiple
restore points, full standalone VM backups under `AnyOS/Backups`, host-side GPU/CUDA detection,
managed CUDA runtime, GPU test and shared-folder script runner, three new Workbench Packs
(Containers, Docker Engine & Compose, Rust), and expanded shared-folder ignore rules. See
`docs/PLAN.md` section "Drawbacks round (v0.4.0)" for details and verification evidence.

### v0.4.1 published

Tag `v0.4.1` (commit `b801813`) was built and published by Release workflow run `52191481922`
on 2026-12-28T00:23:50Z:
<https://github.com/geethudinoyt/AnyOS/releases/tag/v0.4.1>. Assets:
`AnyOS_0.4.1_x64-setup.exe` 13,810,959 bytes
(`e716a29f4c7fcc88d120ca0e9f70ab607b73de5d5ac8c19df40e3ab47529f780`),
`AnyOS_0.4.1_x64_en-US.msi` 15,749,120 bytes
(`296fab4e3b79fdb4b18e74859ce7eb820de04dadbab8e0aa1c368d0727df086d`),
`anyos-engine-0.4.1.zip` 88,318,756 bytes
(`853c6445ac8e67119c604b794a51b95b7a2c681ea70cd7aaf5acbcd85de02797`),
`anyos-workbench-0.4.1.qcow2` 1,977,226,752 bytes / 1.84 GiB
(`01ba76a861daaecd1e2e4c5d2be515fba31fd746a3ab4dc7e4e5580996963e77`), signatures and manifests.
Public latest endpoints report 0.4.1; final image booted via the debug app and live storage
extension (64->74 GB) verified.

### v0.4.0 published

Tag `v0.4.0` (commit `f096693`) was built and published by the Release workflow run
`52184798774` on 2026-12-27T23:26:42Z:
<https://github.com/geethudinoyt/AnyOS/releases/tag/v0.4.0>. The first draft image showed
`podman-compose` needed netavark's recommended `nftables`/`aardvark-dns`; those were added to the
Workbench package list (`scripts/build-workbench.sh`) and the Packs, and the release was rebuilt.
Final assets: `AnyOS_0.4.0_x64-setup.exe` 13,795,022 bytes
(`2950b3816690b8d9f3538964b286934a1d76a257653b5c0c4ecac82339dc3612`),
`AnyOS_0.4.0_x64_en-US.msi` 15,728,640 bytes
(`4a1c38721814f8d9275e7841d2c99c25056944c0b084e27a79a9777ca52994c8`),
`anyos-engine-0.4.0.zip` 88,318,756 bytes
(`bd0f705357c453e98d93847aa2b37b67648091beccff73923a04dccccad265d7`),
`anyos-workbench-0.4.0.qcow2` 1,979,891,712 bytes / 1.84 GiB
(`639315f010a66e0a949a0f149dfb978fcf274595a7b5f1fc800cb55cb338ae4d`), plus signatures and
manifests. `/releases/latest/download/latest.json` and `bootstrap.json` resolve to 0.4.0; public
HEAD requests return matching sizes. The final image was booted through the debug app: 8 vCPU /
7.8 GiB RAM / 2 GB swap, HDA audio, Podman + podman-compose + pkg-config present, and both
`podman run hello-world` and `podman-compose -f compose.yaml up` succeeded out of the box.

## v0.4.1 storage safety net

v0.4.1 adds a background storage watcher for running machines. When guest free space drops below 2 GB or 6%, AnyOS computes a task-aware extension (active Packs/Apps/starter kit/desktop tasks are named; task size + 2 GB headroom, min 8 GB, default 10 GB, even GB, max 512 GB; the host drive must keep 4 GB free), shows a persistent in-app alert with Extend / Not now, and on approval grows the disk live via QEMU `block_resize disk0` plus online `growpart`/`resize2fs` (or XFS/btrfs/LVM) over SSH. Stopped machines grow via `qemu-img` and finish on next boot. Settings has an opt-in `auto_extend_storage` switch (default off). Verified in `docs/PLAN.md` section "Storage safety net (v0.4.1)".

## Published v0.3.1 release

Tag `v0.3.1` was built and published by the Release workflow on 2026-12-27
(<https://github.com/geethudinoyt/AnyOS/releases/tag/v0.3.1>). It contains the audio fix and the
polish round, with a rebuilt Workbench image that includes PulseAudio/ALSA and the size-headroom
cleanup. View the release for asset SHA-256 hashes and GitHub digests; `latest.json` and
`bootstrap.json` under `/releases/latest/download/` resolve to 0.3.1.

## Published v0.3.0 release

Tag `v0.3.0` was built and published by the Release workflow on 2026-12-27. The public release page is
<https://github.com/geethudinoyt/AnyOS/releases/tag/v0.3.0>. It contains the NSIS and MSI installers
with updater `.sig` files, `latest.json`, `bootstrap.json`, the engine pack and the compressed
Workbench image. Public download URLs, manifest hashes and GitHub asset digests were verified after
publishing.

The GitHub-hosted runner cannot use libguestfs appliance networking (passt is blocked and slirp DNS
does not resolve external names), so `scripts/build-workbench.sh` now uses direct QEMU with a
cloud-init builder account and SSH, installing the same curated package set and applying the same
AnyOS guest files. The workflow uses KVM when `/dev/kvm` is writable and TCG otherwise.

## Still external

- **Authenticode certificate.** Buy an OV/EV certificate and configure
  `bundle.windows.certificateThumbprint` or a custom `signCommand`, or accept the SmartScreen warning
  for unsigned installers.
- **Hosting the release assets.** The workflow uploads them to GitHub Releases. If GitHub is
  unreachable in your region, add a mirror base URL to the manifest. The Workbench image is built
  as zstd-compressed qcow2 with 2 MiB clusters. The build also trims non-English locales, keeps
  only copyright files under `/usr/share/doc`, removes APT binary caches and runs `fstrim` before
  flattening: measured against the published 0.3.0 image this gives ~1.78 GiB, leaving ~240 MB
  under GitHub's 2 GiB per-asset limit.
- **Clean-machine verification.** WHPX and real first boot need a Windows machine with virtualisation
  enabled; hosted CI cannot prove hardware acceleration.

### v0.3.1 audio fix

v0.3.1 adds QEMU audio hardware (`intel-hda`/`hda-duplex` on a DirectSound backend), includes
PulseAudio + ALSA utilities in newly built Workbench images, and auto-installs/starts/unmutes the
audio stack for older Workbench images at VM start. The HDA codec and PulseAudio sink are both
unmuted to 75% so Firefox/YouTube audio reaches Windows' default playback device.

### Workbench image size headroom

The current build script trims non-English message catalogs, drops package docs except `copyright`,
clears APT caches, runs `fstrim` before poweroff and uses 2 MiB zstd clusters. Measured on the
published 0.3.0 image, the trimmed/recompressed result is 1,907,023,872 bytes (1.78 GiB), down
161.3 MiB and leaving 240.5 MB below GitHub's 2 GiB asset limit. A fresh boot from that test image
reached LightDM/Xfce and showed the Start Here guide. The v0.3.0 published assets remain unchanged;
the next tagged build picks up the extra headroom.

## v0.5.0 onboarding, apps lifecycle, terminal splits, palette, coach and updates

v0.5.0 delivers the highlighted sprint from the 150-item roadmap: guided first-steps checklist in Workbench plus the
first-open role launcher and starter files, Apps install/update/uninstall with persisted install records, Full/Lite
variants for seven large Packs, auto-fit guest resolution, terminal tabs and split panes, a Ctrl+K command palette,
the offline Linux Coach, and update channel/preferences (Stable/Beta, check on start, notify, opt-in automatic
install). Per-machine display modes (Auto software-safe VNC default, Hardware 3D opt-in preview, Compatible VNC only)
replace the old global GL experiment; Hardware 3D verifies the SDL window and falls back to VNC automatically, and is
documented as a preview because its presentation was unstable after focus/mode changes in testing.
See `docs/ROADMAP.md` for all 150 upgrades and `docs/PLAN.md` section "v0.5.0" for implementation and E2E evidence.

Version bump: 0.5.0. Release assets (built by the tagged Release workflow):
- `AnyOS_0.5.0_x64-setup.exe`, `AnyOS_0.5.0_x64_en-US.msi` with `.sig` files
- `anyos-engine-0.5.0.zip` (repackaged from the v0.4.1 portable QEMU runtime; the engine itself is unchanged)
- `anyos-workbench-0.5.0.qcow2` (rebuilt Workbench image with `python3-tk` and the checklist helper files; runtime install also upgrades older Workbench machines over SSH)
- signed `latest.json` and `bootstrap.json`

### v0.5.0 published

Tag `v0.5.0` (commit `911d4a9`) was built and published by Release workflow run `52214880789`
(CI run `52214877367` passed) at <https://github.com/geethudinoyt/AnyOS/releases/tag/v0.5.0> on
2026-12-28T03:34:49Z with 8 assets:

| Asset | Size | SHA-256 |
|---|---:|---|
| `AnyOS_0.5.0_x64-setup.exe` | 13,866,554 bytes | `e53cdb900e7ebe3875b88f0c489ab3b7c0266caff24bf06ad86a6e98f9849eb2` |
| `AnyOS_0.5.0_x64_en-US.msi` | 15,818,752 bytes | `575a6d93bc3db41d1f299275545c6278c4636d1ef56a1de91e8227b3f1370a9d` |
| `anyos-engine-0.5.0.zip` | 88,318,756 bytes | `0b40a334c87ba05504988c5283963f699b52f79965a55bf4665a76e56ad6d21c` |
| `anyos-workbench-0.5.0.qcow2` | 1,976,901,632 bytes (1.84 GiB) | `bd9f744196ef4f91069c4df638cbe55156802a49201933f7faa04aca2443a1c0` |

Public `bootstrap.json` reports 0.5.0 with matching component sizes/hashes; `latest.json` is signed by the
production updater key and carries the v0.5.0 notes; all installer/engine/Workbench/manifest URLs return
HTTP 200. The v0.5.0 Workbench image adds `python3-tk` and the checklist helper files through
`scripts/build-workbench.sh`, keeping the image under GitHub's 2 GiB asset limit. See `docs/PLAN.md`
section "v0.5.0" for the feature verification record and `docs/ROADMAP.md` for all 150 items.

## v0.5.1 care, privacy and terminal tools

Version 0.5.1 ships the next roadmap batch: keyboard shortcut sheet (F1 / Ctrl+?), terminal scrollback search, copy/copy-all/paste through a native Windows clipboard bridge, font zoom, four terminal themes and explain-before-run snippets, listening guest ports with Forward & open, ten dev-port presets, one-click home folder archive, stopped-disk compaction, cleanup assistant, sanitized diagnostics bundle with privacy preview and problem report, config export/import, local privacy report, activity and update history, agent token rotation, what's-new dialog, empty-state tips, Pack recommendations and Learn milestones.
See `docs/ROADMAP.md` (15 shipped v0.5.1, 11 v0.5.0, 5 earlier, 16 partial, 103 planned) and `docs/PLAN.md` section "v0.5.1" for E2E evidence.

### v0.5.1 published

Tag `v0.5.1` moved to commit `58c5f14` after fixing the release-notes PowerShell delimiter (`${version}`); CI run `52233996282` passed and Release workflow run `52234006449` succeeded. Published at <https://github.com/geethudinoyt/AnyOS/releases/tag/v0.5.1> on 2026-12-28T06:07:25Z with 8 assets:

| Asset | Size | SHA-256 |
|---|---:|---|
| `AnyOS_0.5.1_x64-setup.exe` | 13,971,692 bytes | `59b9a2b59228742c582c5d75eb8da5f69c30e250684cf4dcc5f58d3343707620` |
| `AnyOS_0.5.1_x64_en-US.msi` | 15,958,016 bytes | `1ccecfa45a096d6c5446b319969bbe26959c9ce73ba07efe96913a719592a82a` |
| `anyos-engine-0.5.1.zip` | 88,318,756 bytes | `756909fdea79cf2dfb610b1ff4749a94a6ce24c19145dccf2254b222d185ff4f` |
| `anyos-workbench-0.5.1.qcow2` | 1,975,946,752 bytes (1.84 GiB) | `df98689a62cbd9892e2370b2e6ac5f2fd1a21d61fbee50e27e4f6726dacf4ea2` |

Public bootstrap.json and latest.json report 0.5.1 with matching hashes/notes; all asset URLs return HTTP 200.

## v0.6.0 machine insights, self-test & repairs, health badges and Safe mode

Version 0.6.0 ships the next roadmap batch (10 items): Machine insights for every machine (live CPU, memory, disk and network graphs for Windows and Linux, a guest process monitor with confirm-first Stop, "Why is this slow?" diagnostics and a built-in benchmark with tuning advice), a storage dashboard (actual vs virtual disk use, images, caches, backups), virtual-disk health check and repair (`qemu-img check`, confirm-first `-r all`), an end-to-end self-test, per-check Fix and Re-run in Self-check, per-component repair for engine, Workbench, guest agent and shared folders, health badges on machine cards, and Safe mode startup. The guest agent moves to version 3 with a `/metrics` endpoint. See `docs/ROADMAP.md` (10 shipped v0.6.0, 15 v0.5.1, 11 v0.5.0, 5 earlier, 16 partial, 93 planned) and `docs/PLAN.md` section "v0.6.0" for E2E evidence.

### v0.6.0 published

CI run `52360409679` passed and Release workflow run `52360428401` succeeded (Workbench image job 7m36s, installer and content job 13m21s). Published at <https://github.com/geethudinoyt/AnyOS/releases/tag/v0.6.0> on 2026-12-28T19:03:21Z with 8 assets:

| Asset | Size | SHA-256 |
|---|---:|---|
| `AnyOS_0.6.0_x64-setup.exe` | 14,053,477 bytes | `6aa3733c9490f92c7a4ab76557bf9108a2d3cc7c64aeaab6323f58a03e420d7b` |
| `AnyOS_0.6.0_x64_en-US.msi` | 16,068,608 bytes | `83755970197149cd5776973b704e6218cc552250b84077b466c1c1a92cf3fdce` |
| `anyos-engine-0.6.0.zip` | 88,318,756 bytes | `0c185c07ba23fdbd40941315ed39c24663278dd452388d89466841e4f3bc34e4` |
| `anyos-workbench-0.6.0.qcow2` | 1,976,520,704 bytes (1.84 GiB) | `08e8dad71223368741d8be0237ba393318a1149b471ccbaf3432f7d76b9ba1a7` |

Public bootstrap.json and latest.json report 0.6.0 with matching hashes/notes; all asset URLs return HTTP 200 with matching lengths. Release body updated with the v0.6.0 highlights.

## v0.16.0 Scheduled care, screenshots, permission review, tutorial VM, editors and offline action planner

Version 0.16.0 is the current source release on `main`. It ships seven Planned items: #7 resettable first-hour tutorial VM, #54 scheduled restore points + pre-action prompts, #68 auto-export guest screenshots into Pictures\AnyOS, #121 shared-folder read-only/two-way permission review, #129 VS Code/Cursor/Zed Remote-SSH helper, #138 scheduled project/config backups, and #143 offline natural-language action planner. Checklist: **117 done / 0 partial / 33 planned** of 150. See README "What is new in v0.16.0", `docs/PLAN.md`, `docs/HANDOFF.md`, `docs/ROADMAP.md` and `BUILD_LIST.md`.

Local unsigned builds from this checkout (release profile, `createUpdaterArtifacts: false` config override; kept for local verification, not the published assets):

| Artifact | Size | SHA-256 |
|---|---:|---|
| `AnyOS_0.16.0_x64-setup.exe` (local unsigned) | 13,922,693 bytes | `cd6d17c52dbb50f0def6125743e464f4379584d1767aa7f63a3c166246bcf8ce` |
| `AnyOS_0.16.0_x64_en-US.msi` (local unsigned) | 15,417,344 bytes | `eb55d4f7ccf457f84f05c21ef7d7c0997d5b5939a39630bd171a93da26d3cfbf` |
| `anyos-build.exe` | 2,150,912 bytes | `18deefaaedd739e5bf5ebbcbf277e159c2246e91019be8370f7bbdf528e57be6` |
| `anyos.exe` | 16,397,312 bytes | `b427e3a5cc674fb8431612af5987a9fbf347918a439a793cc93b46dcc3b5f51c` |

Local helper check: installed `%LOCALAPPDATA%\AnyOS\bin\anyos-build.exe` to 0.16.0 (previous 0.15.0 binary renamed `anyos-build-0.15.0.old.exe`), `doctor` ready (engine 11.2.0, WHPX, Workbench installed, Builder stopped), piped `build --project <temp node project> --json` returned exit 0 in 19.3 s (job `b-20270102-103726-8b5003`, 1 artifact `dist/out.txt` 30 B, SHA-256 `fc5839a109e313f7918df9b3fb69a9252b57b4b1313cfa0652230e9310f49adb`), builder stopped with `env stop --wait 60`.

### v0.16.0 published assets

Release workflow run `53252888606` succeeded for tag `v0.16.0` (Workbench image job 7m22s, installer/content job 13m27s). The draft release had all 8 assets; `bootstrap.json` (1,190 B, SHA-256 `9f0d7e9fe56392c49144c06278d103dc2761f2285fa111c5730f85cc20e98731`) reports version 0.16.0 with engine SHA-256 `9f8a7f0b59ce82e737ffc0983944e85c947148cb27187c6bff2b3ceda9605905` (88,318,756 B) and workbench SHA-256 `3ec1a21e4becbd71377888a00ed2f2b8c2ed14a0e8fd0a24d8165d3712f96519` (1,974,356,480 B), matching the GitHub asset digests. `latest.json` (1,657 B, SHA-256 `906250c8f543fdf238b0ff77e8733e5888409f3a7526610eb3c865cf82d5fbe5`) reports 0.16.0 with both signed updater platforms and the v0.16.0 notes. The body was replaced with the v0.16.0 highlights and the release was published with `gh release edit v0.16.0 --draft=false` on **2027-01-02T05:40:01Z** at <https://github.com/geethudinoyt/AnyOS/releases/tag/v0.16.0>.

| Asset | Size | SHA-256 |
|---|---:|---|
| `AnyOS_0.16.0_x64-setup.exe` | 15,362,664 bytes | `c6b17fb5bb85abcb36a69bce73c9e08f4c8a2b5b192f714fad6fd50e150bad66` |
| `AnyOS_0.16.0_x64-setup.exe.sig` | 436 bytes | `c2d30181ba01e55c06e7c1fa30630fdd34b86e53f05aaf122e9aea1aa8fccdd7` |
| `AnyOS_0.16.0_x64_en-US.msi` | 17,854,464 bytes | `b3f753b75fabad5ac5faf80a60931a4dd968881854290f8ad33f13fca5945518` |
| `AnyOS_0.16.0_x64_en-US.msi.sig` | 436 bytes | `8e9c5abdb2161a8fb823a7a302b5eafb0c2b0a1e736eac4e8e8eabe49691d830` |
| `anyos-engine-0.16.0.zip` | 88,318,756 bytes | `9f8a7f0b59ce82e737ffc0983944e85c947148cb27187c6bff2b3ceda9605905` |
| `anyos-workbench-0.16.0.qcow2` | 1,974,356,480 bytes (1.84 GiB) | `3ec1a21e4becbd71377888a00ed2f2b8c2ed14a0e8fd0a24d8165d3712f96519` |
| `bootstrap.json` | 1,190 bytes | `9f0d7e9fe56392c49144c06278d103dc2761f2285fa111c5730f85cc20e98731` |
| `latest.json` | 1,657 bytes | `906250c8f543fdf238b0ff77e8733e5888409f3a7526610eb3c865cf82d5fbe5` |

Post-publish checks: `/releases/latest/download/latest.json` and `/releases/latest/download/bootstrap.json` return HTTP 200 and report version 0.16.0; HEAD requests for all eight assets under `/releases/download/v0.16.0/` return HTTP 200 with matching `Content-Length`; the installers are signed by the production updater key used by the Release workflow. CI run `53252329561` passed on `main` at commit `4da2840` (Rust tests/lints, Web build, Catalog/agent/secret checks) before the tag was pushed. The Workbench 0.16.0 image was built and published by CI and verified through its manifest hash and public asset size; it was not booted locally in this session - the new features were verified live on the existing Workbench 0.8.0 overlay.

## v0.15.0 Machine tools, role presets, setup recipes, sharing safety and local automation

Version 0.15.0 is **published** on GitHub (previous release; superseded by v0.16.0): <https://github.com/geethudinoyt/AnyOS/releases/tag/v0.15.0> (published 2027-01-01T21:00:41Z). It ships nine Planned items: #3 role presets, #33 setup recipes save/restore, #43 VM rename/clone/export/import (portable archive and OVA), #65 shared-folder conflict resolver, #66 shared-folder trash and version history, #131 project templates, #134 shareable machine presets, #139 localhost-only token-protected automation API, and #148 recipe import from URL with preview. Checklist: **110 done / 0 partial / 40 planned** of 150. See README "What is new in v0.15.0", `docs/PLAN.md`, `docs/HANDOFF.md`, `docs/ROADMAP.md` and `BUILD_LIST.md`.

Local unsigned builds from this checkout (release profile, `createUpdaterArtifacts: false` config override; kept for local verification, not the published assets):

| Artifact | Size | SHA-256 |
|---|---:|---|
| `AnyOS_0.15.0_x64-setup.exe` (local unsigned) | 13,859,030 bytes | `6e802bdd14770a97566e3f469178c5f4cdf0843dfd2351d9391c6970c0d0c51a` |
| `AnyOS_0.15.0_x64_en-US.msi` (local unsigned) | 15,331,328 bytes | `42559ecd2a45a1e8001873d77b4033ee3d27fc4341fb6e8b0018eff49d380ee6` |
| `anyos-build.exe` | 2,148,864 bytes | `54f8fe54dda04b01958ffc818cf02b87c09cd5a5a4b8c584b194415ae50ee100` |
| `anyos.exe` | 16,214,528 bytes | `6bb1cc32f1cf463a8064bc910503627e85dcfccfefe3949de8e02cddc55416a7` |

Local helper check: installed `%LOCALAPPDATA%\AnyOS\bin\anyos-build.exe` to 0.15.0 (previous 0.14.0 binary renamed `anyos-build-0.14.0.old.exe` while the MCP host held it), `doctor` ready (engine 11.2.0, WHPX, Workbench installed, Builder stopped), piped `build --project <temp node project> --json` returned exit 0 in 18.5 s (job `b-20270102-020026-0d4933`, 1 artifact `dist/out.txt` 30 B, SHA-256 `3435e28acfffea1cf484c059bfcf775525292088821b6073039bde0db8d1b07c`), builder stopped with `env stop --wait 60`.

### v0.15.0 published assets

Release workflow run `53196324813` succeeded for tag `v0.15.0` (Workbench image job 8m02s, installer/content job 11m51s). The draft release had all 8 assets; `bootstrap.json` (1,190 B, SHA-256 `9baf865c0702e4d20eebb76b94b828b0b53ff9d39a7f9e735065bf4a23aa6704`) reports version 0.15.0 with engine SHA-256 `f1d64d79d5934cf4a8eb858838a2994626190c39cd3a44448aafbce29a865c94` (88,318,756 B) and workbench SHA-256 `98007012296d53c72e77cefd1b1df1c7eef3cfcef155313fe512375496ddcd84` (1,972,677,632 B), matching the GitHub asset digests. `latest.json` (1,789 B, SHA-256 `2a822a7db5950f210b83cca638bb625f33ba099d450f3484ac49dfbf08ba8200`) reports 0.15.0 with both signed updater platforms and the v0.15.0 notes. The body was replaced with the v0.15.0 highlights and the release was published with `gh release edit v0.15.0 --draft=false` on **2027-01-01T21:00:41Z** at <https://github.com/geethudinoyt/AnyOS/releases/tag/v0.15.0>.

| Asset | Size | SHA-256 |
|---|---:|---|
| `AnyOS_0.15.0_x64-setup.exe` | 15,298,116 bytes | `d0bc786327f67197addd57dd697cd33ea8e1025407339ea3811e21cd4c17b159` |
| `AnyOS_0.15.0_x64-setup.exe.sig` | 436 bytes | `ba3483ed0debf6856f5fe154cb0957578f5d341d67048043b59cdfa1ed6d0a38` |
| `AnyOS_0.15.0_x64_en-US.msi` | 17,768,448 bytes | `58035393989fa2dfaa76d28c848fdde734a21d007fc0ff3c00ce25de2b59bfde` |
| `AnyOS_0.15.0_x64_en-US.msi.sig` | 436 bytes | `c8435721b08fac988ff95e59522f49647e7930a91c61bf854df0ad3af1aa7ddd` |
| `anyos-engine-0.15.0.zip` | 88,318,756 bytes | `f1d64d79d5934cf4a8eb858838a2994626190c39cd3a44448aafbce29a865c94` |
| `anyos-workbench-0.15.0.qcow2` | 1,972,677,632 bytes (1.84 GiB) | `98007012296d53c72e77cefd1b1df1c7eef3cfcef155313fe512375496ddcd84` |
| `bootstrap.json` | 1,190 bytes | `9baf865c0702e4d20eebb76b94b828b0b53ff9d39a7f9e735065bf4a23aa6704` |
| `latest.json` | 1,789 bytes | `2a822a7db5950f210b83cca638bb625f33ba099d450f3484ac49dfbf08ba8200` |

Post-publish checks: `/releases/latest/download/latest.json` and `/releases/latest/download/bootstrap.json` return HTTP 200 and report version 0.15.0; HEAD requests for all eight assets under `/releases/download/v0.15.0/` return HTTP 200 with matching `Content-Length`; the installers are signed by the production updater key used by the Release workflow. CI run `53195592530` passed on `main` at commit `a9b904f` (Rust tests/lints, Web build, Catalog/agent/secret checks) before the tag was pushed. The Workbench 0.15.0 image was built and published by CI and verified through its manifest hash and public asset size; it was not booted locally in this session - the new features were verified live on the existing Workbench 0.8.0 overlay.

## v0.14.0 All partial items completed, image library and pre-download storage checks

Version 0.14.0 is **published** on GitHub (previous release; superseded by v0.15.0): <https://github.com/geethudinoyt/AnyOS/releases/tag/v0.14.0> (published 2027-01-01T18:50:34Z). It completed **every Partial roadmap item** (#12 first-login desktop tour, #36 all 8 verified distros with Zorin OS 18.2 Core replacing elementary OS with the owner's approval, #44 stopped-machine network adapter model + USB controller editor, #97 content update progress dialog + explicit rollback, #100 crash recovery dialog with logs and Restart & reopen display) and ships two Planned items (#41 image library manager, #107 pre-download storage alerts with one-click cleanup). Checklist: **101 done / 0 partial / 49 planned** of 150. See README "What is new in v0.14.0", `docs/PLAN.md`, `docs/HANDOFF.md`, `docs/ROADMAP.md` and `BUILD_LIST.md`.

Local unsigned builds from this checkout (release profile, `createUpdaterArtifacts: false` config override; kept for local verification, not the published assets):

| Artifact | Size | SHA-256 |
|---|---:|---|
| `AnyOS_0.14.0_x64-setup.exe` (local unsigned) | 13,741,596 bytes | `1ae35a0ed4cd140acf696cc1115352d635613c66491a021da4f2aa44a2831bd9` |
| `AnyOS_0.14.0_x64_en-US.msi` (local unsigned) | 15,171,584 bytes | `58e37a85ef66c42edf11143ed5399118ac61e5d6e5a5c75a3e651bf6d6a0f18e` |
| `anyos-build.exe` | 2,148,352 bytes | `e48966575af7bc9baa5f6c5d14b65f43e719ae2e988369195ae1dbadc024f1a2` |
| `anyos.exe` | 15,862,272 bytes | `fe5bbb4e75c37ce285f4874b9540e2487337ad188c5d3bf8c2dc6b00577e916f` |

Local helper check: installed `%LOCALAPPDATA%\AnyOS\bin\anyos-build.exe` to 0.14.0 (previous 0.13.0 binary renamed to `anyos-build-0.13.0.old.exe` while the MCP host held it), `doctor` ready (engine 11.2.0, WHPX, Workbench installed, Builder stopped), piped `build --project <temp node project> --json` returned exit 0 in 18.4 s (job `b-20270101-235105-386814`, 1 artifact `dist/out.txt` 30 B, SHA-256 `45987900a28b5ba5fb0185cfef92ac24a9ee8262f0de11d9125f5b217c6ff403`), builder stopped with `env stop --wait 60`.

### v0.14.0 published assets

Release workflow run `53180677380` succeeded for tag `v0.14.0` (Workbench image job 8m55s, installer/content job 9m17s). The draft release had all 8 assets; `bootstrap.json` (1,190 B, SHA-256 `6efaaf2c27712683c7f7694be31f96562a61d17ca31eea055b10d0bc2b5933c6`) reports version 0.14.0 with engine/workbench hashes matching the asset digests, and `latest.json` (1,842 B, SHA-256 `b6289b65589cace7104fa2222064a4fa50d76655f33695513243de3b0bd52ba4`) reports 0.14.0 with both signed updater platforms and the v0.14.0 notes. The body was replaced with the v0.14.0 highlights and the release was published with `gh release edit v0.14.0 --draft=false` on **2027-01-01T18:50:34Z** at <https://github.com/geethudinoyt/AnyOS/releases/tag/v0.14.0>.

| Asset | Size | SHA-256 |
|---|---:|---|
| `AnyOS_0.14.0_x64-setup.exe` | 15,180,665 bytes | `a19bebf668a8e0901bf3b05c5f1da04a70a94ec8450e45325c2b459e7911079d` |
| `AnyOS_0.14.0_x64-setup.exe.sig` | 436 bytes | `e93c1c361a68b6b49e8ffbe3f8a35a040b80ccba7300a95b3f610f6a71873144` |
| `AnyOS_0.14.0_x64_en-US.msi` | 17,604,608 bytes | `1d170bcf49167be7d10c3bf918ccf9f5b5dbe0dba7bcc5eb9d91b2fc312a46bf` |
| `AnyOS_0.14.0_x64_en-US.msi.sig` | 436 bytes | `d989b44f264d5d00fd8904c486820a46e376a4da41ad5df9665665fc3d8781d5` |
| `anyos-engine-0.14.0.zip` | 88,318,756 bytes | `6eaa483dbf1b2b330512e04b636af858cba931f059572176a486bf5843298d3c` |
| `anyos-workbench-0.14.0.qcow2` | 1,971,234,816 bytes (1.84 GiB) | `a675aa1f727486aa86af7cb339730dabc506e3861e0c731db9053dd067a35f13` |
| `bootstrap.json` | 1,190 bytes | `6efaaf2c27712683c7f7694be31f96562a61d17ca31eea055b10d0bc2b5933c6` |
| `latest.json` | 1,842 bytes | `b6289b65589cace7104fa2222064a4fa50d76655f33695513243de3b0bd52ba4` |

Post-publish checks: `/releases/latest/download/latest.json` and `/releases/latest/download/bootstrap.json` return HTTP 200 and report version 0.14.0; HEAD requests for all eight assets under `/releases/download/v0.14.0/` return HTTP 200 with matching `Content-Length`; the installers are signed by the production updater key used by the Release workflow. CI run `53179871553` passed on `main` at commit `762629c` (Rust tests/lints, Web build, Catalog/agent/secret checks) before the tag was pushed. The Workbench 0.14.0 image was built and published by CI (including the new desktop tour scripts) and verified through its manifest hash and public asset size; it was not booted locally in this session - the tour was verified live on the existing Workbench 0.8.0 overlay via the helper install path that updates existing machines.

## v0.13.0 Six more verified distros, UEFI boot and Gaming/Security filters

Version 0.13.0 is **published** on GitHub (previous release; superseded by v0.14.0): <https://github.com/geethudinoyt/AnyOS/releases/tag/v0.13.0> (published 2027-01-01T16:34:13Z, tag `v0.13.0` at commit `3f86661`). It advances roadmap item #36 (More verified desktop distros) from Planned to **Partial**: 7 of 8 named distros are now verified (Linux Mint 22, openSUSE Tumbleweed GNOME, Fedora Workstation 45, Pop!_OS 24.04, CachyOS, Bazzite, Kali Linux 2026.4), while elementary OS still lacks a stable direct download URL. It also adds optional UEFI (OVMF pflash) boot for UEFI-only installer media, Gaming/Security distro filters and clearer live/installer/UEFI boot hints. Checklist: 94 done / 5 partial / 51 planned of 150. See README "What is new in v0.13.0", `docs/PLAN.md`, `docs/HANDOFF.md`, `docs/ROADMAP.md` and `BUILD_LIST.md`.

Local unsigned builds from this checkout (release profile, `createUpdaterArtifacts: false` config override; kept for local verification, not the published assets):

| Artifact | Size | SHA-256 |
|---|---:|---|
| `AnyOS_0.13.0_x64-setup.exe` (local unsigned) | 13,707,406 bytes | `7d8418ae3b16e274804ecdeb3f074cd9a570e61c363e2c8536fd9b3cb058816b` |
| `AnyOS_0.13.0_x64_en-US.msi` (local unsigned) | 15,126,528 bytes | `990a6892c584d48f51049d7f21da8531e8ed72c8cdc98493f33334c91b7a426f` |
| `anyos-build.exe` | 2,144,256 bytes | `ee4b1b3e904d6629b5d89606b345583b1ed4b3a6be15a3b76b8321ea07356a7a` |
| `anyos.exe` | 15,771,648 bytes | `0be1961f63eb312136c7d0481cab0b82213e629a9b5e987287f0345990ee967a` |

Local helper check: installed to `%LOCALAPPDATA%\AnyOS\bin\anyos-build.exe` (old 0.12.0 binary moved aside while the MCP host held it), `doctor` ready, piped `build --json` returned exit 0 in 18.9 s with one artifact (`dist/out.txt`, 30 B), builder stopped afterwards.

### v0.13.0 published assets

Release workflow run `53164341010` succeeded for tag `v0.13.0` (Workbench image job 6m29s, installer/content job 12m16s). The draft release had all 8 assets; `bootstrap.json` (1,190 B, SHA-256 `83c105b7ca4e2269cd377452356e86e828f39a8198ad40fe39de97d63c1d7d21`) reported version 0.13.0 with engine/workbench hashes matching the asset digests, and `latest.json` (1,657 B, SHA-256 `c0089ea408340fa47319248d6699c31eddd151f3f093c50bb495516abf9367a0`) reported 0.13.0 with both signed updater platforms. The release was published with `gh release edit v0.13.0 --draft=false` on **2027-01-01T16:34:13Z** at <https://github.com/geethudinoyt/AnyOS/releases/tag/v0.13.0>.

| Asset | Size | SHA-256 |
|---|---:|---|
| `AnyOS_0.13.0_x64-setup.exe` | 15,145,277 bytes | `2fd747b39c20540749128d08ec563d27dcf7115fb4f66c102a05b64ec2ec7488` |
| `AnyOS_0.13.0_x64-setup.exe.sig` | 436 bytes | `a2159a8189c230a811600b4b60b908d9b9887d64093b2367800a571a374d5122` |
| `AnyOS_0.13.0_x64_en-US.msi` | 17,563,648 bytes | `c16f244a485ba36806f7c3524f1f32ed2c7783a22fcef91312b7e0595d7ca86c` |
| `AnyOS_0.13.0_x64_en-US.msi.sig` | 436 bytes | `6e277f2c2b8662865f8c6c0a45daf1e87903ed792fd8b4f56808003a1b937124` |
| `anyos-engine-0.13.0.zip` | 88,318,756 bytes | `8ffa57450aa8098450eb9ec3d0d1f410033f0a7dace945c27461684330bfed35` |
| `anyos-workbench-0.13.0.qcow2` | 1,974,212,096 bytes (1.84 GiB) | `97ae660b8d639e0ee2ae89c3c06ebc1e121aa5ce35b7c0644ff4a6ddf96bf84a` |
| `bootstrap.json` | 1,190 bytes | `83c105b7ca4e2269cd377452356e86e828f39a8198ad40fe39de97d63c1d7d21` |
| `latest.json` | 1,657 bytes | `c0089ea408340fa47319248d6699c31eddd151f3f093c50bb495516abf9367a0` |

Post-publish checks: `/releases/latest/download/latest.json` and `/releases/latest/download/bootstrap.json` return HTTP 200 and report version 0.13.0 (the updater notes carry the six new distros, UEFI boot, Gaming/Security filters and boot hints); HEAD requests for all eight assets under `/releases/download/v0.13.0/` return HTTP 200 with matching `Content-Length`; the installers are signed by the production updater key used by the Release workflow. CI run `53163579962` passed on `main` at commit `3f86661` (Rust tests/lints, Web build, Catalog/agent/secret checks) before the tag was pushed. The Workbench 0.13.0 image was built and published by CI and verified through its manifest hash and public asset size; it was not booted locally in this session.

## v0.12.0 Install previews, catalog check, glossary, update history and cached images

Version 0.12.0 is **published** on GitHub (previous release; superseded by v0.13.0): <https://github.com/geethudinoyt/AnyOS/releases/tag/v0.12.0> (published 2027-01-01T05:20:38Z from tag `v0.12.0` at commit `47dfc2f`). It ships 5 more verified roadmap items (checklist 94 done / 4 partial / 52 planned of 150): exact app install preview with download/disk sizes and free-space warnings (#29), App catalog refresh check (#34), plain-language "What does this mean?" glossary with "Why this matters" (#5), local update history in Release notes (#101) and explicit cached-image reuse (#42). It also fixes a Packs space-warning unit bug (MB compared to MB), nested-dialog Escape handling, and the Workbench build script now verifies the rolling Debian 13 cloud image against the current official `SHA512SUMS` instead of a stale hard-coded hash. See README "What is new in v0.12.0", `docs/ROADMAP.md`, `docs/PLAN.md`, `docs/HANDOFF.md` and `BUILD_LIST.md`.

Construction note: the first `v0.12.0` tag (run `53091241354`) failed in the Workbench build because the Debian 13 `trixie/latest` image had rolled and no longer matched the script's pinned SHA-512. After fixing `scripts/build-workbench.sh` (commit `47dfc2f`), the tag was recreated on that commit; Release run `53091607504` succeeded (Workbench image job 9m25s, installer/content job 9m38s) and the draft release was verified and published.

### v0.12.0 published assets

| Asset | Size | SHA-256 |
|---|---:|---|
| `AnyOS_0.12.0_x64-setup.exe` | 15,140,617 bytes | `f64d2ebee6f6d9b363f0281eb5b880c091a77c7da018a71c11d9983906340e63` |
| `AnyOS_0.12.0_x64_en-US.msi` | 17,559,552 bytes | `916394cc37bed75489974b5555739e2804af2b7e508e18d75e544fefe57f2d32` |
| `anyos-engine-0.12.0.zip` | 88,318,756 bytes | `21eb36393d9fa268db95571e854426e39dbe4aabd4cfa5291d4508a383370c77` |
| `anyos-workbench-0.12.0.qcow2` | 1,971,526,656 bytes (1.84 GiB) | `b9886e8c78b1599b65dc273522ce7f6398ce88cdea43ad6d43002752d563bdf0` |
| `bootstrap.json` | 1,190 bytes | `4a54420447f27c35ccfe122d112116c28716f6ba37fa3544750ec414dd27513d` |
| `latest.json` | 1,666 bytes | `e15a716c2996c765b7135cf5319d6360f22a4825f18e4b8fd9d1e5de64f8df8f` |

The release also carries `AnyOS_0.12.0_x64-setup.exe.sig` and `AnyOS_0.12.0_x64_en-US.msi.sig` (minisign updater signatures). Public asset URLs all returned HTTP 200 with matching `Content-Length`, and `/releases/latest/download/bootstrap.json` + `latest.json` report version 0.12.0. The published installers are signed by the production updater key used by the Release workflow.

Local unsigned builds from this checkout (release profile, `createUpdaterArtifacts: false` config override; kept for local verification, not the published assets):

| Artifact | Size | SHA-256 |
|---|---:|---|
| `AnyOS_0.12.0_x64-setup.exe` (local unsigned) | 15,139,061 bytes | `62bf7ec2de3a18b1e9a17042e5c006a72713db97e2e2c1501d7a258f1766da81` |
| `AnyOS_0.12.0_x64_en-US.msi` (local unsigned) | 17,555,456 bytes | `7e535697c911ed4e5f01298cb5391076f3d8223486db99de0ba0b467987ac85f` |
| `anyos-build.exe` | 2,143,744 bytes | `f35053928d33aa8457623c23b1149445b479db0492531d97cb2bdca39308155f` |
| `anyos.exe` (after bundle type patching) | 15,752,704 bytes | `b7f5330fd27b8ab4315754e75cf6a3b68bd59ff73dbade198106ac8a1248a6f4` |

The installed local Dev helper at `%LOCALAPPDATA%\AnyOS\bin\anyos-build.exe` was updated to 0.12.0, passes `doctor` (status ready) and the piped-capture build test returned exit 0 with valid JSON in 20.4 s.

## v0.11.0 Sharing, Packs, Library shortcuts and Help Center

Version 0.11.0 is the current source release on `main`. It has **not** been tagged or published on GitHub yet; the last published GitHub release is v0.8.0 below. It ships 9 more verified roadmap items (checklist 89 done / 7 partial / 54 planned of 150): guided shared-folder demo (#11), Did-you-know loading/empty/success tips (#14), Pack Update (#18), per-pack Keep/Deep-clean removal (#20), hardware-aware Pack recommendations (#26), Library app shortcuts for installed GUI apps (#27), offline Help Center with 12 guides (#106), first-command Shell starter milestone (#149) and a tailored What's New tour (#150). See README "What is new in v0.11.0", `docs/ROADMAP.md` and `BUILD_LIST.md`.

Local unsigned builds from this checkout (release profile, `createUpdaterArtifacts: false` config override):

| Artifact | Size | SHA-256 |
|---|---:|---|
| `AnyOS_0.11.0_x64-setup.exe` | 15,119,035 bytes | `d477abd48786bc544782c6a8ee74ccbd2c1de6d52564bc9c2d3d7de82134a5ad` |
| `AnyOS_0.11.0_x64_en-US.msi` | 17,534,976 bytes | `85b9aa925c0a8e259da5c0f1895ef267ceea8868a37b84e5b4a3b056b3406849` |
| `anyos-build.exe` | 2,143,744 bytes | `d89a9ab44539ff22d689f6258a0af2a7d42c69cc9d6eb5463e1051b7fb1debcc` |
| `anyos.exe` (after bundle type patching) | 15,711,232 bytes | `7338bd87b7e6798851341b9fd9746a3e6ea5452841318fb8114846acf6499b56` |

No v0.11.0 engine/Workbench content release or updater signatures were produced locally; push a `v0.11.0` tag to let the Release workflow build and publish those with the production signing key. The installed local Dev helper at `%LOCALAPPDATA%\AnyOS\bin\anyos-build.exe` was updated to this build and passes `doctor` and the piped-capture build test.

## v0.10.0 Next feature batch (roadmap audit + 15 items)

Version 0.10.0 is the current source release on `main`. It has **not** been tagged or published on GitHub yet; the last published GitHub release is v0.8.0 below. It ships 15 verified roadmap items (80/150 done, 11 partial, 59 planned): contextual Help (#6), first-run PC check wizard (#8), Find a Linux alternative search (#23), one-click Flatpak + Flathub (#30), Starter essentials pack (#32), post-install Open app toast (#35), distro filters/sorting (#37), beginner + compatibility badges (#38/#39), custom ISO auto-detection (#40), release notes & update history viewer (#109), update signing key panel (#119), guest port auto-preview (#132), interactive Learn lessons (#144), and Terminal/toast Explain (#145). See README "What is new in v0.10.0", `docs/ROADMAP.md` and `BUILD_LIST.md`.

Local unsigned builds from this checkout (release profile, `createUpdaterArtifacts: false` config override):

| Artifact | Size | SHA-256 |
|---|---:|---|
| `AnyOS_0.10.0_x64-setup.exe` | 15,104,048 bytes | `c1f613b47c53824b6351a9ccf68c92f0dae71c735e574ed7d8fb47f5fc544668` |
| `AnyOS_0.10.0_x64_en-US.msi` | 17,518,592 bytes | `7489dc1403a5d156fdbe9a286a6d988f3fcc437f7450bd10907fa7765d1b2678` |
| `anyos-build.exe` | 2,143,744 bytes | `54cc19fe7052ba954f82e4d62cabaf08d5d6b63bc45c1dcf34393cb804440ec0` |
| `anyos.exe` (after bundle type patching) | 15,688,192 bytes | `2f2e498ce7582cfc8a5df11b30eb6195a513004c6d207d04e52d35e957358491` |

No v0.10.0 engine/Workbench content release or updater signatures were produced locally; push a `v0.10.0` tag to let the Release workflow build and publish those with the production signing key. The installed local Dev helper at `%LOCALAPPDATA%\AnyOS\bin\anyos-build.exe` was updated to this build and passes `doctor` and the piped-capture build test.

## v0.9.0 Library-first setup, AnyOS Build, security and polish

Version 0.9.0 is the current source release on `main`. It has **not** been tagged or published on GitHub yet; the last published GitHub release is v0.8.0 below. It includes the Library-first setup flow, AnyOS Build CLI/MCP worker and `anyos-build connect/install/doctor`, the security/bug-hunt fixes (zip 9.9.0 and other RustSec updates, Windows builder pipe-inheritance fix, strict YAML recipes, stronger rolling checksums, atomic agent configs) and the polish round (React 19 / Vite 8 / TypeScript 7 with on-demand screens, Escape-to-close dialogs, accessible command palette, crash guard, internal single-instance guard and `time` crate). See README "What is new in v0.9.0" and `docs/AGENT_BUILD.md` for evidence.

Local unsigned builds from this checkout (release profile, `createUpdaterArtifacts: false` config override):

| Artifact | Size | SHA-256 |
|---|---:|---|
| `AnyOS_0.9.0_x64-setup.exe` | 15,080,204 bytes | `24e83db47569cdebbd7760f45ac86ec772beae5802d997e175754b2de232dba9` |
| `AnyOS_0.9.0_x64_en-US.msi` | 17,489,920 bytes | `aaaff105bc90f2ea8b179cfb63bf42a93c06b5072e4f33a1dc3a7e3e86a96976` |
| `anyos-build.exe` | 2,143,744 bytes | `2b9bd601a9267c91c2bcef38a5f78262c7a65cd9e05d87c4ca0b029743bfa2a0` |
| `anyos.exe` (after bundle type patching) | 15,648,768 bytes | `1288a7090f0c2a1d12ea0a4313ca4020d863da83c9db7e653f9d1f81ef24d12b` |

No v0.9.0 engine/Workbench content release or updater signatures were produced locally; push a `v0.9.0` tag to let the Release workflow build and publish those with the production signing key. The installed local Dev helper at `%LOCALAPPDATA%\AnyOS\bin\anyos-build.exe` was updated to this build and passes `doctor` and the piped-capture build test.

## v0.8.0 files, sharing & privacy

Version 0.8.0 ships the next roadmap batch (13 items): a per-machine offline practice network kill switch (nftables inside Linux, live toggle and on every start); a built-in Files browser over SSH (preview, upload, download, new folder, rename, delete); shared-folder sync controls (pause/resume, Sync now, 2-60 s interval, skip names); a sync activity log; a shared-folder health check with repair; sending files to another machine; a "Send to PC (AnyOS)" Thunar right-click action; local clipboard history with an auto-clear timer and a never-remember-secrets rule; ephemeral machines that reset to a clean overlay on every shutdown (shared files kept); a secure-wipe disk option on delete; and clear secret warnings on backups and config export. See `docs/ROADMAP.md` (13 shipped v0.8.0, 11 v0.7.0, 10 v0.6.0, 15 v0.5.1, 11 v0.5.0, 5 earlier, 13 partial, 72 planned) and `docs/PLAN.md` section "v0.8.0" for E2E evidence.

### v0.8.0 published

CI run `52447507719` passed and Release workflow run `52447519663` succeeded (Workbench image job 9m09s, installer and content job 13m16s). Published at <https://github.com/geethudinoyt/AnyOS/releases/tag/v0.8.0> on 2026-12-29T04:41:25Z with 8 assets:

| Asset | Size | SHA-256 |
|---|---:|---|
| `AnyOS_0.8.0_x64-setup.exe` | 14,143,940 bytes | `7ff90038824713e9b8bb715aa82f4e1ba39f402c5b059aa8cbfade4dca5e4d3a` |
| `AnyOS_0.8.0_x64_en-US.msi` | 16,191,488 bytes | `b006e09be66fbb794d22cdbbeb5d8c9c1c362ad53646f1d563571c156d696d54` |
| `anyos-engine-0.8.0.zip` | 88,318,756 bytes | `88a6cc3fc13cf7278cba33933e3d2a9d13c413d0ef528a2d680ca5ba4782d28b` |
| `anyos-workbench-0.8.0.qcow2` | 1,977,318,912 bytes (1.84 GiB) | `27f911b915615d22ca33402a9498901e70d3d384436c2d4dcd3aeff5085a4863` |

Public bootstrap.json and latest.json report 0.8.0 with matching hashes/notes; all asset URLs return HTTP 200 with matching lengths. Release body updated with the v0.8.0 highlights.

## v0.7.0 graphics, power & responsiveness

Version 0.7.0 ships the next roadmap batch (11 items): Low/Balanced/High performance modes in Tune; a reliable opt-in Hardware 3D (virgl) presenter with automatic VNC fallback; "What can this PC run?" per-app GPU guidance on the GPU & CUDA page; automatic idle suspend/resume with a Keep-running-while-away switch; pause on battery and resume on AC; quiet mode (also with Windows Battery Saver); a host CPU load guard; optional Workbench preload at launch; a Linux volume/mute popover in the desktop toolbar; remembered window size and position; and a restore-point retention policy. See `docs/ROADMAP.md` (11 shipped v0.7.0, 10 v0.6.0, 15 v0.5.1, 11 v0.5.0, 5 earlier, 13 partial, 85 planned) and `docs/PLAN.md` section "v0.7.0" for E2E evidence.

### v0.7.0 published

CI run `52387454062` passed and Release workflow run `52387478116` succeeded (Workbench image job 7m43s, installer and content job 11m39s). Published at <https://github.com/geethudinoyt/AnyOS/releases/tag/v0.7.0> on 2026-12-28T21:38:00Z with 8 assets:

| Asset | Size | SHA-256 |
|---|---:|---|
| `AnyOS_0.7.0_x64-setup.exe` | 14,078,650 bytes | `017274396c8c1e1aa487d4ce8c71bdb3a9009615a1cc0d4472b6959759d462b5` |
| `AnyOS_0.7.0_x64_en-US.msi` | 16,105,472 bytes | `5b1d04dbd6d57efc3f2f7479b2f136e19fad4f9e35c1e8c56b79b870075cc747` |
| `anyos-engine-0.7.0.zip` | 88,318,756 bytes | `af6f14b2dfc8d160466e1efc801778a104eed9b8a913fbe7b8a14d4470bc37d0` |
| `anyos-workbench-0.7.0.qcow2` | 1,979,932,160 bytes (1.84 GiB) | `3005003beae908bb233b863a2e8e36eb4686c5a48655036e23a4cb266c87eef4` |

Public bootstrap.json and latest.json report 0.7.0 with matching hashes/notes; all asset URLs return HTTP 200 with matching lengths. Release body updated with the v0.7.0 highlights.
