# Repository guidance

PI GUI is a Windows-first native Rust/egui control surface for an existing PI agent installation. It is an agent harness, not an IDE: do not add an editor, file browser, Git manager, embedded terminal, or bundled PI/Node runtime without an explicit product decision. `--demo` is simulated and must never be presented as connected to PI.

## Ownership and safety

- PI owns its authentication, live provider configuration, transcripts, tools, queue, and runtime state. The GUI may persist only its supported projects, stable session references, drafts/recovered text, and GUI settings. Never directly rewrite PI session files or silently overwrite external edits.
- Live and preview modes have separate storage. Restore is disconnected and must never auto-connect, replay input, or create a replacement PI conversation for a missing PI file.
- Project trust is not a sandbox. Do not auto-approve untrusted directories or execute model output during rendering.
- Discovery/import is explicit and bounded. It adds a reference, not a replacement transcript; it must not connect or execute work. Rename/move/delete operate on GUI metadata only and require a settled run, disconnected PI, and writable GUI storage.
- Drafts and backups are plaintext. Preserve clear user-facing warnings and avoid logging prompts, credentials, session contents, or private paths.

## RPC and run lifecycle

- Preserve newline-delimited JSON framing, request IDs, generation-scoped events, transition barriers, bounded transport, and graceful shutdown of only GUI-owned processes.
- Prompt/abort acknowledgement is not completion; `agent_settled` owns run completion. Never replay a task after a crash.
- Clear queued work before abort and preserve returned text for manual recovery. PI 1.7.0 exposes two string-lane snapshots and whole-lane clear, without item IDs or per-item mutation. Never simulate per-item edit/delete by silently clearing and requeueing.
- Only queue-update snapshots own the displayed pending state. Old clear acknowledgements must not erase a newer snapshot.

## Persistence and UI

- Workspace schema 3 includes persisted title locks. Schema 1/2 migrations are strict and all-or-nothing, preserving the original backup. Do not change schemas without migration and recovery tests.
- Keep the UI thread free of blocking I/O. Keep transport, domain state, rendering, and persistence responsibilities separate.
- Preserve chat as the primary surface; model/thinking selection stays by Send, session controls stay in Session/settings, and Run & queue remains reachable on narrow windows.
- Preserve visible control boundaries, selected-text contrast, keyboard focus, both themes, and the shared theme tokens. Keep demo content visibly illustrative.
- Read [UI design](docs/UI_DESIGN.md), [persistence boundaries](docs/GUI_PERSISTENCE.md), and the relevant feature document before changing architecture or UX behavior.

## Validation

Use the checks in [CONTRIBUTING.md](CONTRIBUTING.md). Automated state tests must use synthetic fixtures and must not require PI credentials or a model call. Native UI, real-provider, portable PI, minimum-Rust-version, accessibility, and performance claims require evidence from those specific checks; do not infer them from unit tests or OCR alone.

Do not commit secrets, local workspaces, PI session files, private screenshots, installers, build output, or local test artifacts. Do not overwrite a running executable or discard a user's active run to bypass a review guard.
