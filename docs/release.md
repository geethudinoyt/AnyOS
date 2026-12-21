# Releasing AnyOS

Two different signatures are involved, and they solve different problems.

| | What it proves | Status |
|---|---|---|
| **Update signature** (minisign) | the update you download was built by you, not swapped in transit | wired, key generated, artifacts signed |
| **Authenticode** (Windows code signing) | Windows trusts the publisher, so SmartScreen stops warning | **not done** â€” needs a certificate you buy |

The updater will refuse an update whose minisign signature does not match, even
if the file is served over HTTPS. That is the important one for safety. The
missing one only affects first-run warnings.

## One-time setup (already done on this machine)

```powershell
npx tauri signer generate -w $env:USERPROFILE\.tauri\anyos.key
```

That produces:

- `%USERPROFILE%\.tauri\anyos.key` â€” **private**, never commit, never upload
- `%USERPROFILE%\.tauri\anyos.key.pub` â€” public, already in `tauri.conf.json`
- the password for the key is stored beside it in `anyos.key.password`

**Back both files up offline.** If the key or password is lost, existing installs
can never be updated again â€” they will reject every future build.

For CI, set:

```
TAURI_SIGNING_PRIVATE_KEY          # the key file contents or a path to it
TAURI_SIGNING_PRIVATE_KEY_PASSWORD # its password
```

## Cut a release

1. Bump the version in three places (`src-tauri/tauri.conf.json`,
   `package.json`, `src-tauri/Cargo.toml`).
2. Build with the key in the environment:

   ```powershell
   $env:TAURI_SIGNING_PRIVATE_KEY = Get-Content "$env:USERPROFILE\.tauri\anyos.key" -Raw
   $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = Get-Content "$env:USERPROFILE\.tauri\anyos.key.password" -Raw
   npm run tauri build
   ```

3. Collect from `src-tauri/target/release/bundle/`:

   - `msi/AnyOS_<version>_x64_en-US.msi` + `.msi.sig`
   - `nsis/AnyOS_<version>_x64-setup.exe` + `.exe.sig`

   The `.sig` files are the updater signatures for those exact installers. If
   either signature is missing, the build was made without
   `createUpdaterArtifacts` or without the signing key in the environment.

4. Write `latest.json` next to them:

   ```json
   {
     "version": "0.2.0",
     "notes": "What changed in this build.",
     "pub_date": "2026-12-06T00:00:00Z",
     "platforms": {
       "windows-x86_64": {
         "signature": "<contents of AnyOS_0.2.0_x64-setup.exe.sig>",
         "url": "https://github.com/geethudinoyt/AnyOS/releases/download/v0.2.0/AnyOS_0.2.0_x64-setup.exe"
       },
       "windows-x86_64-msi": {
         "signature": "<contents of AnyOS_0.2.0_x64_en-US.msi.sig>",
         "url": "https://github.com/geethudinoyt/AnyOS/releases/download/v0.2.0/AnyOS_0.2.0_x64_en-US.msi"
       }
     }
   }
   ```

   `signature` is the **file contents**, not a path. The `-msi` entry is
   optional; NSIS is what most people install, so `windows-x86_64` matters most.

5. Publish a GitHub release tagged `v<version>` with the installers, the updater
   archives, the `.sig` files and `latest.json`.

6. The app checks
   `https://github.com/geethudinoyt/AnyOS/releases/latest/download/latest.json`
   (already configured in `tauri.conf.json`). Change that endpoint in one place
   if you host releases elsewhere.

## Rollback

Delete or replace `latest.json` with a file describing the previous version.
Clients only move forward, so a bad build is fixed by shipping a higher version
whose `url` points at the good installer.

## What is still missing

- **Authenticode certificate.** Buy one (OV or EV), then either set
  `bundle.windows.certificateThumbprint` or a custom `signCommand` in
  `tauri.conf.json`. This is a purchase, not a code change.
- **Repository secrets.** `.github/workflows/release.yml` now builds the signed
  installers on a `v*` tag and opens a draft release, but it needs
  `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` set in
  the repository. The draft is published by hand after checking the installers.

