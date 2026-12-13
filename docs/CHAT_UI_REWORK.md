# Chat layout and Vietnamese typography rework

This document records the earlier chat-layout pass and its Be Vietnam Pro evidence. The current font is **Source Sans 3**; see [TYPOGRAPHY.md](TYPOGRAPHY.md) for the new selection, source pin and verification boundaries. Screenshots and artifact hashes below belong to their original checkpoint.

## Brief and design decision

The user reports excessive permanent text, weak button contrast and configuration panels that squeeze the chat. The follow-up explicitly requests a different font that supports Vietnamese. This pass changes presentation and interaction placement, preserving the existing PI/RPC lifecycle.

Design tokens:

- Canvas `#F6F8FB`, navigation `#EDF1F7`, paper `#FFFFFF`, text `#202B3D`, accent `#435BC0`, control border `#7A889F`.
- Be Vietnam Pro Regular for messages/forms, Medium for controls, SemiBold for headings. Bundle the actual fonts and their SIL OFL license; keep egui's monospace and fallback faces.
- Body 14–15 pt, buttons 13 pt, supporting text 11–12 pt, headings 20 pt. Keep descriptive text readable rather than shrinking it to fit.
- A 216 pt collapsible navigation sidebar and a wide conversation. Run & queue starts closed and is available on demand. Session controls open over the chat instead of expanding inside it.
- Left-align messages and let the transcript use the available width and remaining height. Keep the composer visible at the bottom. A maximum reading-column width remains separate work.

```text
+-------------------+--------------------------------------------------+
| PI GUI            | Sidebar  Session title    Session  Run & queue   |
| Project selector  | Working folder / model summary                   |
| + New session     +--------------------------------------------------+
| Sessions          |                                                  |
| Conversation ...  | Messages and tool activity                        |
| Conversation ...  |                                                  |
|                   |                                                  |
|                   +--------------------------------------------------+
| Settings   Theme  | Message agent ...                                 |
|                   | Delivery mode                        Send / Stop  |
+-------------------+--------------------------------------------------+
| Last event (one line; full text available in Details)                 |
+---------------------------------------------------------------------+
```

Review against the brief: the previous labeled setup card and permanently docked inspector are the main space costs. Moving them behind explicit, labeled buttons addresses the user's complaint without hiding essential Connect/Stop actions. Keep the existing restrained palette; spend the visual change on real type weights, clear controls and chat space. Do not replace readable text with unexplained icons. Preserve a visible demo marker and read-only connection mode.

## Research

Official sources consulted for this pass:

- Google Fonts, Be Vietnam Pro specimen and source assets. Font files and OFL are pinned to Google Fonts commit `c13390277dfb1fcc7415d84ef7ef9cfc1e52f8c1`; see `assets/fonts/README.md`.
- W3C WCAG 2.2, Understanding Non-text Contrast: use a 3:1 target for the boundary that identifies normal controls, with stronger hover/focus feedback. This is a component check, not a claim of full WCAG conformance.
- Microsoft Windows app design, Buttons: distinguish primary action from standard secondary actions.
- Installed `frontend-design` and `web-design-guidelines` skills; apply relevant type, layout, focus and content guidance to native egui rather than HTML-specific rules.

```text
https://fonts.google.com/specimen/Be+Vietnam+Pro
https://github.com/google/fonts/tree/c13390277dfb1fcc7415d84ef7ef9cfc1e52f8c1/ofl/bevietnampro
https://www.w3.org/WAI/WCAG22/Understanding/non-text-contrast.html
https://learn.microsoft.com/en-us/windows/apps/design/controls/buttons
```

## Verification plan

- Check all three font assets: font names, weights, Vietnamese precomposed letters and combining tone/vowel marks; retain source/license metadata.
- Check normal text and control-border contrast in light and dark palettes.
- Run fmt, strict Clippy, offline tests and a release build.
- Exercise the native app at wide and compact sizes: navigation, session controls, queue, settings, theme, composer, Vietnamese paste/send and restoration of chat space after closing panels.
- Capture screenshots and use native OCR/geometry to inspect text and placement if image viewing is unavailable. Do not claim full visual, IME, screen-reader or DPI acceptance from screenshots/OCR.

## Results

Completed locally on December 2, 2026:

- Embedded all three unmodified Be Vietnam Pro font files. `node scripts/check-ui-fonts.mjs` checks PostScript identity, actual weights 400/500/600, **181 required glyphs per face**, and SIL OFL license presence, and reports font hashes. Source, sizes and hashes are recorded in [the font README](../assets/fonts/README.md); the license is also available inside App settings.
- Removed the persistent setup card and default-open inspector. The header has explicit Sidebar, Session and Run & queue actions, with Connect PI visible before connection. Sidebar and inspector are optional; settings/details are on demand. Empty assistant placeholders and repeated composer explanations no longer consume transcript space. Demo tool details collapse behind one label.
- Added distinct button surfaces/boundaries, white selected-button text, theme-aware hover feedback and an outside keyboard-focus ring for filled/selected actions. Removed the global text-color override so selected text can use its own contrasting foreground. Muted light text is now `#56647A`.
- **39 Rust tests passed**; strict Clippy and formatting passed. The three new tests cover theme contrast, essential-control bounds at **860×620, 960×680 and 1440×900** in both themes, and stable composer geometry/Escape behavior while opening and closing Session. Existing transport/session/Stop/recovery tests remain passing. Layout tests settle egui's panel sizing across frames before inspecting geometry.
- Native Win32 interaction exercised light/dark appearance, 1280×800 and 960×680 windows, sidebar hiding/restoration, Session, model dropdown, settings, floating queue and docked queue. One Escape closes a model dropdown while preserving Session; a second closes Session.
- Native live connection loaded the existing PI model/thinking catalog, with **11 models returned**, in restricted read-only mode. Closed review processes left no owned PI children; the already-open original GUI and its PI remained alive. This UI pass made no new model-generation request.
- Native Vietnamese paste/copy round-trip matched the **214 UTF-16 code-unit** fixture exactly after newline normalization, including decomposed combining marks. Ctrl+Enter submitted it through the **simulated demo** and produced a local reply. This demonstrates input preservation; it does not prove IME composition or combining-mark shaping quality.

Release artifact: `target/ui-review/release/pi-harness-gui.exe`, **4,774,912 bytes** (~4.55 MiB), SHA-256 `3e8c22d1e0a5f1d0a75717255fed6d1923a7813e78884cd7331136fafe9a4c9a`. A separate target directory was necessary because the previously opened live executable was in use. The usual `target/release` executable remains the previous build until rebuilt after closing it; do not confuse it with this UI artifact.

Evidence:

- [Vietnamese conversation, light](screenshots/chat-rework-vietnamese.png)
- [Vietnamese conversation, compact dark](screenshots/chat-rework-vietnamese-dark.png)
- [Vietnamese composer](screenshots/chat-rework-vietnamese-composer.png)
- [Full-width chat with sidebar hidden](screenshots/chat-rework-focus.png)
- [Live light layout](screenshots/chat-rework-live-light.png) / [compact layout](screenshots/chat-rework-compact.png)
- Live-connected Session/model and queue screenshots are intentionally omitted from the public source tree because they show session-specific runtime details; see the [live test report](LIVE_TEST_REPORT.md) for scope and limitations.
- [Settings and font-license entry](screenshots/chat-rework-settings.png)

Screenshots are native captures checked through Windows OCR/geometry and interaction. The current agent cannot view image pixels. Full visual acceptance, actual Vietnamese IME, detailed combining-mark shaping, Narrator/AccessKit and high-DPI/multi-renderer testing remain open. Earlier captures in this pass precede the final outside focus-ring refinement; the final executable above includes it.
