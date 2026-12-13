# PI GUI

**A control surface that knows who owns the agent.**

PI GUI is a native, Windows-first workspace for the PI coding agent. It connects to an existing PI installation over JSONL RPC; it does not try to become a second agent, an IDE, or a runtime manager. PI remains authoritative for conversations, authentication, provider configuration, and execution. The GUI focuses on making sessions, tool activity, context, and recovery understandable—and keeping consequential actions explicit.

> Not another IDE. Not a bundled runtime. No pretend queue editing.

[Architecture and design](docs/GUI_PROPOSAL.md) · [Current capabilities and limits](docs/COMPATIBILITY.md) · [Project/session management](docs/SESSION_MANAGEMENT.md) · [Queue recovery](docs/QUEUE_RECOVERY.md) · [Composer autocomplete](docs/COMPOSER_AUTOCOMPLETE.md)

![PI GUI in disconnected live mode](docs/screenshots/chat-rework-live-light.png)

*The screenshot shows a disconnected interface; it is not evidence of a live PI connection or task.*

## What makes it different

- **PI owns the source of truth.** Session transcripts and live configuration stay with PI. Rename, move, delete, and import change GUI metadata and references; they do not rewrite PI conversation files or working folders.
- **Recovery is deliberate.** A restored or rejected prompt goes back into the composer for review. It is never replayed or sent automatically. Stop clears pending queue lanes before aborting the active run.
- **The interface does not invent capabilities.** PI 1.7.0 exposes queue snapshots as strings, without item IDs or per-item mutation. PI GUI supports whole-lane operations and manual recovery instead of simulating item editing.
- **Preview is honestly a preview.** `--demo` uses illustrative in-memory content; it does not connect to PI, call a model, or read live GUI storage.
- **No hidden runtime or IDE scope.** PI and Node are not bundled. There is no editor, embedded terminal, file browser, or claim that project trust is an OS sandbox.

## Features

- Start and control an existing PI process through newline-delimited JSON-RPC, with request correlation and lifecycle-aware streaming.
- View conversation messages, tool activity, reported context usage, and session details.
- Group session references into projects; keep GUI-side drafts and recovered text.
- Rename or move sessions, delete GUI references with confirmation, and explicitly discover/import existing PI sessions from selected locations.
- Search session/project metadata and organize sessions without changing PI's underlying session order.
- Inspect both queue lanes, clear them with confirmation, and manually restore PI-returned text to the composer.
- Choose a model and supported thinking level from PI's live catalog. Provider authentication and live configuration remain PI-owned.
- Complete PI slash commands from `get_commands` and search `@file` names in the active session's working folder; selected files are read only when explicitly sent. See [composer autocomplete and its limits](docs/COMPOSER_AUTOCOMPLETE.md).
- Paste clipboard images into the live composer with **Ctrl+V** or its image button, preview/remove attachments, and send actual PNGs with an idle **New task**. Supports image-only messages; unaccepted images remain available for manual retry. [Image paste behavior and verification](docs/COMPOSER_IMAGES.md).

See [current compatibility and acceptance boundaries](docs/COMPATIBILITY.md) and the [feature ship plan](docs/FEATURE_SHIP_PLAN.md). This is an alpha project; several UI, platform, and real-PI acceptance checks remain open.

## Requirements

- Windows development currently targets the MSVC toolchain. Install Rust stable, Visual Studio C++ Build Tools, and the Windows SDK.
- Live mode requires an existing PI installation and valid PI authentication. An npm-installed PI also needs its own Node runtime.
- **PI and Node are not bundled.** Portable-PI compatibility has not been established.

## Run

Build and launch the live app:

```powershell
cargo run --locked
```

Or build a release executable:

```powershell
cargo build --locked --release
.\target\release\pi-harness-gui.exe
```

To open the isolated illustrative preview:

```powershell
cargo run --locked -- --demo
```

The Windows scripts `scripts/run.ps1` and `scripts/run-preview.ps1` launch live and preview modes respectively. The GUI is built with Rust, egui/eframe, and native OpenGL; it has no browser or WebView frontend.

### First live connection

1. Open **App settings → PI connection** and keep **Read-only test connection** and **Skip untrusted project resources** enabled for an initial check.
2. Choose **Connect PI** and wait for the idle connection status.
3. Select the model and thinking level beside **Send**. Send only a task you intend PI to execute.
4. Inspect tool activity and the final response. Read-only mode limits PI tools, but **is not an OS sandbox**.

The [live test report](docs/LIVE_TEST_REPORT.md) describes the scope of the original local PI/model smoke test and what it does not establish.

## Data ownership and safety

- Live projects, stable session references, drafts, recovered text, and GUI settings are stored separately under `%LOCALAPPDATA%\PI-GUI\gui`. **Drafts and backups are plaintext JSON, not encrypted.** App settings → Local data shows the active storage path and status.
- Workspace restore is disconnected. It does not resume a run or replay queued work. A missing PI conversation is reported; the GUI does not create a replacement PI conversation.
- Session discovery starts only after you choose locations and request a scan. Import adds references and bounded metadata; it does not connect, send prompts, or execute tools.
- Rename/move/delete/import require the run to be settled, PI fully disconnected, and GUI storage writable. Deletion removes GUI-side data, not PI files; copies may remain in GUI backups. Copy anything needed before confirming.
- **Unsent images stay in memory and are lost when the GUI closes or crashes.** They are not saved with text drafts or recovered input. Limits are four images/4 MiB combined PNG per draft and sixteen images/16 MiB combined PNG across drafts. After prompt acceptance, PI owns image storage with its transcript.
- Project trust is **not** a sandbox. A model can still have access to capabilities permitted by PI, the operating system, and the selected project resources.

Read [GUI persistence and recovery](docs/GUI_PERSISTENCE.md), [session management](docs/SESSION_MANAGEMENT.md), and [PI's queue limitations](docs/QUEUE_RECOVERY.md) before using the app with valuable data.

## Current limitations

- One active PI run at a time; multiple sessions do not mean concurrent execution.
- PI 1.7.0 does not expose per-item queue edit/delete/move. The supported fallback is whole-queue clear and explicit manual recovery.
- Images are supported for idle **New task** only; image queues/steering and full sent-image rendering are unfinished. Offline image delivery/recovery checks pass; native clipboard interaction and real-provider image acceptance remain unverified.
- Imported sessions must be connected to manually. Restore never auto-connects or resumes a task.
- Portable PI, broad extension/MCP/resource compatibility, and compatibility across clean machines, GPUs, and high-DPI configurations have not been established.
- Rust 1.89 is the declared minimum but has not yet been independently tested. Current validation has used a newer stable toolchain.
- Full visual/accessibility acceptance, Narrator/AccessKit, IME composition, and some keyboard/focus/DPI checks remain open.
- The transcript uses a bounded layout cache but is not fully indexed/virtualized. Large histories and reflow can still cause noticeable spikes; see [measured performance and limits](docs/TRANSCRIPT_PERFORMANCE.md).

## Development and verification

Node.js is required for the offline PI process fixture and font check. Tests do not call a model or require PI credentials.

```powershell
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked --release
node scripts/check-ui-fonts.mjs
```

Contributions should preserve the ownership, queue-recovery, and persistence boundaries above. See [CONTRIBUTING.md](CONTRIBUTING.md) and [SECURITY.md](SECURITY.md). The GitHub Actions workflow runs the locked Rust checks on Windows.

## Documentation

- [Architecture proposal](docs/GUI_PROPOSAL.md)
- [UI direction](docs/UI_DESIGN.md)
- [Compatibility and limitations](docs/COMPATIBILITY.md)
- [Implementation plan](docs/IMPLEMENTATION_PLAN.md)
- [Session management and import](docs/SESSION_MANAGEMENT.md)
- [Workspace persistence](docs/GUI_PERSISTENCE.md)
- [Queue recovery](docs/QUEUE_RECOVERY.md)
- [Composer autocomplete](docs/COMPOSER_AUTOCOMPLETE.md)
- [Clipboard image attachments](docs/COMPOSER_IMAGES.md)
- [Transcript reading](docs/TRANSCRIPT_READING.md) and [performance](docs/TRANSCRIPT_PERFORMANCE.md)
- [Tool timeline](docs/TOOL_TIMELINE.md)
- [Context meter](docs/CONTEXT_METER.md)
- [Single-instance behavior](docs/SINGLE_INSTANCE.md)
- [UI typography: Source Sans 3](docs/TYPOGRAPHY.md)
- [Font source and SIL Open Font License](assets/fonts/README.md)

## License

The PI Agent Chat GUI source code is available under the [Apache License 2.0](LICENSE). The bundled Source Sans 3 fonts are third-party assets distributed separately under the [SIL Open Font License 1.1](assets/fonts/OFL.txt).
