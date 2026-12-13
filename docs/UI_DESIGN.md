# Native PI GUI — panel map and preview design

## Intent

A desktop client for PI with a clear place to choose a project, open a conversation, send a task and observe the result. The panel map below is shared by live alpha 0.3.0 and the retained `--demo` preview. Screenshots/diagram from the 0.2 clarity pass are historical examples. The chat-first layout is specified in [CHAT_UI_REWORK.md](CHAT_UI_REWORK.md); current Source Sans 3 typography and verification limits are recorded in [TYPOGRAPHY.md](TYPOGRAPHY.md).

**PI GUI is the application name.** A fresh live workspace creates a project from the working directory; later launches restore saved GUI projects/session references and drafts with PI disconnected. In `--demo`, `pi_in_gui` and `Example project` are illustrative project groups, not subsystems. The old project names “PI Harness” and “Intel workspace” are no longer shown.

## Live alpha boundary

The default app connects explicitly to installed PI, streams actual responses/tools, and uses PI's catalog/model/thinking/stats. The model button beside Send opens an upward menu with catalog search, provider metadata, selection and supported Thinking choices. The Session modal contains Connect/Disconnect, a link to that picker and read-only effective details. Run & queue includes PI's pending queue and manually recoverable cleared/rejected input. Stop clears the queue before abort; acknowledgement alone does not mean completion.

PI connection owns executable/trust/test-mode choices; Appearance owns display preferences; Local data owns GUI save status and recovery. Model providers displays the live catalog grouped by provider. GUI provider/profile templates are not applied to PI; live Agent profiles explains this boundary instead of showing disabled example forms. Live GUI persists projects, known session references, drafts/recovered input and GUI settings as versioned UTF-8 JSON at `%LOCALAPPDATA%\PI-GUI\gui`; PI separately owns conversations, queue, configuration and auth. Restore is all-or-nothing and never connects/sends/replays a task. Use explicit Connect to read the saved PI conversation; a missing file preserves the draft and reports an error. Existing PI conversations can be discovered and imported explicitly from the live sidebar or Projects page. Opening the dialog does not scan; user-selected scans run on a bounded read-only metadata worker. Import adds references while keeping the original cwd and never connects or starts a task. See [GUI_PERSISTENCE.md](GUI_PERSISTENCE.md) for storage/backup, plaintext disclosure, checks and native-review limits, and `LIVE_TEST_REPORT.md` for historical real interaction evidence.

## Visual rules

- Keep the existing restrained palette: canvas `#F6F8FB`, navigation `#EDF1F7`, paper `#FFFFFF`, ink `#202B3D`, muted `#56647A`, accent `#435BC0`.
- Dark foreground variants: accent `#9CB2FF`, green `#6ED2A8`, amber `#EBBB6F`. Use these for semantic text, while retaining the base accent for solid primary buttons.
- Embed Source Sans 3 Regular/Medium/Semibold with the SIL OFL license. Body 15 pt, Medium buttons 13 pt, Semibold titles 20 pt, supporting text 11–12 pt; retain egui fallback and monospace. Actual assets/weights/Vietnamese glyphs are checked by `scripts/check-ui-fonts.mjs`; source and hashes are in [the font README](../assets/fonts/README.md).
- Buttons, dropdowns and Thinking controls share `theme::CONTROL_RADIUS` (**8 pt**) across normal, hover, pressed, open, selected and disabled states. Custom row/focus painting follows that token. Set the shared radius explicitly in the button helper because egui otherwise draws selected buttons with zero-radius corners; Thinking uses the same toggle helper. The composer model trigger and Send are both **32 pt** high.
- Button fills and boundaries remain distinct from the canvas in both themes. Use white text on solid accent/selected buttons; let selectable controls use the selection foreground instead of a global text-color override.
- Use headings for stable regions, explicit labels for changing values and brief explanations for purpose. A session title must not be mistaken for the app or project name.
- Align reading content to the left. Use quiet surface changes and separators to mark panel boundaries. Native buttons supply keyboard focus and hover feedback.
- Keep one primary action in the composer. Secondary configuration controls are revealed on demand.
- Use 32×32 font-independent line icons for familiar utility actions: Sidebar, Session, Run & queue, project management, Settings, appearance, Close and Copy. Provide descriptive tooltips and `WidgetInfo` labels, stable IDs, native keyboard activation and shared focus feedback. Keep New session, Send, Connect PI, model names and other changing values readable as text. Show a queue-count badge only when nonzero; the tooltip retains the full count.

## Panel map

| Visible title | Position / contents | Purpose |
| --- | --- | --- |
| **PI GUI** | Top of the 216 pt left panel | Application identity, distinct from project names |
| **Project** | Dropdown above sessions; folder icon opens project management | Choose the working folder / project group |
| **Sessions** | Left, under Project; New session and compact conversation buttons | Open an independent conversation in the selected project |
| **Session title** | Chat header with Sidebar, Session and Run & queue icons plus the connection action/status; one project/connection-mode summary below | Identify the current conversation and leave the rest for messages |
| **Model** | Rounded button directly left of Send; upward searchable popup, provider details, selection checkmark and supported Thinking choices | Change the current session using PI's actual catalog; demo is explicitly local |
| **Session** | Centered modal opened by the header button; connection, a link to the model picker and Session details; demo also shows its profile | Inspect configuration without displacing the transcript |
| **Conversation / Jump to latest** | Selectable transcript above the composer; when Reading, a 32 pt paused-status/Jump row is reserved inside that region | Read earlier content without streaming/resize pulling the viewport; explicitly resume following |
| **Message agent** | Bounded composer at the bottom; task input, delivery mode, Send to PI / Add to queue; Send preview in demo | Submit a task, steer or queue a follow-up |
| **Run & queue** | Closed by default; right panel on wide windows when opened; scrollable window on narrow windows | Inspect status, PI-reported usage, pending queue and manually recovered input |
| **App settings** | Persistent navigation action; grouped section list on wide windows, section picker on narrow windows; Local data shows GUI file/status/recovery | Configure a specific function without mixing connection, display, storage and reference information |

Startup has a loading screen until GUI data has been read and validated. Normal close waits asynchronously for the latest save; errors expose Retry saving, Keep app open and Close without waiting for save. Drafts and `.bak` files are plaintext, not encrypted; the Local GUI data panel states this explicitly. The save status is also available in the navigation footer and App settings > Local data.

The current title is the session name. Sidebar, Session and Run & queue use compact icons with tooltips and semantic labels. Each assistant response has one small, muted author label: **PI** in live mode or **Preview** in demo, with Copy at the right. Do not stack extra Agent/PI response labels beside it; keep the response text primary. Full paths and secondary explanations are available on hover or in details. The following diagram is retained as a **historical `--demo` 0.2 layout**, superseded by CHAT_UI_REWORK.md; do not reconstruct its inline card or permanently open inspector.

```text
┌───────────────────────┬───────────────────────────────────┬──────────────────────┐
│ PI GUI                │ Conversation                      │ Run & queue          │
│ Desktop client for PI │ Session: UI layout review         │ Status for session   │
│                       │ Working folder: C:/Example/PI-GUI  │                      │
│ Projects       Manage │ ┌ Session setup ─────────────────┐ │ Run status           │
│ Choose working folder │ │ Profile / model / thinking     │ │ Context & usage      │
│ pi_in_gui             │ │ View details    Change setup   │ │ Follow-up queue      │
│ Example project       │ └────────────────────────────────┘ │ Remove from queue    │
│ + Add project         ├───────────────────────────────────┤ │                      │
│                       │ Messages and agent replies        │                      │
│ Sessions              │ Tool activity (example)           │                      │
│ Conversations in ...  │                                   │                      │
│ + New session         │                                   │                      │
│ UI layout review      ├───────────────────────────────────┤ │                      │
│ Review RPC lifecycle  │ Message agent                     │                      │
│                       │ Describe the task…                │                      │
│ App settings          │ Delivery mode       Send preview  │                      │
│ Appearance / Preview  │ Ctrl+Enter and mode explanation   │                      │
└───────────────────────┴───────────────────────────────────┴──────────────────────┘
```

At widths below 1160 points the inspector is not docked. The **Run & queue** icon stays available, with a badge for pending items, and opens the same content in a closable window below the header. Its position and height leave the header toggle accessible so a second click can close it. Composer and navigation footer reserve their height before their respective scroll regions are laid out.

## Transcript reading — F04a

PI and Preview responses render basic Markdown in a single selectable label, including bold, italics, headings, lists and code. Unfinished delimiters can remain visible during streaming. Copy response keeps the original Markdown. User messages and tool output remain literal. Links and images show their labels without opening or fetching resources.

The transcript starts in Following. Scrolling away or using focused transcript navigation pauses following; new content, tool growth and reflow preserve Reading. Jump or navigation to the end resumes Following. A blank-space click or Tab focuses Conversation; PageUp/PageDown/Home/End and Ctrl variants are scoped there. Selectable/copy text remains available. Jump uses the existing radius and focus feedback, then restores transcript focus when it disappears.

Only runtime per-session offset and at most three row anchors are retained, keyed by stable session/message/tool identity. No reading state or GUI message ID is serialized, and restart starts Following. Composer/Model/Send geometry stays unchanged. F04b now borrows history and uses bounded measured-height culling outside viewport/overscan, preserving stable widget IDs and focused Copy. It still scans/hashes history and cold/reflow spikes remain. See [F04b implementation and measurements](TRANSCRIPT_PERFORMANCE.md) for the historical 113-test/build checkpoint and [F04a](TRANSCRIPT_READING.md) for historical partial native input/OCR evidence; full native visual/keyboard acceptance is still open.

## Tool timeline — F05

The conversation header has independent Thinking (initially off) and Tool calls (initially on) display toggles. They apply across sessions until exit. PI controls model settings and tool execution. Only thinking text provided by PI is available. Mixed assistant content follows block order, with execution updates attached by call ID. Standalone tool events use their position in the message stream. Copy response excludes thinking and tool data.

Use the existing disclosure pattern with stable session/tool identity. Reserve semantic status and a 32 pt Copy control before truncating the file/command; keep error text visible when closed. Use `theme::foreground` for status colors in both themes. Bounded single-line summaries come from input fields at ingestion, never full output. Duration comes only from PI; narrow headers expose it through status hover, and unknown is distinct from zero. History without a result cannot become Running because another run is Busy. Details show selectable wrapping input/output and explicit partial/missing/empty/non-text messages. Copy is available while closed, copies current text exactly and disables when empty. Demo uses the same renderer with explicit synthetic labels. No new file-opening/command-execution action is introduced.

[The F05 checkpoint](TOOL_TIMELINE.md) has 124 passing offline tests/one ignored measurement and two 5,095,424-byte release artifacts with native persistence smokes. Headless narrow/two-theme/pointer/keyboard/focus/composer tests pass; native tool Copy/disclosure/visual acceptance remains open after LockApp blocked the guarded attempt before input/capture. No new benchmark or real-PI call.

## Navigation and session organization — F06/F07

Ctrl+K opens the modal command palette using session/project metadata and existing app/model-picker actions. Search does not scan project files; selection uses stable action/session IDs and recent entries are bounded runtime metadata. Cancel restores focus; opening-frame Enter and no-results Enter never dispatch. The sidebar supports Unicode search and presentation-only pin/archive sorting; archive keeps the PI conversation/draft and does not stop/disconnect. Status follows the bound lifecycle, with unseen/error runtime-only. See [command palette](COMMAND_PALETTE.md) and [session management](SESSION_MANAGEMENT.md).

## Queue capabilities and recovery — F08

Keep Run & queue closed by default with its existing narrow-window entry point. PI 1.7.0 only reports two string lanes and whole-queue clear: render Steering/Follow-up labels with selectable wrapped text and explain the absence of per-item edit/delete/IDs. Clear all & recover… requires confirmation for both lanes; Cancel sends nothing. Recover only returned text, preserve duplicates/order and never erase a newer queue snapshot on an old ACK. Restore appends to the existing composer draft, leaves send mode unchanged and requires explicit send. No silent clear/requeue or automatic replay; manual clear rejection only reports the error. Stop still clears before abort.

[Final F08 evidence](QUEUE_RECOVERY.md) has 141 passing tests/one ignored measurement, strict checks/two builds, ten native persistence cases and seven native demo palette/session keyboard/pointer/OCR cases. Queue confirmation/narrow/two-theme coverage is headless; native live-queue/visual/IME/accessibility acceptance is open. The separate installed-PI idle RPC probe is real PI interaction without a model/tool run. No new performance measurement.

## Project and session management

Session actions expose Rename, Move to project and Delete from GUI through both the row context menu and Session controls. Projects owns project deletion and conversation import. Rename/move/delete/import require PI fully disconnected, no run or transition, and writable GUI storage. A management modal blocks palette/send shortcuts and displays validation locally. Do not silently stop or disconnect for an edit.

Moves retain stable identity and the original folder/profile/draft/recovered text/PI reference. Structural edits repair active and per-project last-session references by stable ID; keep one project and at least one session per project. Deletion confirms counts and lost GUI drafts/recovery; PI files/folders stay on disk and backup copies may remain. Explicit titles persist through first-prompt naming and restart via schema-3 `title_locked`.

Import has explicit source selection, Scan locations, target project, metadata search and 30-result pages with retained selection. Known locations can be disabled for a custom-only scan; require an absolute source. Show linked/limit/warning states and keep Cancel/footer reachable. Scan cancellation is best-effort without joining a filesystem worker on the UI thread. Preview never scans/imports real sessions. See [management behavior, limits and current evidence](SESSION_MANAGEMENT.md).

## Settings by purpose

The old App & runtime page mixed process launch, tool permissions, display, storage and font licensing. Settings now uses one section per purpose. The navigation is shared by live and demo:

```text
App settings
├── PI & agent
│   ├── PI connection: executable, tools/resources, connection status
│   ├── Model providers: available models grouped by provider
│   ├── Resources: Local packages, runtime commands, sources and extension updates
│   └── Agent profiles: reusable behavior templates in demo
├── Workspace
│   └── Projects: working folder and grouped sessions
└── Application
    ├── Appearance: theme and Run & queue visibility
    ├── Local data: file path, save status, recovery and retry
    └── About: version, execution limits and font license
```

At content widths of at least 640 pt, use a 174 pt section list beside an independently scrolling content region. Narrower windows use a native grouped section picker above the same content. Navigation controls are 32 pt high and use the shared selected/focus/radius helpers. Keep page title and scope first, then left-aligned functional subsections; do not wrap every field in a decorative card. Each section keeps its own runtime scroll position, and switching sections does not apply or reset form values.

PI connection separates the executable, tools/project-resource choices and connection status. Launch fields remain locked while connected. Appearance contains only the existing theme/layout controls. Local data retains the plaintext disclosure and existing save/recovery actions. About keeps the long font license collapsed. Model providers is read-only in live mode and does not change the current model. Live Agent profiles explains that PI owns these settings and links to connection options; disabled sample editors and the ineffective project profile selector are not shown in live mode. The project profile metadata is preserved internally.

The reusable-profile hierarchy below remains demo-only. Live PI uses its installed configuration; GUI templates/resources are not enforced there:

```text
Project
├── working folder and default agent profile
└── Sessions
    ├── Session setup: profile copy and model overrides
    └── messages, tool activity, draft and follow-up queue
```

At its separate Settings checkpoint, the refinement was ready for user review: fmt, strict offline locked Clippy, 146 passing tests/one ignored measurement and a standard release build passed. The later management build includes it; its 164-test evidence and native scope are documented separately in SESSION_MANAGEMENT.md. Five new headless tests cover section isolation in live/demo, both themes, 480/860/1440 pt widths, pointer/Tab/Enter navigation, compact picker/theme/layout controls, preserved drafts/launch values, storage-error context and grouped read-only catalogs. No new native app was launched, closed or captured because the user's earlier review executable remained open. These checks do not establish native visual/IME/accessibility acceptance. The local artifact receipt is `.local/settings-layout-artifacts.json`; F08 historical evidence remains unchanged.

- **Agent profile** is the user-facing label for a harness profile. Its settings description explains both terms.
- **Model beside Send** opens the searchable menu upward. Search supports Up/Down/Enter; Escape dismisses and restores trigger focus. PI remains authoritative for live model/thinking values. See [MODEL_PICKER.md](MODEL_PICKER.md).
- **Session** reveals connection/profile controls for the current conversation and links to the picker/shared settings. Escape or a backdrop click closes the modal; choosing the model link closes Session before opening the picker.
- **Session > Session details** opens the existing read-only details window for the current profile copy, effective model/thinking, instructions and project-scoped resources.
- Providers manage model access. Agent profiles manage agent behavior. The Run & queue panel does not contain resource-management controls.
- Installing a resource and including it in an agent profile remain separate operations.

## State and preview boundaries

The following behavior is specific to `--demo`. Multiple sessions are independent conversations, with one active simulated run at a time. A project remembers its last viewed session. New sessions inherit project defaults; existing sessions retain their original folder and profile snapshot. Choosing or re-applying a profile explicitly replaces that snapshot and resets engine overrides while idle.

The preview does not launch PI, contact a provider, read credentials, validate a working folder or enforce resource policies. Settings, messages, drafts and queues remain in memory and reset on exit. Follow-up entries can be added and removed, but are not executed. Context/tokens/cost show an unavailable explanation rather than a fabricated live meter. Tool activity is explicitly illustrative.

## Review outcome

The previous UI mixed app/project names, omitted a Sessions heading, treated the session title as the main unlabeled heading and gave run details no narrow-window entry point. This pass adds stable region titles, labels changing values, gives each region a short purpose and keeps global configuration separate from per-session choices.

The style and product scope remain native and conversation-focused. No editor, file tree, terminal or new backend capability was added. Transcript virtualization, provider/project draft-loss protection, profile apply undo, field-specific validation and full accessibility integration remain separate work recorded in `UI_REVIEW.md`.

## Evidence

Current font evidence and limitations are recorded in [TYPOGRAPHY.md](TYPOGRAPHY.md). The older chat-layout evidence in [CHAT_UI_REWORK.md](CHAT_UI_REWORK.md) uses Be Vietnam Pro. The following captures belong to the historical clarity pass:

- `screenshots/layout-clarity-wide.png`: main layout, light.
- `screenshots/layout-clarity-dark.png`: main layout, dark.
- `screenshots/layout-clarity-small.png`: compact layout at 960×680.
- `screenshots/layout-clarity-queue-small.png`: compact Run & queue window.
- `screenshots/layout-clarity-controls.png`: session controls expanded.
- `screenshots/layout-clarity-settings.png`: App settings / App & runtime.
- `screenshots/layout-clarity-profiles.png`: Agent profiles and resource sections.
- The disconnected live-mode screenshot in the [README](../README.md) shows the current product direction without representing a successful PI connection.

The native executable was exercised and screenshots were captured. Image viewing is unavailable in this agent session; Windows OCR was used to confirm headings, controls and visible text. This is not a claim of full visual, screen-reader, IME or DPI acceptance.
