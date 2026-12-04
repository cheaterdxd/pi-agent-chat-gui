# Bundled UI fonts

PI GUI embeds **Be Vietnam Pro** from Google Fonts. The font's regular text, medium controls and semibold headings have independent actual font files/weights. UI appearance no longer depends on Segoe UI or another system-installed font. Existing egui fallback and monospace fonts remain available.

Upstream pin: Google Fonts commit `c13390277dfb1fcc7415d84ef7ef9cfc1e52f8c1`, directory `ofl/bevietnampro`. Assets are unmodified and redistributed under the included **SIL Open Font License 1.1** in `OFL.txt`. The license is also embedded in the executable and available under Settings → App & runtime → Be Vietnam Pro · font license.

| Asset | Weight | Bytes | SHA-256 |
| --- | --- | ---: | --- |
| `BeVietnamPro-Regular.ttf` | 400 | 132,948 | `cd1ef6e9d7db28ad5cdb88a65ccbe693870e60d340b791f349d248342b4fe4c3` |
| `BeVietnamPro-Medium.ttf` | 500 | 135,980 | `b60832bfa0fcd015158112c64d7e3fdad3b0c6287d1823f85a3103636e845268` |
| `BeVietnamPro-SemiBold.ttf` | 600 | 136,736 | `bd8e27eb02720b9d91e59e4f10a90878643219f25ce6a8d9a4f06a8a88d3bb71` |

Run `node scripts/check-ui-fonts.mjs` to verify TrueType signatures, real weights, Vietnamese precomposed letters, decomposed combining marks, representative UI characters and the presence of the bundled license. The check requires Node but does not invoke PI or a provider.

```text
https://fonts.google.com/specimen/Be+Vietnam+Pro
https://github.com/google/fonts/tree/c13390277dfb1fcc7415d84ef7ef9cfc1e52f8c1/ofl/bevietnampro
```
