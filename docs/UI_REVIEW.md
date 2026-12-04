# Frontend review — native preview 0.2

## Current refinement — project/session management ready for user review

The new standard release adds session rename/move, confirmed GUI-only session/project deletion and explicit bounded discovery/import. Management requires PI fully disconnected and writable GUI storage. Stable identities, drafts, original execution folders and PI references are preserved through moves; deletion confirms counts and retains PI files/folders. Import has explicit source selection, search, 30-result pages and deduplication, with no automatic Connect/run. Schema 3 persists title locks and strictly migrates schema 1/2. See [behavior, scan limits, artifact hash and manual checklist](SESSION_MANAGEMENT.md).

Fmt/strict offline locked Clippy, **164 passing tests/one ignored benchmark**, the **5,308,928-byte** standard release and six native synthetic storage cases pass. Egui tests cover light/dark, 480/1440 widths, rename validation/Save, confirmed delete/Cancel, modal send/palette blocking, stable graph repair and import pages/selection/source guards. Three native demo pointer/keyboard/OCR cases pass at 860×620: rename/Save, move/Cancel and delete/Cancel. An initial attempt stopped on ambiguous OCR Rename targeting; the corrected harness retry passed. Both reports remain, with no clipboard/PI/model, demo storage or remaining GUI.

PNG/OCR captures exist, but the image-reading tool could not display pixels in this turn. These cases do not establish direct visual/contrast/clipping, native move/delete commit, live import/resume, complete focus/IME/accessibility/DPI, portable PI/MSRV or performance acceptance. Header/Settings refinements are included and still await their own user review. Receipt `.local/session-crud-artifacts.json` records the new evidence and the overwritten F07 raw-test-log limitation; historical binaries/manifests/persistence reports are preserved. Prior Settings binary/receipt are archived separately before this build.

## Earlier refinement — settings ready for user review

Settings is split by purpose: PI connection, Model providers, Agent profiles, Projects, Appearance, Local data and About. The wide layout groups navigation into PI & agent / Workspace / Application; narrow windows use a section picker. Runtime launch/status, display choices, storage/recovery and licensing no longer share a long General page. Live catalog rows are grouped by provider; live profile examples are replaced by an explanation/link, and the ineffective live project profile selector is hidden without resetting its metadata. See [settings hierarchy and scope](UI_DESIGN.md#settings-by-purpose).

Five new headless tests and all 146 offline tests pass (one explicit measurement ignored), as do fmt, strict locked Clippy and the standard release build. Source/input checks cover live/demo, two themes, 480/860/1440 pt widths, pointer and Tab/Enter navigation, compact selector/checkbox activation, preserved draft/launch choices, storage-error context and catalog identity. This is ready for user review, not covered by the earlier F08 acceptance. The user-owned response-header review executable remained open; no new native launch/input/capture, real-PI interaction or performance measurement was performed. Build metadata is in `.local/settings-layout-artifacts.json`; the historical F08 archive remains intact.

## F01–F08 — user-reported manual checklist passed

The user reported “ổn hết rồi, thấy pass toàn bộ á” after the 11-step live/manual checklist and clarification of the Run & queue icon/Restore location. Record F01–F08 as complete and accepted within that checklist, including the approved F08 fallback; the original confirmation and scope are in [FEATURE_SHIP_PLAN.md](FEATURE_SHIP_PLAN.md). This covers the instructed main flows, basic Vietnamese typing and light/dark/narrow-window checks. It is user-reported review, without additional logs/screenshots or a new agent-run/hash-bound UI pass. Controlled delivery races, exhaustive keyboard/focus/selection, Narrator/AccessKit/DPI/platform coverage, performance and portable/MSRV verification remain outside that checklist. The reports below retain their historical scope.

## F08 checkpoint before user review — December 3, 2026

[F08 queue capability/manual recovery](QUEUE_RECOVERY.md) is ready for review under the approved backend fallback. PI 1.7.0 lacks per-item queue IDs/edit/delete; live UI offers lane-aware snapshots, confirmed whole-queue clear and explicit recovery into the existing draft. 141 offline tests/one ignored measurement, strict checks, two 5,165,568-byte releases and ten native persistence cases pass. Queue confirmation/Cancel and two-theme narrow geometry have headless coverage; native live-queue interaction is still unverified.

Seven guarded native demo cases pass on the final F08 review hash at 860×620: palette Ctrl+K/no-results Enter/Settings search/session labels, plus session search/clear, pin/archive and unpin/restore. Keyboard/pointer/capture occurred as scoped in the two reports; no clipboard/PI/model, demo storage or remaining GUI. OCR confirms those actions, not pixel appearance/contrast/fine clipping. These passes do not retroactively change historical foreground-blocked F05/F06 reports. IME/accessibility/DPI, tool Copy/disclosure, complete palette/transcript focus/selection/Jump/two-theme review and real-PI cross-restart/delivery remain open. A separate isolated real-PI idle queue probe is RPC capability evidence without model/tool execution. F01–F08 implementation checkpoints are complete, not full native acceptance.

## F05 checkpoint — December 3, 2026 (historical)

[Tool timeline](TOOL_TIMELINE.md) is ready for review: 124 offline tests pass, one benchmark is explicitly ignored, and fmt/check/strict Clippy plus both locked release builds pass. Standard/review executables are each 5,095,424 bytes; both pass four native synthetic persistence cases on their own hashes, with no PI/model or remaining GUI. Compact headers reserve status/Copy before truncating the file/command; duration comes only from PI. Unfinished history is distinct from active execution, and error/missing/empty/non-text states are explicit. Headless tests cover both themes, narrow widths, pointer/Enter/Space, exact current-text Copy, focus/identity/reorder, closed multi-MB output and composer geometry.

The F05 native demo attempt was blocked before resize/input/capture because LockApp held foreground (handle=524952). Clipboard snapshot was unavailable; clipboard remained untouched. The owned GUI closed gracefully with no remaining process, no PI/model and no demo storage. There is no native Copy/disclosure, new screenshot or direct visual pass. Native tool/reading/selection/Jump/two-theme, IME/accessibility/DPI and prior acceptance gaps remain open. F04b binaries/pinned benchmark evidence are preserved; no F05 performance benchmark was run.

## F04b checkpoint — December 2, 2026 UTC (historical)

[Long-history cache and measurements](TRANSCRIPT_PERFORMANCE.md) is ready for review: 113 offline tests pass, one benchmark is explicitly ignored, and fmt/check/strict Clippy plus both locked release builds pass. Standard/review executables are each 5,070,336 bytes; both pass four native synthetic persistence cases, with no PI/model or remaining GUI. Full-history cloning is removed and unchanged offscreen rows use bounded measured-height culling; original F04a anchors/selection/Jump tests still pass. Headless release frame P50 improves 57.2 → 3.6 ms on 10,000 messages, while cold/reflow around 0.6 s and warm maxima 123–152 ms remain. No indexed virtualization, native input-latency or visual acceptance is established.

On the older F04a artifact, native demo Home at 860×620 exposed the first message and paused-reading/Jump labels, confirmed by OCR. The last attempt then lost foreground before returning from session two; guard stopped that step after earlier input/capture. Previous return clicks were not confirmed. Jump activation, native session restoration, selection/reflow/two-theme and direct visual review remain open. At that checkpoint image viewing was unavailable; OCR was not pixel-level approval. F04b adds no native transcript input/visual review. F01–F03 acceptance gaps, form-edit loss, cold/reflow and native long-history budgets, IME/accessibility/DPI and other findings remain open. The sections and artifact/process claims below describe their historical checkpoints.

## F03 checkpoint — December 2, 2026 (historical)

[GUI draft/metadata persistence](GUI_PERSISTENCE.md) passed 94 offline tests and native synthetic persistence smoke on both F03 artifacts. Its native visual/keyboard attempt was blocked before input/capture. References/drafts/settings restore disconnected; demo remains memory-only. F04a partial input/OCR evidence does not complete F03 native save/error/close or real-PI resume acceptance.

## Compact utility icons — December 2, 2026

- `src/theme/icons.rs:23` — shared 32×32 line-icon controls use native egui interaction, named `WidgetInfo`, descriptive tooltips, stable IDs, the 8 pt radius and shared focus feedback. No icon font, emoji, new font or dependency.
- `src/app.rs:223` — Sidebar, Session and Run & queue use icons. Queue counts remain visible as badges and in the tooltip; title space is measured against the smaller controls. New session, Send, Connect PI, model names and connection status retain text.
- `src/app/navigation.rs:27` — project management, Settings and appearance use icons. Close and Copy are icons too; Copy now sits in the agent heading rather than a separate response footer.
- `src/app/navigation.rs:197` — the narrow-window queue floats below the header, keeping its toggle available for a second click.
- `src/app/tests.rs:272` — both themes verify painted tooltips, semantic labels on activation, Enter/Space/Tab, pointer actions, theme/queue/session toggles and clipboard output. Existing layout and selected-corner tests now address icons by their stable IDs. All **48 tests**, fmt, strict Clippy and the review release build passed.
- Existing normal-release GUI PID **15624** was preserved. No additional GUI was launched. Latest executable: `target/ui-review/release/pi-harness-gui.exe`; the standard release remains the selected-button build while its process holds that file open. No new native screenshot or full accessibility acceptance is claimed; `WidgetInfo` metadata is not a verified screen-reader adapter.

## Selected-button rounding correction — December 2, 2026

- `src/theme.rs:83` — the earlier theme-only fix missed egui's selected-button path, which forces zero-radius corners. The shared button helper now explicitly applies the 8 pt token, fixing the enabled Sidebar toggle and selected session rows, including New session.
- `src/app/model_picker.rs:424` — Thinking now uses the same toggle helper, including its selected corner radius, foreground and focus feedback.
- `src/app/tests.rs:100` — regression reproduced Sidebar rendering with all four corners at **0** before the fix. It now passes for light/dark, preview/disconnected live mode, and 860×620 / 1440×900: creates a session by pointer events, preserves the old draft, hides/restores Sidebar twice, and checks painted corners of selected navigation/Thinking controls.
- **47 tests**, fmt, strict Clippy and the release build passed. Both executable copies were updated; no GUI was running and no new one was launched. These are automated egui input/paint checks, not new native desktop visual acceptance.

## Control-radius consistency — December 2, 2026

- `src/theme.rs:147` — widget visuals share an 8 pt radius in both themes. This first theme-only change missed selected buttons; see the correction above. Custom focus rings use the same token plus the ring offset.
- `src/app/model_picker.rs:214` — removed the independent 17 pt pill override; model and Send now share a 32 pt height. Thinking buttons and row feedback use the theme radius.
- Fmt, strict Clippy, all **46 existing tests** and the release build passed again. Native capture remained blocked by `GetForegroundWindow() == 0`; no fresh visual-acceptance claim is made. One updated demo GUI, PID 3824, with no children was confirmed; no previous GUI remained before launch.

## Composer model picker — December 2, 2026

The current model/thinking control is a rounded button beside Send, opening an upward searchable menu with display names, provider details, selected checkmarks and PI-supported Thinking options. Session links to that menu. Source/input/geometry review and **46 passing tests**, strict Clippy and release-build evidence are recorded in [MODEL_PICKER.md](MODEL_PICKER.md). Native review was limited to startup/process ownership: the foreground guard returned zero, so no new native pointer, screenshot or visual-acceptance claim is made. The review launcher now blocks duplicate GUI instances and closes the previous review before replacement.

## Chat and font follow-up — December 2, 2026

The current UI replaces the inline setup card with a Session modal, starts Run & queue closed, allows hiding the sidebar, reduces permanent explanatory copy and embeds Be Vietnam Pro with actual Regular/Medium/SemiBold faces. It strengthens normal button boundaries, hover/focus feedback and selected-text contrast. Native interactions and font/geometry checks are documented in [CHAT_UI_REWORK.md](CHAT_UI_REWORK.md); **39 tests and strict Clippy passed**. These changes address the crowded configuration/header and font complaints. Historical line references below are not current source locations.

Full pixel-level visual approval, actual IME/shaping, screen-reader/DPI acceptance and the pre-existing transcript/form/persistence issues remain open.

## Live integration follow-up — December 1, 2026

The default app is now live RPC alpha 0.3.0; the reviewed example workspace is retained under `--demo`. Actual installed-PI interaction, queue/Stop/recovery and session/tool-history resume are documented in `LIVE_TEST_REPORT.md`. The final build passed 36 tests, strict Clippy and native smoke checks at 1440×940 and 960×680. Session-specific live screenshots are kept outside the public source tree.

This does not close the original long-transcript, form-draft, validation, profile-undo or AccessKit/Narrator findings. Full visual/IME/DPI acceptance remains open. Live provider/profile example forms are disabled rather than presented as enforced backend configuration. The original review and source-line references below describe preview 0.2.

## Scope and method

Skills used: `frontend-design` and `web-design-guidelines` with its bundled `references/command.md`. React/Next.js-specific practices do not apply to this Rust/egui application. HTML/ARIA rules were interpreted through native equivalents: AccessKit, widget labeling, focus, keyboard navigation and native layout.

Reviewed `src/app.rs`, `src/app/navigation.rs`, `src/app/settings.rs`, `src/theme.rs`, `src/main.rs`, `Cargo.toml`, existing screenshots and domain tests. Inspected the running release app at 960×680 in light/dark modes. Restored the app to 1440×940 and light mode afterward. No application source was changed in this review.

Evidence: [small light window](screenshots/review-small.png), [small dark window](screenshots/review-dark-small.png). Existing larger-window configuration screenshots are linked from README.

Priority definitions: P1 = address before treating the UI as a reliable basis for daily use; P2 = UX/interaction defects to resolve in the next UI pass. These are findings in a mock preview, not claims that PI integration has failed.

## Follow-up: panel clarity implementation

A subsequent UI pass implemented the user's request to clarify titles, panels and functions. Current layout and evidence: `UI_DESIGN.md` and `screenshots/layout-clarity-*.png`.

Addressed in code: narrow-window queue entry point; descriptive app/project/session naming; explicit Conversation, Sessions, Session setup and Message agent headings; compact setup summary with on-demand controls; native session buttons replacing custom interaction frames; composer focus border; theme-aware semantic text; removal of the sample context percentage. Existing state tests pass. Native screenshots were captured and OCR checked; this session cannot directly view the image content.

Still open: full transcript cloning/layout; unsaved provider/project form loss; profile editing consistency/name validation; field-specific errors; profile re-apply confirmation/undo; AccessKit and screen-reader validation. This was a scoped design pass, not completion of every finding.

The findings below are the original pre-change review. Their line numbers refer to that earlier source state.

## Original findings

### src/app/navigation.rs

- **P1 — `src/app/navigation.rs:180`: queue becomes inaccessible below 1160 px.** Inspector returns immediately regardless of the toggle. At 960×680, the header still says “Hide run details” even though no panel is visible. Follow-ups remain queueable from the composer but cannot be inspected/removed through this layout. Use a drawer/tab/overlay or an alternate queue entry point and derive toggle text from actual visibility. Observed in the native light screenshot.
- **P2 — `src/app/navigation.rs:146`: session cards have no visible keyboard-focus or hover treatment.** The custom frame is painted only from selected-session state before the `interact` response exists. `Sense::click()` does support focus and keyboard activation in egui; the issue is missing focus feedback, not necessarily missing keyboard handlers. Use a semantic selectable widget or render focus/hover from the response and expose widget metadata.

### src/app/settings.rs

- **P1 — `src/app/settings.rs:219`: provider navigation discards unsaved form data.** Choosing another provider replaces `provider_draft` without dirty-state detection or Save/Discard/Cancel. Similar project-form loss occurs at `src/app/settings.rs:118`, and reopening Settings reloads forms at lines 31–34. Retain drafts per item or prompt before replacing them. Determined from code; not a claim about persistence after app shutdown, which is intentionally absent.
- **P2 — `src/app/settings.rs:332`: inconsistent edit/apply semantics and missing name validation.** Providers/projects require Save, but profile fields mutate the template immediately. There is no dirty/saved indicator, cancel/undo, or validation preventing empty/ambiguous profile names. Use consistent draft + Apply/Cancel, or clearly marked autosave-in-memory with validation and undo. Session snapshot isolation is correctly implemented and should be retained.
- **P2 — `src/app/settings.rs:260`: validation errors are not attached to inputs.** Project/provider errors only update the shared `notice`, rendered as muted footer text at line 493. No field highlight, field-specific error or focus to the first invalid control. Store structured field errors and present corrective feedback next to the field; connect labels to inputs using native accessibility associations.

### src/app.rs

- **P1 historical finding — `src/app.rs:327`: transcript cost grows with the entire history on every UI frame.** F04b removes cloning and culls measured offscreen rows, with before/after evidence above; O(history) scan/hash and cold/reflow costs remain. At the original review:  All messages and strings are cloned, then every message is laid out. `ScrollArea` clipping does not virtualize the loop. Typing, dragging or streaming therefore incurs work proportional to total history. Remove full-history cloning, virtualize variable-height rows, and cache parsed/layout content before testing long sessions. This is a code-level scaling problem; no 10,000-message benchmark was run during this review.
- **P2 — `src/app.rs:110`: re-applying a profile silently replaces model overrides and configuration without undo.** A single click at line 245 overwrites the snapshot and engine. The tooltip explains this, but there is no change summary or recovery. Offer a comparison/confirmation when overrides differ, or an Undo action. This currently affects local demo state only.
- **P2 — `src/app.rs:201`: configuration chrome dominates a compact chat window.** At 960×680, the header consumes roughly 250 px and the composer roughly 180 px, leaving about 200 px for conversation. Collapse secondary actions into a menu, keep the common selectors on a compact toolbar and cap message reading width on large windows. The project/session hierarchy itself is appropriate; do not revert to an IDE layout.
- **P2 — `src/app.rs:370`: composer focus is not visually distinguished.** `TextEdit::frame(false)` removes its focus outline while the surrounding frame always uses the same stroke. Add a focus-within treatment to the composer container, not just a text caret.

### src/theme.rs

- **P1 — `src/theme.rs:3`: semantic foreground colors are not dark-theme safe outside badges.** Accent text is approximately **2.31:1** on the selected-session card, **2.47:1** on the sidebar and **2.69:1** on the main canvas. Small tool green text on a dark paper surface is approximately **2.53:1**. These are below the 4.5:1 normal-text target. `badge()` remaps colors in dark mode, but direct `.color(theme::ACCENT/GREEN/AMBER)` calls do not. Introduce theme-aware foreground tokens and verify all text/focus states. Confirmed by token calculations and native dark screenshot.

### Cargo.toml

- **P1 — `Cargo.toml:10`: native accessibility integration is disabled.** `default-features = false` and the selected features omit `accesskit`; `cargo tree -e features -i eframe` confirms it is not enabled. The current build does not enable egui/eframe's AccessKit integration. Enable the native accessibility path, label inputs and custom widgets, then test with Windows Narrator. Narrator itself was not run in this review; do not claim screen-reader acceptance.

## Design assessment

Keep:

- Project → sessions, global Providers and reusable Harness profiles.
- Per-session snapshots with explicit idle re-apply and a read-only Applied config view.
- A conversation-first surface with a tool timeline, without editor/file tree/terminal chrome.
- Visible separation between illustrative data and a real connected agent.

Improve:

- Prioritize the reading/composing area over configuration and repeated explanatory copy.
- Make project/session selections, focus, validation and saved/unsaved state consistently visible.
- Use one theme-aware token system rather than fixing contrast only in individual badge widgets.
- Fix responsive behavior and transcript scaling before polishing decorative details.

## Verification and limitations

`cargo test --locked`: **17 passed, 0 failed**. These are state/domain tests, not proof of UI accessibility, layout robustness or performance.

Not tested here: real IME composition, actual Narrator interaction, touch, high-DPI matrix, very long/unbroken names, real provider auth or PI RPC. The lack of live integration/persistence is an intentional preview boundary, not a newly discovered frontend bug.

Suggested order: responsive queue access → draft-loss guards → dark contrast and focus → accessibility integration → transcript virtualization → consistent configuration editing → compact toolbar and copy refinement.
