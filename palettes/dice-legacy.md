# Palette: dice-legacy

Generated from `palettes/dice-legacy.hex`, `palettes/dice-legacy.tags` and `palettes/roles` by `cargo run -p engine --example palette-report`. Don't edit it by hand; a test fails when it's stale.

20 colours. Names are hue family, then OKLCH lightness out of 100.

## Colours

| # | Hex | Name | Nickname | Lightness | Chroma | Hue | Contrast on background |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | `#0a0908` | grey-14 |  | 0.14 | 0.01 | 69° | 1.0 |
| 2 | `#0f0e0d` | grey-16 |  | 0.16 | 0.01 | 68° | 1.0 |
| 3 | `#16140f` | grey-19 |  | 0.19 | 0.04 | 89° | 1.1 |
| 4 | `#3c3a37` | grey-35 |  | 0.35 | 0.02 | 78° | 1.8 |
| 5 | `#948d81` | grey-65 |  | 0.65 | 0.08 | 81° | 6.1 |
| 6 | `#f4f1ec` | grey-96 |  | 0.96 | 0.03 | 81° | 17.7 |
| 7 | `#5b8ef2` | blue-66 |  | 0.66 | 0.64 | 262° | 6.2 |
| 8 | `#d9564f` | red-62 |  | 0.62 | 0.66 | 26° | 5.1 |
| 9 | `#000000` | grey-0 |  | 0.00 | 0.00 | 0° | 1.1 |
| 10 | `#ffffff` | grey-100 |  | 1.00 | 0.00 | 90° | 19.9 |
| 11 | `#cac4b8` | grey-82 |  | 0.82 | 0.07 | 85° | 11.5 |
| 12 | `#57b56a` | green-70 |  | 0.70 | 0.56 | 148° | 7.8 |
| 13 | `#e8a23c` | orange-76 |  | 0.76 | 0.56 | 72° | 9.2 |
| 14 | `#9c6fd6` | violet-63 |  | 0.63 | 0.62 | 302° | 5.4 |
| 15 | `#a041c8` | magenta-56 |  | 0.56 | 0.83 | 314° | 3.9 |
| 16 | `#c84187` | magenta-59 |  | 0.59 | 0.73 | 352° | 4.3 |
| 17 | `#c86541` | red-62b |  | 0.62 | 0.54 | 40° | 5.1 |
| 18 | `#c1c841` | yellow-80 |  | 0.80 | 0.62 | 112° | 11.0 |
| 19 | `#58c841` | green-74 |  | 0.74 | 0.80 | 140° | 9.2 |
| 20 | `#41c894` | teal-75 |  | 0.75 | 0.56 | 163° | 9.4 |

## Roles

Each role's colour, its fit (0–1) and the next best, under the rule shown.

| Role | Colour | Fit | Then | Rule |
| --- | --- | --- | --- | --- |
| background | grey-14 `#0a0908` | 0.89 | grey-0 1.00, grey-16 0.87 | `pinned in .tags` |
| surface | grey-19 `#16140f` | 0.83 | grey-0 1.00, grey-16 0.86 | `pinned in .tags` |
| line | grey-35 `#3c3a37` | 0.70 | grey-0 1.00, grey-16 0.86 | `pinned in .tags` |
| text | grey-96 `#f4f1ec` | 0.96 | grey-100 1.00, grey-82 0.86 | `pinned in .tags` |
| dim | grey-65 `#948d81` | 0.90 | red-62b 0.91, violet-63 0.87 | `pinned in .tags` |
| accent | blue-66 `#5b8ef2` | 0.46 | green-74 0.44, teal-75 0.43 | `pinned in .tags` |
| danger | red-62 `#d9564f` | 0.75 | red-62b 0.62, magenta-59 0.56 | `pinned in .tags` |
| gold | yellow-80 `#c1c841` | 0.69 | orange-76 0.58, green-74 0.57 | `hue yellow, lightness high, chroma high ×0.5; avoid text` |
| ink | grey-0 `#000000` | 1.00 | grey-14 0.89, grey-16 0.87 | `pinned in .tags` |
| cell | grey-16 `#0f0e0d` | 0.86 | grey-0 1.00, grey-19 0.83 | `pinned in .tags` |
| shine | grey-100 `#ffffff` | 0.81 | grey-96 0.80, grey-82 0.72 | `pinned in .tags` |

## Sequence: pieces

Rule: `pinned in .tags`

| # | Colour | Contrast with ink | Contrast with text |
| --- | --- | --- | --- |
| 1 | grey-82 `#cac4b8` | 12.1 | 1.5 |
| 2 | blue-66 `#5b8ef2` | 6.6 | 2.8 |
| 3 | green-70 `#57b56a` | 8.2 | 2.3 |
| 4 | orange-76 `#e8a23c` | 9.7 | 1.9 |
| 5 | red-62 `#d9564f` | 5.4 | 3.5 |
| 6 | violet-63 `#9c6fd6` | 5.7 | 3.3 |
| 7 | magenta-56 `#a041c8` | 4.1 | 4.6 |
| 8 | magenta-59 `#c84187` | 4.6 | 4.1 |
| 9 | red-62b `#c86541` | 5.4 | 3.5 |
| 10 | yellow-80 `#c1c841` | 11.6 | 1.6 |
| 11 | green-74 `#58c841` | 9.8 | 1.9 |
| 12 | teal-75 `#41c894` | 9.9 | 1.9 |
