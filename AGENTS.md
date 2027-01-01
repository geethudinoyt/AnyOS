# AnyOS agent instructions

These instructions are permanent and apply to every AI agent or developer
session working in this repository. Read them before starting work and follow
them at the end of every milestone.

## The golden rule: a milestone is not finished until it is on GitHub

Sessions get deleted, context is lost and local machines disappear. Never leave
verified work only in chat, in a working tree or on one computer. Every **real
working milestone** must be committed, pushed to GitHub and released before it
counts as done.

A real working milestone means a feature, fix or batch that:

- works in the real app (and real guest VM where applicable), not only in unit
  tests or mocks;
- has honest roadmap and documentation updates;
- passes the project gates below; and
- is recorded in `docs/HANDOFF.md` so the next session can resume without this
  chat history.

## Start every session here

1. Run `git status`, `git log -5 --oneline` and `git fetch origin` to see the
   real state of the repository.
2. Read `docs/HANDOFF.md` first. It is the resume point: what shipped, what is
   left, what was in progress and which environment steps are needed.
3. Read `BUILD_LIST.md`, `docs/ROADMAP.md`, `docs/PLAN.md` and
   `docs/release.md` for the checklist, evidence and artifact hashes.
4. Do not repeat already-numbered milestones. Continue from the handoff notes.

## End every milestone here

Do these in order. Do not skip the push or release steps.

1. **Finish and verify.**
   - Implement the change and test it in the real debug app and a real VM
     where relevant, then in the release build.
   - Tick a roadmap item only after it is genuinely verified; otherwise keep
     it partial/planned and write the honest gap in `docs/ROADMAP.md`.
   - Never claim a test passed unless you actually ran it.

2. **Update the records.**
   - `BUILD_LIST.md` and `docs/ROADMAP.md`: statuses, counts and evidence.
   - `docs/PLAN.md`: what was built, live-verification notes and honest
     caveats.
   - `docs/HANDOFF.md`: current state, what is next and exact resume steps.
   - If the app version changes: bump `package.json`, `package-lock.json`,
     `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock`, `src-tauri/tauri.conf.json`,
     in-app version fallbacks, `.github/workflows/release.yml` default version
     and notes, `src/data/release-notes.ts`, `src/components/WhatsNewModal.tsx`
     and `README.md` ("What is new in vX.Y.Z").

3. **Run the gates.**
   ```powershell
   npm ci
   npm run build
   npm audit
   cargo fmt --manifest-path src-tauri/Cargo.toml --check
   cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
   cargo test --manifest-path src-tauri/Cargo.toml
   cargo test --manifest-path src-tauri/Cargo.toml -- --ignored
   cargo audit --file src-tauri/Cargo.lock
   python scripts/validate_catalog.py
   python -m py_compile image/anyos-welcome.py
   python scripts/scan-secrets.py
   ```
   The ignored test is a live network checksum test; run it when the network
   allows and record the result. If the online catalog check cannot reach one
   mirror, record which URL failed and still run
   `python scripts/validate_catalog.py --skip-network` for schema validation.

4. **Build and record the release artifacts.**
   - Build the unsigned local bundles with a temporary config override:
     `{"bundle":{"createUpdaterArtifacts":false}}`, for example
     `node_modules\.bin\tauri.cmd build --config <temp-json>`, then
     `cargo build --manifest-path src-tauri/Cargo.toml --release --bin anyos-build`.
   - Record sizes and SHA-256 hashes of the NSIS setup, MSI, `anyos-build.exe`
     and `anyos.exe` in `docs/release.md` and `docs/PLAN.md`.
   - Reinstall the helper to `%LOCALAPPDATA%\AnyOS\bin\anyos-build.exe`, run
     `anyos-build doctor`, run a piped `build --json` test, and record the
     result. Never leave a build VM or test VM running.

5. **Commit and push.**
   ```powershell
   git add -A
   git commit -m "release: AnyOS vX.Y.Z - <short summary>"
   git push origin main
   ```
   Wait for the CI run on `main` to pass (`gh run list`, `gh run view`). Do not
   report a milestone as delivered before CI is green.

6. **Publish the release on GitHub.**
   - Every version milestone gets a GitHub Release. Do not let the last
     published release fall behind several versions.
   - Push the version tag to trigger the Release workflow
     (`git tag vX.Y.Z && git push origin vX.Y.Z`) or run it with
     `gh workflow run release.yml`. The workflow uses the repository signing
     secrets, builds signed installers, the Engine/Workbench content and the
     updater manifest, and creates a **draft** GitHub Release.
   - Wait for the Release workflow, verify the draft assets and hashes, publish
     the release (`gh release edit vX.Y.Z --draft=false`), and record the
     published URL, date, asset sizes and hashes in `docs/release.md`. Commit
     and push that documentation update and confirm CI is still green.
   - If the release workflow fails, record the failure and exact next step in
     `docs/HANDOFF.md`, push it, and do not silently ignore it.

7. **Leave a clean machine.**
   - Stop AnyOS, VMs and background dev servers you started.
   - Remove temporary test files from shared folders/caches unless they are
     intentional fixtures.
   - Update `docs/HANDOFF.md` with the final commit, CI run, release URL and
     the next task.

## If the session must stop mid-milestone

Do not lose progress:

- If the work is unfinished but the tree is safe to share, commit it with a
  clear `wip:` message and update `docs/HANDOFF.md` with what works, what is
  broken, files touched and the exact next commands.
- If unfinished work is not safe to share, write the same details into
  `docs/HANDOFF.md`, commit and push only that progress note, and leave the
  unfinished files clearly listed in the handoff.
- Never rely on chat history as the only record of a decision or a test result.

## Safety and honesty

- Never commit secrets, tokens, private keys, `%LOCALAPPDATA%\AnyOS` data, VM
  disks or personal machine details. Run `scripts/scan-secrets.py` before every
  push.
- Keep roadmap claims honest: a feature is only `Shipped` when it works in the
  real app, and caveats belong in the docs.
- Do not force-push `main` or rewrite published history.
- Prefer small, verified milestones over one huge unverified batch.
