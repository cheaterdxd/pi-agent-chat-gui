# UI typography: Source Sans 3

## Decision

Replace Be Vietnam Pro with **Source Sans 3**. The requested direction is a quieter, less geometric typeface for long chat passages, with readable Vietnamese and compact settings/control labels. Adobe describes Source Sans as designed for user-interface environments. This choice changes the font family; the existing palette, text sizes and control dimensions stay in place.

- Regular 400: messages, forms and body text at the existing 15 logical points.
- Medium 500: buttons and model controls at 13 points.
- Semibold 600: headings at 20 points and existing emphasized labels.
- Supporting text keeps the existing 11–12 point sizes. Code keeps egui's monospace family, and existing fallback faces remain available.

Use the actual font files for each weight. The release embeds them and their OFL license; fonts are not fetched at startup. Provenance, sizes, SHA-256 hashes and the upstream pin are in [the bundled-font README](../assets/fonts/README.md).

## Options considered

| Family | Role in the decision |
| --- | --- |
| Be Vietnam Pro | Previous embedded family; the user requested a different appearance. |
| Source Sans 3 | Selected. Adobe's UI-oriented family, with the three required static weights and verified Vietnamese/UI coverage in the bundled files. |
| IBM Plex Sans | Downloaded as an alternative with matching 400/500/600 weights and its upstream license. Source Sans 3 was chosen for the intended quieter reading style; this is an aesthetic decision, not a readability benchmark. |
| Segoe UI | Considered as a Windows system-font direction. The implementation retains a pinned, redistributable embedded family for consistent availability. |

Research used the official Adobe and IBM repositories. Source Sans 3 is pinned to Adobe release **3.052R**, commit `ed1808970eb3c7301c9a523bee26473ba0bb62fa`. The IBM comparison used commit `ba3013d72a8419a22c758cc51c44e04ac7ea565b`. Neither pin is a claim about the latest available release.

The local GDI specimen compares English/Vietnamese at 13, 15 and 16 px, digits, punctuation and combining marks. It is a font-shape specimen rather than evidence of egui rasterization. Research downloads and local review artifacts are excluded from source control.

## Integration and layout

`theme::load_font` registers Regular as the first proportional font and the other two weights as named families. Existing egui fallback and monospace definitions remain intact. App settings → About exposes the bundled Adobe OFL notice.

The new font exposed a pre-existing wrapping assumption in the demo profile editor at a 480-point window width: a nested thinking-level combo could grow the settings window beyond the viewport. The label and combo now reserve their combined width as one wrapping group. The existing settings geometry regression covers that size in both themes and both modes; the assertion was retained.

The selection does not add a font picker, change saved workspace data, or alter PI process ownership.

## Verification boundaries

`node scripts/check-ui-fonts.mjs` verifies font identities, weights 400/500/600, TrueType signatures, **181 required glyphs in each face**, the license and reported asset hashes. The glyph set covers Vietnamese NFC characters and NFD combining marks. This passed for all three bundled Source Sans 3 files.

Existing headless egui tests inspect real app text layout and control geometry. These checks do not establish visual quality, native Vietnamese IME composition, detailed combining-mark placement, screen-reader behavior or high-DPI rendering. Native review must use an isolated demo process and the existing foreground guards. Earlier Be Vietnam Pro screenshots and benchmarks do not measure this font revision.

## Verified checkpoint

- Formatting and strict offline Clippy passed. The full offline suite passed **234 tests, 0 failed, 1 ignored**; the ignored case is an explicit performance measurement.
- Standard and isolated review release builds both passed with `--offline --locked`.
- A guarded native **demo** process was resized to **960×680**, captured, and used to paste/copy back an exact **154 UTF-16-code-unit** sample containing both precomposed Vietnamese and combining marks. Only CRLF was normalized. The original clipboard was restored by the review helper. This is a text round-trip check, not an IME-composition or glyph-placement acceptance test.
- Native captures are local review artifacts at `.local/font-review/source-sans-native.png` and `.local/font-review/source-sans-vietnamese.png`. The demo process closed gracefully; zero GUI processes remained. No PI connection or model call was made.
- `git diff --check` passed. Font files match the upstream downloaded hashes; the license retains Adobe's notice and OFL terms, with trailing whitespace removed.

| Executable | Bytes | SHA-256 |
| --- | ---: | --- |
| `target/release/pi-harness-gui.exe` | 6,578,176 | `8a5aae3b5ef51b6b6551327e7b86611151c955ad25711ec3c2655d7c9fa5d45b` |
| `target/ui-review/release/pi-harness-gui.exe` | 6,578,176 | `92f5d35026903a1ad0d482cab298743f7a29477ffaa65a84259d1f58d5e0524b` |

The native captures and text round-trip belong to the review executable above. These are current-worktree artifacts, not a font-only size or performance comparison. Full visual acceptance, Vietnamese IME, detailed mark positioning, high DPI and accessibility remain open.

## Official sources

```text
https://github.com/adobe-fonts/source-sans
https://github.com/adobe-fonts/source-sans/releases/tag/3.052R
https://github.com/adobe-fonts/source-sans/blob/ed1808970eb3c7301c9a523bee26473ba0bb62fa/README.md
https://github.com/adobe-fonts/source-sans/blob/ed1808970eb3c7301c9a523bee26473ba0bb62fa/LICENSE.md
https://github.com/IBM/plex/tree/ba3013d72a8419a22c758cc51c44e04ac7ea565b
```
