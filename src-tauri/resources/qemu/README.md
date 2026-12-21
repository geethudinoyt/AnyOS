# Bundled QEMU (optional)

AnyOS looks for QEMU in this order:

1. `ANYOS_QEMU` (an exe or a folder) when set.
2. A copy shipped inside the app — this folder, bundled as a Tauri resource.
3. Common Windows install locations (`C:\Program Files\qemu`, winget, scoop,
   chocolatey) and then `PATH`.

If no QEMU is found, the app offers a one-click install (winget) instead of
just failing.

To ship QEMU with a release build, run `scripts/bundle-qemu.ps1` before
`npm run tauri build`. It copies the QEMU runtime from an installed copy into
this folder; the binaries are gitignored on purpose and are not committed.
QEMU is GPLv2 licensed — see the repository `NOTICE` file.
