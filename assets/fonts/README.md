# Bundled UI fonts

PI GUI embeds **Source Sans 3** by Adobe. Regular text (400), Medium controls (500) and Semibold headings (600) use separate, unmodified TrueType files. Existing egui fallback and monospace fonts remain available; no system font installation or runtime download is required.

Upstream: Adobe Source Sans, release **3.052R**, pinned to commit `ed1808970eb3c7301c9a523bee26473ba0bb62fa`, directory `TTF`. Assets are redistributed under the included **SIL Open Font License 1.1** in [OFL.txt](OFL.txt), including Adobe's copyright and reserved-name notice. The same license is embedded in the executable at **App settings → About → Source Sans 3 · font license**.

| Asset | Weight | Bytes | SHA-256 |
| --- | --- | ---: | --- |
| `SourceSans3-Regular.ttf` | 400 | 431,196 | `4644c81b86ec9caaa76b634889968ed3c4f4f52f054855933acc7c2b21e53b0f` |
| `SourceSans3-Medium.ttf` | 500 | 424,748 | `a7af35c1cab5dd0b29d742f86f2edfdf83fa7ec213643e765c5c51a2dc24edbc` |
| `SourceSans3-Semibold.ttf` | 600 | 425,904 | `a3f4f8dcf343a8f24dc61951de93f3ba1558b15cd250ba24af8a40e957081b7d` |

The three files total **1,281,848 bytes before linking/compression**. Source Sans 3 replaces Be Vietnam Pro. Font selection, comparison scope and verification are recorded in [TYPOGRAPHY.md](../../docs/TYPOGRAPHY.md).

Run `node scripts/check-ui-fonts.mjs` to check TrueType signatures, PostScript identities, actual weights, 181 required Vietnamese/UI glyphs per face, and the bundled license. Coverage includes precomposed Vietnamese characters and combining tone/vowel marks. The check requires Node and does not invoke PI or a provider. Glyph coverage alone does not establish native shaping, IME or DPI acceptance.

Official sources:

```text
https://github.com/adobe-fonts/source-sans
https://github.com/adobe-fonts/source-sans/releases/tag/3.052R
https://github.com/adobe-fonts/source-sans/tree/ed1808970eb3c7301c9a523bee26473ba0bb62fa/TTF
https://github.com/adobe-fonts/source-sans/blob/ed1808970eb3c7301c9a523bee26473ba0bb62fa/LICENSE.md
```
