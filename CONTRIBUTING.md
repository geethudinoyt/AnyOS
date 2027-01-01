# Contributing to AnyOS (CDVG)

Thanks for helping. This is a Windows desktop app (Tauri 2 + React + Rust) that
runs Linux machines through QEMU/WHPX.

## Getting set up

- Windows 10/11, Node 20+, Rust stable
- QEMU is optional for development: install it from the app (Settings →
  Install QEMU), point `ANYOS_QEMU` at a build, or run
  `scripts/bundle-qemu.ps1` to ship one inside the app
- `npm install`, then `npm run tauri dev`

## Agent sessions and session continuity

AI agents working in this repository must follow [AGENTS.md](AGENTS.md): every
verified milestone is committed, pushed to `main`, built and published as a
GitHub Release before it counts as done. The current progress and exact resume
steps are kept in [docs/HANDOFF.md](docs/HANDOFF.md) so deleting a chat session
never loses work.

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
