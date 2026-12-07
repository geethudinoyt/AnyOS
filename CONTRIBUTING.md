# Contributing to AnyOS (CDVG)

Thanks for helping. This is a Windows desktop app (Tauri 2 + React + Rust) that
runs Linux machines through QEMU/WHPX.

## Getting set up

- Windows 10/11, Node 20+, Rust stable
- QEMU 11.x installed (`C:\Program Files\qemu`) or `ANYOS_QEMU` pointing at it
- `npm install`, then `npm run tauri dev`

## Before you open a pull request

Run exactly what CI runs:

```powershell
npx tsc --noEmit
npm run build
cd src-tauri; cargo test --lib
```

Keep changes focused. A PR that fixes one thing and reformats three files is hard
to review. Match the style around you: comments explain *why*, not *what*.

## Things that need care

- `src-tauri/src/vm.rs` holds the engine flags. Changing them can break boot for
  every machine; test with a real guest, not just `cargo test`.
- The guest agent is embedded with `include_str!`; editing
  `src-tauri/agent/anyos-agent.py` requires a rebuild before the guest sees it.
- Never commit keys, tokens, `%APPDATA%\AnyOS`, VM disks, or screenshots of a
  real desktop with personal content. `scripts/scan-secrets.py` checks the tree.

## Reporting a security issue

See [SECURITY.md](SECURITY.md) — please use private reporting, not an issue.
