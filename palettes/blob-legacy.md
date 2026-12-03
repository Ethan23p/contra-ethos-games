# Palette: blob-legacy

Generated from `palettes/blob-legacy.hex`, `palettes/blob-legacy.tags` and `palettes/roles` by `cargo run -p engine --example palette-report`. Don't edit it by hand; a test fails when it's stale.

15 colours. Names are hue family, then OKLCH lightness out of 100.

## Colours

| # | Hex | Name | Nickname | Lightness | Chroma | Hue | Contrast on background |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | `#08090c` | grey-14 |  | 0.14 | 0.03 | 270° | 1.0 |
| 2 | `#16181f` | grey-21 |  | 0.21 | 0.06 | 273° | 1.1 |
| 3 | `#2c2f38` | grey-31 |  | 0.31 | 0.07 | 271° | 1.5 |
| 4 | `#8b8f9c` | grey-65 |  | 0.65 | 0.08 | 272° | 6.2 |
| 5 | `#f2f4f8` | grey-97 |  | 0.97 | 0.02 | 265° | 18.1 |
| 6 | `#d9564f` | red-62 |  | 0.62 | 0.66 | 26° | 5.1 |
| 7 | `#f5c542` | yellow-84 |  | 0.84 | 0.61 | 88° | 12.3 |
| 8 | `#fff6d6` | yellow-97 |  | 0.97 | 0.17 | 94° | 18.4 |
| 9 | `#0b0d12` | grey-16 |  | 0.16 | 0.04 | 268° | 1.0 |
| 10 | `#38bdf8` | cyan-75 |  | 0.75 | 0.56 | 233° | 9.3 |
| 11 | `#34d399` | teal-77 |  | 0.77 | 0.61 | 163° | 10.4 |
| 12 | `#fb7185` | red-72 |  | 0.72 | 0.68 | 13° | 7.4 |
| 13 | `#fbbf24` | yellow-84b |  | 0.84 | 0.66 | 84° | 11.9 |
| 14 | `#a78bfa` | violet-71 |  | 0.71 | 0.64 | 294° | 7.3 |
| 15 | `#f97316` | orange-70 |  | 0.70 | 0.75 | 48° | 7.1 |

## Roles

Each role's colour, its fit (0–1) and the next best, under the rule shown.

| Role | Colour | Fit | Then | Rule |
| --- | --- | --- | --- | --- |
| background | grey-14 `#08090c` | 0.89 | grey-16 0.87, grey-21 0.83 | `pinned in .tags` |
| surface | grey-21 `#16181f` | 0.82 | grey-16 0.86, grey-31 0.73 | `pinned in .tags` |
| line | grey-31 `#2c2f38` | 0.73 | grey-16 0.86, grey-65 0.44 | `pinned in .tags` |
| text | grey-97 `#f2f4f8` | 0.97 | yellow-97 0.92, grey-65 0.74 | `pinned in .tags` |
| dim | grey-65 `#8b8f9c` | 0.89 | red-62 0.86, violet-71 0.82 | `pinned in .tags` |
| accent | cyan-75 `#38bdf8` | 0.64 | teal-77 0.45, orange-70 0.41 | `hue cyan, chroma high ×0.5, lightness 0.8 ×0.5` |
| danger | red-62 `#d9564f` | 0.75 | orange-70 0.71, red-72 0.69 | `pinned in .tags` |
| gold | yellow-84 `#f5c542` | 0.71 | yellow-84b 0.71, yellow-97 0.57 | `pinned in .tags` |
| ink | grey-16 `#0b0d12` | 0.87 | grey-14 0.89, grey-21 0.83 | `pinned in .tags` |
| cell | grey-16 `#0b0d12` | 0.86 | grey-21 0.82, grey-31 0.73 | `lightness low, chroma low ×0.2; avoid background` |
| shine | yellow-97 `#fff6d6` | 0.83 | grey-97 0.79, yellow-84 0.72 | `pinned in .tags` |

## Sequence: pieces

Rule: `pinned in .tags`

| # | Colour | Contrast with ink | Contrast with text |
| --- | --- | --- | --- |
| 1 | cyan-75 `#38bdf8` | 9.1 | 1.9 |
| 2 | teal-77 `#34d399` | 10.1 | 1.7 |
| 3 | red-72 `#fb7185` | 7.2 | 2.4 |
| 4 | yellow-84b `#fbbf24` | 11.6 | 1.5 |
| 5 | violet-71 `#a78bfa` | 7.1 | 2.5 |
| 6 | orange-70 `#f97316` | 6.9 | 2.5 |
