# Composer model picker

## Reference and scope — December 2, 2026

The user requested a model-selection design informed by Claude. Read the official Claude Help Center article **Change the model, effort, and thinking settings** at https://support.claude.com/en/articles/8664678-change-the-model-effort-and-thinking-settings on December 2, 2026. It places the model name beside Send and exposes model and reasoning controls through that menu. The authenticated Claude composer was unavailable; the reference is its documented interaction, not a verified pixel-for-pixel recreation.

Use PI's catalog and supported thinking levels. Do not copy Claude's model lineup, recommendations, performance claims or thinking/effort semantics. Keep the existing native egui stack and the rest of the app's visual design. Current typography uses [Source Sans 3](TYPOGRAPHY.md).

## Design before implementation

- Palette: existing paper `#FFFFFF`, canvas `#F6F8FB`, ink `#202B3D`, muted `#56647A`, accent `#435BC0`, control border `#7A889F`, with existing dark equivalents.
- Type: Source Sans 3 Medium 13 pt for the trigger, Semibold 14 pt model names, Regular 12 pt provider metadata. Keep full provider/model IDs in hover text/details, and use actual catalog display names in the visible control.
- Trigger: a compact rounded button with a drawn chevron, directly left of Send. It shares the **8 pt** control radius and **32 pt** height of Send; Thinking buttons and custom row/focus painting use the same radius token. Bound long names and retain a visible control boundary and focus indicator. Keep delivery mode at the left.
- Popup: open upward from the composer. One surface with search, model rows, current-selection checkmark and supported Thinking choices. Each row has a readable name, quieter provider metadata, a generous click target and hover/focus feedback. Bound the menu to the viewport; virtualize the scrollable rows.
- Interaction: click outside or Escape dismisses. Search filters model names, IDs and providers. Search supports Up/Down/Enter; native controls retain Tab/Enter interaction. Session can link to the same picker instead of duplicating three dropdowns.
- State: live values change only after PI confirms and state refresh completes. Block model/thinking changes while busy, transitioning or another request is pending. Keep demo choices clearly simulated. Offline selection offers an explicit Connect PI action.

```text
[ task input                                                ]
[ New task v ]                  [ model name v ] [ Send to PI ]
                                      |
                         +-----------------------------+
                         | Models                      |
                         | Search models…              |
                         | Model name                ✓ |
                         | Provider                    |
                         | Another model               |
                         | Provider                    |
                         |-----------------------------|
                         | Thinking                    |
                         | Off   Low  [Medium]  High    |
                         +-----------------------------+
```

The menu opens **above** the trigger; the diagram shows its content detached for readability. Keep the rest of the chat quiet. No brand-color imitation, added setup card or permanent model-description panel is needed.

## Verification

Implemented in `src/app/model_picker.rs`, integrated into the composer and the Session link. No new dependency or RPC command was added. The closed trigger shows a display name rather than a full provider/model path; exact identifiers remain in hover text. Rows are 54 pt high, use a selection checkmark, and render through `ScrollArea::show_rows`. Empty searches, an empty catalog, disconnected PI and pending/busy states have explicit messages. Only PI-advertised Thinking choices are shown; single-level catalogs omit the redundant selector.

### Automated checks actually run

- `cargo fmt --all -- --check`: passed.
- `cargo clippy --locked --all-targets -- -D warnings`: passed.
- `cargo test --locked`: **47 passed, 0 failed**, including the selected-button rounding/navigation regression (46 at the original picker checkpoint). Tests use the offline Node fixture; no PI/provider generation is involved.
- `cargo build --locked --release`: passed. At the selected-button checkpoint, `target/release/pi-harness-gui.exe` and the review copy at `target/ui-review/release/pi-harness-gui.exe` were identical: **4,818,432 bytes**, SHA-256 `27f16d08963b76fe0099dbd324471ac98e5b90d3fe33e8021bb6409f478a4de8`.
- Egui-frame tests cover light/dark at **860×620**, **960×680** and **1440×900**, including long Vietnamese names, popup/Send bounds, stable composer geometry and Escape dismissal.
- Input-event tests exercise search, Up/Down/Enter selection, draft/transcript preservation, session isolation, unsupported-thinking normalization, busy-state rejection and the Session-to-picker link.
- The real reducer/transport plus the offline fixture exercise model IDs containing `/`, delayed GUI commitment until PI replies and refreshes state, refreshed Thinking capabilities, pending-request serialization, rejected model changes and unadvertised/busy-choice rejection.

### Native process check and current limit

At the first process inspection no GUI was running; the previously recorded review PID no longer existed. The review helper now refuses Start if **any** `pi-harness-gui` process remains. An attempted duplicate Start was blocked and the count remained one. The first review process (10444) was subsequently closed gracefully before the final executable was launched. At the original picker checkpoint, final demo review PID **14760** was observed responding, with **one GUI process and zero child processes**. During the radius-consistency follow-up there were no remaining GUI processes before launch; the updated demo PID **3824** was then confirmed as the only GUI, with zero children. Fmt, strict Clippy, all 46 tests and the release build passed again; foreground capture remained blocked. No live PI connection or provider task was started in this pass.

Native input/capture attempts stopped at the foreground guard: Windows returned `GetForegroundWindow() == 0`. No new native screenshots or pointer/clipboard interaction are claimed for this picker. Automated egui geometry/input checks are narrower evidence; actual Windows keyboard/IME, screen-reader, focus-ring appearance, DPI and pixel-level visual acceptance remain open. Earlier chat screenshots show the preceding interface, not this menu.

The subsequent selected-button correction explicitly applies the shared radius in the button helper and routes Thinking through it. Its regression checks actual painted corners and pointer-driven New session / Sidebar behavior. All 47 tests passed. Neither executable was running during the final copy and no GUI was launched for this correction; native visual acceptance remains open. The later compact-icon update passes 48 tests and changes utility controls around this picker; see [UI_REVIEW.md](UI_REVIEW.md) for the latest build location and evidence.

### Source review against the local UI-guideline snapshot

- `src/app/model_picker.rs:195` — bounded native button, explicit combo-box label, drawn chevron and focus ring.
- `src/app/model_picker.rs:303` — named search field, keyboard handling, empty/pending states, virtualized rows and supported-level controls.
- `src/app/model_picker.rs:436` — one native button per full row, selected semantics, ellipsized names and hover/focus feedback.
- `src/app/live.rs:692` — request guards preserve PI ownership and reject busy/unadvertised choices.
- Remaining acceptance: native visual/assistive-technology checks above; these source observations do not establish Narrator/AccessKit behavior.
