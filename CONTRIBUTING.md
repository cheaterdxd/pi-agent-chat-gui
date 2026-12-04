# Contributing

Thanks for helping make PI GUI clearer, safer, and more useful. Before opening a pull request, please read the [README](README.md), especially **Data ownership and safety**, and check whether the change respects PI's ownership of sessions, configuration, and authentication.

## Development setup

- Windows with the MSVC Rust toolchain and Windows SDK is the supported development environment.
- Install Rust stable and Node.js. Node is used by the offline PI fixture and the bundled-font check.
- PI credentials and a live PI installation are not needed for the normal test suite.

Run the same checks used in CI from the repository root:

```powershell
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked --release
node scripts/check-ui-fonts.mjs
```

## Change guidelines

- Keep transport, domain state, rendering, and persistence concerns separated. Do not perform blocking filesystem or process I/O on the UI thread.
- Preserve JSONL framing, request correlation, process-generation barriers, and settled-run semantics. An abort acknowledgement is not proof that a run has finished.
- PI owns transcript files and live configuration. Persist only the GUI's supported metadata and drafts; never silently rewrite PI-owned files or overwrite external edits.
- Never replay prompts or queue entries automatically. Preserve duplicate queued text and require an explicit user action before recovered text is sent.
- Keep preview behavior explicitly simulated. Automated tests should use the offline fixture and synthetic data, not a real provider or personal workspace.
- Add regression tests for state transitions and failure cases. Update the relevant documentation when user-visible behavior or a safety boundary changes.
- Keep the interface chat-focused, keyboard-operable, and readable in both themes. Avoid adding IDE features without an explicit product decision.

## Pull requests

Please include:

1. A concise explanation of the user-visible change and its motivation.
2. The checks you ran and any checks you could not run.
3. Tests for regressions and documentation updates where appropriate.
4. Screenshots only when useful, using synthetic data and removing personal paths, session IDs, prompts, and credentials.

Do not claim native UI, real-provider, portable PI, accessibility, or performance validation unless that specific check was performed. Keep evidence tied to the exact source or artifact tested.
