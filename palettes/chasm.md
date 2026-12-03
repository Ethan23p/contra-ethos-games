# Palette: chasm

Generated from `palettes/chasm.hex`, `palettes/chasm.tags` and `palettes/roles` by `cargo run -p engine --example palette-report`. Don't edit it by hand; a test fails when it's stale.

22 colours. Names are hue family, then OKLCH lightness out of 100.

## Colours

| # | Hex | Name | Nickname | Lightness | Chroma | Hue | Contrast on background |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | `#85daeb` | cyan-84 |  | 0.84 | 0.34 | 212° | 8.1 |
| 2 | `#5fc9e7` | cyan-78 |  | 0.78 | 0.42 | 219° | 6.7 |
| 3 | `#5fa1e7` | blue-69 |  | 0.69 | 0.50 | 251° | 4.7 |
| 4 | `#5f6ee7` | blue-59 |  | 0.59 | 0.73 | 274° | 3.0 |
| 5 | `#4c60aa` | blue-51 |  | 0.51 | 0.48 | 270° | 2.2 |
| 6 | `#444774` | violet-42 |  | 0.42 | 0.30 | 280° | 1.5 |
| 7 | `#32313b` | grey-32 |  | 0.32 | 0.07 | 290° | 1.0 |
| 8 | `#463c5e` | violet-38 |  | 0.38 | 0.23 | 297° | 1.3 |
| 9 | `#5d4776` | violet-44 |  | 0.44 | 0.32 | 305° | 1.6 |
| 10 | `#855395` | magenta-52 |  | 0.52 | 0.46 | 318° | 2.2 |
| 11 | `#ab58a8` | magenta-59 |  | 0.59 | 0.60 | 329° | 2.9 |
| 12 | `#ca60ae` | magenta-64 |  | 0.64 | 0.65 | 339° | 3.5 |
| 13 | `#f3a787` | orange-79 |  | 0.79 | 0.40 | 44° | 6.5 |
| 14 | `#f5daa7` | yellow-90 |  | 0.90 | 0.29 | 83° | 9.4 |
| 15 | `#8dd894` | green-82 |  | 0.82 | 0.48 | 147° | 7.6 |
| 16 | `#5dc190` | green-74 |  | 0.74 | 0.48 | 160° | 5.8 |
| 17 | `#4ab9a3` | teal-72 |  | 0.72 | 0.42 | 178° | 5.3 |
| 18 | `#4593a5` | cyan-62 |  | 0.62 | 0.32 | 215° | 3.6 |
| 19 | `#5efdf7` | teal-91 |  | 0.91 | 0.53 | 192° | 10.3 |
| 20 | `#ff5dcc` | magenta-72 |  | 0.72 | 0.91 | 342° | 4.7 |
| 21 | `#fdfe89` | yellow-97 |  | 0.97 | 0.56 | 109° | 12.0 |
| 22 | `#ffffff` | grey-100 |  | 1.00 | 0.00 | 90° | 12.8 |

## Roles

Each role's colour, its fit (0–1) and the next best, under the rule shown.

| Role | Colour | Fit | Then | Rule |
| --- | --- | --- | --- | --- |
| background | grey-32 `#32313b` | 0.74 | violet-38 0.65, violet-42 0.61 | `lightness low, chroma low ×0.3` |
| surface | violet-38 `#463c5e` | 0.64 | violet-42 0.60, violet-44 0.58 | `lightness low, chroma low ×0.2; avoid background` |
| line | violet-42 `#444774` | 0.60 | violet-44 0.58, blue-51 0.50 | `lightness low, chroma low ×0.2; avoid background, surface` |
| text | grey-100 `#ffffff` | 1.00 | yellow-90 0.84, yellow-97 0.80 | `lightness high, chroma low ×0.5` |
| dim | cyan-62 `#4593a5` | 0.98 | magenta-52 0.90, magenta-59 0.89 | `lightness 0.6, chroma 0.3 ×0.5; avoid text` |
| accent | cyan-78 `#5fc9e7` | 0.66 | cyan-84 0.60, teal-91 0.58 | `hue cyan, chroma high ×0.5, lightness 0.8 ×0.5` |
| danger | magenta-72 `#ff5dcc` | 0.59 | orange-79 0.51, magenta-64 0.44 | `hue red, chroma high ×0.8, lightness 0.7 ×0.3` |
| gold | yellow-97 `#fdfe89` | 0.75 | yellow-90 0.57, green-82 0.48 | `hue yellow, lightness high, chroma high ×0.5; avoid text` |
| ink | grey-32 `#32313b` | 0.74 | violet-38 0.65, violet-42 0.61 | `lightness low, chroma low ×0.3` |
| cell | violet-38 `#463c5e` | 0.64 | violet-42 0.60, violet-44 0.58 | `lightness low, chroma low ×0.2; avoid background` |
| shine | grey-100 `#ffffff` | 0.81 | yellow-97 0.81, yellow-90 0.77 | `lightness high, hue yellow ×0.3, chroma low ×0.3` |

## Sequence: pieces

Rule: `lightness 0.8 ×2, chroma high ×0.6; spread 0.3; avoid background, surface, line, text, danger, ink`

| # | Colour | Contrast with ink | Contrast with text |
| --- | --- | --- | --- |
| 1 | green-82 `#8dd894` | 7.6 | 1.7 |
| 2 | magenta-64 `#ca60ae` | 3.5 | 3.6 |
| 3 | orange-79 `#f3a787` | 6.5 | 2.0 |
| 4 | blue-69 `#5fa1e7` | 4.7 | 2.7 |
| 5 | cyan-78 `#5fc9e7` | 6.7 | 1.9 |
| 6 | yellow-97 `#fdfe89` | 12.0 | 1.1 |
| 7 | teal-91 `#5efdf7` | 10.3 | 1.2 |
| 8 | blue-59 `#5f6ee7` | 3.0 | 4.3 |
| 9 | green-74 `#5dc190` | 5.8 | 2.2 |
| 10 | yellow-90 `#f5daa7` | 9.4 | 1.4 |
| 11 | cyan-84 `#85daeb` | 8.1 | 1.6 |
| 12 | teal-72 `#4ab9a3` | 5.3 | 2.4 |
