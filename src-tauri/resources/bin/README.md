# Bundled host helpers

Release builds run `scripts/prepare-host-tools.ps1` before `tauri build` to
place a portable Win32-OpenSSH client here (`ssh.exe`, `scp.exe`,
`ssh-keygen.exe` and their DLLs). AnyOS looks in this folder before falling
back to tools already on the PC, so a clean Windows machine does not need
OpenSSH preinstalled.

The binaries are not committed to the repository. The build script downloads a
pinned upstream release, verifies its SHA-256 and records the licence notices in
`THIRD_PARTY_NOTICES.md`.
