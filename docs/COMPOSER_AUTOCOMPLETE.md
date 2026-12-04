# Composer autocomplete — ready for review

**Status:** implementation and bounded verification are complete; user acceptance is still open. Autocomplete edits only the composer draft. Selecting a suggestion never sends it.

## Behavior

- At the beginning of a draft, `/` opens a locally filtered catalog discovered through PI RPC `get_commands`. PI supplies names, descriptions and source labels; the GUI does not scan resource directories or call RPC per keystroke. Discovery is optional: timeout, malformed data or an RPC error leaves manual typing available. Catalog entries are bounded and refreshed on connection/session lifecycle changes.
- `@` at a supported token boundary opens a debounced search of the active session's working folder (not the project's current default). The index runs off the UI thread, is cancellable, bounded, and runtime-only. Opening or restoring a session does not itself scan the folder.
- Choosing a file writes an explicit `@["relative/path"]` reference into the draft. On Send, the GUI resolves the reference against the session working folder and reads current contents off-thread. It does not execute tools or send on selection.
- Resolution rejects paths outside the folder, traversal, links/reparse points, non-regular files, alternate data streams, missing/unreadable/changed files, non-UTF-8 and binary-control content. Limits are 8 files, 1 MiB per file, 4 MiB total raw context, and an 8 MiB JSONL record. Failure or cancellation preserves the draft; users may remove references or cancel preparation.
- Sent context is included in PI's prompt and therefore becomes PI-owned conversation/queue data. The GUI keeps only a bounded, runtime-only exact mapping needed to recover the original reference draft; GUI workspace persistence does not store expanded file contents, the index, or prepared payload. PI-returned text is recovered explicitly, never replayed.
- Slash extension commands are not silently routed into steer/follow-up lanes while a run is busy. Review the notice and use an idle new task if appropriate.
- Read-only connections intentionally disable command-resource discovery; the popup now presents this as a visually distinct status callout instead of an undifferentiated body-text message.

## Verification and limits

The current source passes formatting, strict locked offline Clippy, and the full offline tests (see the current artifact receipt under `.local/`, which is not published). Coverage includes discovery errors/timeouts/late replies, Unicode caret and focus, keyboard non-submit selection, actual expanded wire content, recovery/title/editor preservation, changed/missing/oversized files, cancellation, session cwd, generation/run/draft guards, and Windows reparse/ADS and path normalization checks. Tests use a synthetic PI fixture and do not call a model or external service.

A separate installed PI 1.7.0 smoke ran offline with `--no-session`, a temporary isolated agent directory, and one explicitly supplied synthetic extension. A single RPC `get_commands` request returned the command name, description and `extension` source; no prompt, model call, credentials or session file were used. This checks the installed command-discovery response shape, not a native GUI connection to the user's loaded resources, real-PI file-context delivery, portable PI, or other PI versions.

A native Windows review used the release executable with a unique synthetic GUI data directory and the offline fake PI process. At 1280×800 and 1024×720, slash discovery and `@Cargo` results were exercised in light and dark appearance. Keyboard completion and mouse selection inserted a command/reference without sending; reference removal worked. A selected `Cargo.toml` was then sent only to the local fake process; the displayed received prompt contained its expanded contents. The isolated workspace file retained the original reference title and no expanded attachment payload. The fake process was disconnected and the GUI closed gracefully. These checks do not establish full compatibility with the user's loaded PI resources or real-PI file-context delivery, model execution, native IME composition, accessibility, high-DPI behavior, all popup/focus/mouse edge cases, or every filesystem race.

Autocomplete remains **ready for user review, not accepted**. The screenshots and synthetic workspace used for this review remain local under ignored `.local/` paths and are not product screenshots.
