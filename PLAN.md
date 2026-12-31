# Implementation plan

**The specs are the authority over this file:** the [Dice Merge spec](https://claude.ai/artifact/QRSnQJdftGLfMRGVJ9PVMS) and the [Blob Merge spec](https://claude.ai/artifact/S7AQrY5WxxDhFBRrWFtrJh) say what the games are. This file holds the plan, what's next, and the engineering history.

The living plan for rebuilding Dice Merge and Blob Merge in Rust + WebGPU and publishing them on contra-ethos.com. Tick steps as they land, and log decisions at the bottom.

**Current phase: 5, Shared UI (later sessions).** Phases 0 to 4 are done: both games are playable end to end at play.contra-ethos.com, keep their progress, and have an in-game menu. What's next is under Next, below.

## Goal state

- Both games are playable at contra-ethos.com, in the browser and on a phone, rendered with WebGPU and matching their specs.
- One shared engine crate covers the GPU, the frame loop, input and 2D drawing, so a third game costs only its rules and its look.
- The games later move into one custom shared UI (menus, settings, tuning) built on the same engine. That comes in later sessions; the plan only keeps the path open.

## Architecture

```
contra-ethos-games/            Cargo workspace
├─ crates/
│  ├─ engine/                  wgpu device + surface, frame loop, unified pointer/touch input,
│  │                           instanced SDF shape renderer (circles, rounded rects), text later
│  ├─ dice/                    Dice Merge rules: pure Rust, no rendering deps
│  └─ blob/                    Blob Merge rules + fixed-step physics: pure Rust
├─ apps/
│  ├─ sandbox/                 engine playground: rendering experiments, pipeline checks
│  ├─ dice/                    dice logic + engine → native window and wasm
│  └─ blob/                    blob logic + engine → native window and wasm
├─ web/                        HTML shells, the build script, output for the site
├─ CLAUDE.md
└─ PLAN.md
```

Why it's split this way:
- **Logic sits apart from the renderer.** The rules can then be tested natively and quickly against the spec, and they survive any renderer or UI change. It also matches how the specs separate Entities and Capabilities from presentation.
- **Every app runs natively as well as in the browser.** Native builds iterate faster and give clearer errors. They also let us render headless to PNG, so Claude can check visuals without a browser (the screenshot-strip approach that works well in Phosphor-Sand).
- **The site stays static.** contra-ethos.com stays plain HTML and CSS. This repo builds static bundles (`.wasm` + JS glue + HTML) and publishes them at `play.contra-ethos.com/<game>/`.

## Phases

### 0. Foundations: prove the whole pipeline with a trivial frame
- [x] 0.1 Toolchain: update Rust, add the `wasm32-unknown-unknown` target, and install Trunk.
- [x] 0.2 Workspace skeleton: the crates and apps above, all empty, with `cargo test --workspace` green.
- [x] 0.3 `engine`: a wgpu surface that clears to a colour and draws animated SDF circles, natively and in the browser, with resize and device-pixel-ratio handling. Shown in `apps/sandbox`.
- [x] 0.4 Phone check: Ethan opens https://play.contra-ethos.com/sandbox/ on his phone and confirms it renders.
- [x] 0.5 Deploy smoke test: a push to `main` builds the site and publishes it to play.contra-ethos.com through GitHub Actions and Pages.
- [x] 0.6 Headless snapshot: render a frame offscreen to PNG natively, for visual checks.
- [x] 0.7 Fill in the Commands section of `CLAUDE.md`.

### 1. Engine minimum
- [x] Instanced shape renderer: circles and rounded rects with fill, outline, glow, rotation and scale; colour and alpha per instance; one pass, one draw call (`shapes.rs`, `shapes.wgsl`).
- [x] Unified pointer input: mouse and touch, tap, drag, hold, mapped to world coordinates through `View` (`input.rs`).
- [x] Frame loop with a fixed simulation step (120 Hz default) and interpolated rendering via `Frame::alpha`; headless snapshots step the same way (`runner.rs`, `headless.rs`).
- [x] Text: SDF glyph atlas built at startup from Fredoka SemiBold, drawn by the shape shader, so text gets outlines and glow too; digits are tabular (`text.rs`).
- [x] Dev tuning panel in egui: `Tunable` + `Tuner` (initial / default / current, presets, per-field reset, Copy values as text, saved to localStorage). Open with the dots top right or F1 (`tune.rs`).
- [x] Config panel v2 (Ethan's flexible config panel spec): floating corner button, parameter cards with pins, option island with profiles (load/save all or pinned, keep on device, make default), pinned-cards widget. Fixes the freeze and input leaking of v1 (`panel.rs`, `tune.rs`).
- [x] Practical pass on the dice settings: snapback is time + bounce instead of raw stiffness/damping (it could oscillate forever at zero damping); the pop glow stops growing past impact 4 (it swamped the board at high values). Mass-scaled durations keep their caps: weight is exponential, so a value-12 piece would turn for 1.35 s.
- [x] Config panel to Ethan's revised spec: cards read `Label  current (profile)`, the device default and "to ship" are separate marks, pinned cards in the widget are the full cards. Ethan's tuned values shipped as the dice defaults.
- [x] Layout standard: `engine::Screen` anchors and units; the dice score band is anchored to the top in ems with the play area fitted below; the panel is sized in ems; the pinned widget is compact rows at the top for dice (`App::config_widget_top`).
- [x] Phone check of the Phase 1 sandbox: tap, drag, hold, panel, Copy values. Ethan's tuned gravity (420) is now the sandbox default.
- [x] Config panel v3 (Ethan's 2026-12-21 list): one column holding everything, no veil, touches outside it reach the game; a global section (palette, profiles, the button) in the bottom fifth; refinements, values kept across reloads, reset to Shipped by a new build (`panel.rs`, `tune.rs`).
- [x] Blurbs in the config panel (Ethan, 2026-12-29): `Schema::about` for fields, charts and groups, `Tunable::about_profile` for built-in profiles, and an "All blurbs" checkbox beside the panel's buttons. First for the sand game; Dice and Blob get theirs with Ethan's next config pass.
- [x] Partial built-in profiles (for the sand game, 2026-12-29): `Tunable::profile_groups` names the groups a profile covers, and loading it leaves the rest as the player has it.
- [x] Slider pass (Ethan, 2026-12-21): our own slider (`slider.rs`), live only on the selected card; round units, notches, log scale for wide ranges, repeat while held, the profile's value marked on the track; typed values, foldable groups, rename and delete for profiles.
- [x] Blob Merge keeps a best score (Ethan, 2026-12-27): under the pool top left, on the game-over screen, and "Reset best" in its panel.
- [x] "Reset best" beside "New game" in the Dice panel (Ethan, 2026-12-27): asks first, and resets only the mode in play.
- [x] Config cards never run past the panel: when a card's values leave its label less than 6 em, they take their own row (long choice names had pushed the whole panel off the left edge on phones). `Schema::steps` adds a notched slider for ordered choices, one notch per option. `snapshot_phone_panel` (ignored test) renders the open panel at phone size to `target/panel/phone.png`.

### 2. Dice Merge
The discrete game comes first: it's the cheapest way to prove the spec → code → test loop.
- [x] `crates/dice`: entities, the capabilities (Spawn, Rotate, Place, Merge) and every policy, with one test group per policy. All constants in `Rules`; the oldest-survivor experiment is `Rules::survivor`.
- [x] Settling runs as a synchronous fixed-point loop that returns a step timeline for presentation (`Turn::steps`: Place, Fall, Merge per generation, Spawn, Replace, End).
- [x] `apps/dice`: board, queue, drag-to-place with rotate, merge and gravity animation weighted by mass. Dice show pips up to 6 and digits from 7. The merge plays as the old build's pulse train: dice leave one at a time along the neighborhood, each landing rings, then the survivor pops. Placing mid-animation skips the rest of the last turn.
- [x] Tunables for every policy constant, board size, gravity on/off and its direction, plus every timing and look constant (`apps/dice/src/config.rs`).
- [x] Spec open experiment: a toggle so merges converge on the oldest die instead of the youngest (Rules panel).
- [x] Feel pass on the phone against the old build (Ethan, 2026-10-23).

### 3. Blob Merge
- [x] `crates/blob`: blobs, bonds, merges and the field; Move (Lennard-Jones with a soft core and force cap, the saturating well at the tracked centre, damping, bond springs), Merge (convergence on the shared centre, joins, the light push), Launch and Seed, at a fixed dt with substeps.
- [x] Purge: blobs below the pool's floor leave the field, unless they're merging or about to.
- [x] Policies with tests: motion, identity, threshold and m, bonding, merging (convergence on the shared centre, joins during convergence, bigger jumps for bigger merges), launching, seeding.
- [x] Policies with tests: pool window, draw, scoring and combo, nova, ending (`Game`, `Rules`).
- [x] The gloopy merge look: `engine::Goo`, a smooth-union SDF pass. Identical blobs fuse within the blend, merging blobs flow together, bonds draw as tethers; each pixel is drawn by its nearest circle only, so groups render once without seams, in one draw call (`goo.rs`, `goo.wgsl`, `apps/blob/src/look.rs`).
- [x] The overflow warning, beyond the rim's red pulse: after a second outside, a ring closes on each stray and reaches it as the grace ends, the screen edges glow, and the last 3 seconds count down over the field. All in the panel's Overflow warning group.
- [x] Physics presets and live tuning: every `Physics` constant in the panel; the old build's Light / Flowey, Thick Liquid and Clay Clumps as presets.
- [x] Physics sandbox (`apps/blob`): plain circles, bonds as bridges, aim and release to launch. Tuned by Ethan (2026-10-24).
- [x] The rules in the app: score and combo readout, the pool, points rising from merges, purge and nova placeholders, the rim pulsing as a blob runs down the grace, game over and tap to play again.
- [x] Feel pass on the phone, including rapid-fire launching (Ethan, 2026-10-26). Game over and its 6.5 s grace feel right.
- [x] Pool feel: the floor rose a bit too quickly, so the pool now widens every 3 doublings instead of 6.
- [x] Combo by merges, not time: it counts merges over the last 3 launch windows, replacing the 1.4 s reset.
- [x] Effects, hand-rolled: a merge lands big and wobbles to size, with a splash ring and droplets; a purge greys and deflates, shedding drops; a nova flashes, sends a gold shockwave and droplets, and the new seed grows in outward. The opening seed grows in too.
- [x] Glimmer: peak blobs get a gold rim, a sheen that sweeps across and waits out of sight before looping, and glints that move only while dark. Every look constant is in the panel's Look and Glimmer groups.
- [x] Digit treatment: a hard shadow at 80% opacity, shifted 0.065 × digit right and down, with no outline (Ethan, 2026-10-31).
- [x] Phone pass on the look, and on the dice slots and layout (Ethan, 2026-10-31).
- [x] Digit pass (2026-12-06): the shadow takes the colour opposite the digits (light digits get a dark shadow, dark digits a light one); values abbreviate from five digits (16384 is 16k, then M, B, T, aa, ab, … without end, `engine::number`); values have no ceiling (`blob::Value` keeps the exponent, the score is an exact big integer); digits fit the blob less a padding, capped at a largest size; the pool line shows only its lowest and highest values; text edges are smooth at any size (the glyph atlas is supersampled 8× and baked at build time by `crates/engine/build.rs`).
- [x] Pool difficulty schedule (2026-12-07): growth (every value from 2), grace from 4096 (the floor rises, the pool holds at 11 values), slip from 512k (one more value every 4th doubling), a new group at 16M; grace → slip → group repeats as eras of 12 doublings up to 6 groups (`Rules::width`, `Rules::groups`, on `Game::record`). Replaces the random levers. `cargo run -p blob --example pool` prints the pool per peak.
- [x] The pool as blobs (2026-12-27): one grey blob per value in the pool, in centred rows under the score, replacing the "POOL low – high" text (`look::draw_pool`; config group "Pool display" sets their size and opacity).
- [x] Nova cooldowns (2026-12-09): each nova seed sits out merging for its own random time, up to `Rules::nova_cooldown` (3 s, then 1 s from 2026-12-13), so big seeds merge in steps (`Blob::cooldown`; config "Nova seeds wait up to"). Nova seeds per group now go to 100.
- [x] Nova and exclusion flair (2026-12-27); Ethan's pick ships (freeze, shake, cross-out, shards, name) and the rest is on in the "In-dev" profile (`Config::in_dev`): a freeze frame for each, the field dimming, rays, glints and a shake for a nova; a flash, a cross-out stroke, shards, a shake and "2 OUT" for an exclusion. Launches made during a freeze are held and leave when it ends.
- [x] The next blob waits beside the launcher on its ring (Ethan, 2026-12-28), smaller, instead of a NEXT readout top right, and rolls in on a launch (config group "Next blob").
- [x] Points and notices off the blobs (Ethan, 2026-12-28): points start and drift away from the field's centre, and the nova's name and the value that left sit a fifth of the screen higher. All tunable; texts are kept whole on the screen and below the readout.
- [x] Implementation zoo (Ethan, 2026-12-27): a second view of Blob, picked on the config panel's View card. One section per animation, looping every 4.5 s (config group "Implementation zoo": loop, speed, section width) on exactly the panel's current values, with a toggle per effect and Enable all / Disable all. The toggles are the config's own fields, so profiles save and load them (`apps/blob/src/zoo/`).
- [x] Dice Merge's implementation zoo (Ethan, 2026-12-31): the same page (`engine::zoo`) with nine sections: merge, cascade, weight, fall, drag and drop, rejected drop, rotate, new pieces, values. Each runs a `Table` (`apps/dice/src/table.rs`), the game's own playfield, split from the app for this.
- [x] Curve controls in both games (Ethan, 2026-12-31): `engine::Curve` with `Schema::curve`, on every timed motion in Dice and Blob's rings, points, shockwave, seeds and next blob; an acceleration curve, start speed and top speed for falling dice; the well's pull curve, merge braking and wobble speed in Blob. The shipped look is unchanged.
- [x] Zoo cards and drawn curves (Ethan, 2026-12-31): both zoos use the config panel's own cards (`engine::page`), and the animation stays on screen while its cards scroll. A curve is one card: five drawn shapes to tap and a strength slider. Falls lose their start speed and acceleration curve, and draw the fall instead (`Schema::plot`), as do Blob's well pull and wobble.

### 4. Publish
- [x] Release builds: a 1.25 MB gzipped budget per game that fails the deploy (`web/build.sh`), a loading screen, and a message when WebGPU isn't available or finds no adapter.
- [x] Persistent state: a game in progress survives reloads and leaving the site (`Game::to_save`, `Game::from_save`, in localStorage). Dice saves on every action, Blob every half second.
- [x] In-game menu with New game two taps away, separate from the config panel, pausing the game while open (`engine::Menu`). Ships with persistent state, since a saved game needs a way out.
- [x] Both games reachable from the contra-ethos.com home page, through their project pages' Play links; they stay at play.contra-ethos.com.
- [x] Dev mode: a switch in the in-game menu that shows or hides the config overlay (`Menu::dev`, `App::overlay`).
- [x] Openings that teach (`Game::new` in both rules crates), Dice's board-relative spawn law (`Rules::value_ratio`, `Rules::headroom`; it replaced the mature draw on 2026-12-20), Blob's group novas, difficulty levers and Exclude toggle, and a bot for each game (`--example bot`).

### 5. Shared UI (later sessions)
- [ ] Design pass: menus, settings, tuning, game switching, one visual language.
- [ ] Build it on `engine`, replacing the dev panel for players.

### Palette system ([plan](https://claude.ai/artifact/FHmFn6Yzv3V6QN2tVoSqis))
Every colour comes from a palette through a role, so a whole palette swaps by dropping in a `.hex`. Palettes live in `palettes/`; the module is `engine::palette`.
- [x] 1. Palette engine and gallery: parse Lospec `.hex`, OKLCH names and tag scores, the role rules (`palettes/roles`), pins and nicknames (`<name>.tags`), the colour chip, the generated report (`palettes/chasm.md`) and the gallery at `/palette/` (`apps/palette`). **Checkpoint:** Ethan looks at the gallery and we align names, tags and roles.
- [x] 2. Every colour in the merge games, the engine menu, the sandbox, the loading pages and the site index is on roles. Each game draws in a legacy palette of its old colours (`dice-legacy`, `blob-legacy`, every role pinned), so nothing changes on screen; `colours_live_only_in_palettes` fails on any hex colour outside `palettes/`, and checks each page's `<meta name="palette">`. New roles: `cell` and `shine`. The config panel's egui colours move in step 3.
- [x] 3. Palette picker and role pins in the config panel ("Palette" in the option island, every app with a panel): switch palettes live, pin any single role to any colour, "Copy pins" gives the `.tags` lines. Pins last until reload. The panel's own colours come from the roles too.
- [x] 4a. Both games on Chasm. Blob groups draw their piece colours per game, kept apart (`palette::varied`); blob digits are light or dark, whichever reads best on the blob.
- [x] Slice picker: the gallery's Slices page shows any palette's spec box (hue × lightness, nearest colour, after CENSOR) with six draggable slices, each drawn flat and smooth over blob values on a wave. For choosing Blob Merge's per-group value ramps.
- [x] Blob value colours: each group follows its slice on the wave, blended smoothly. Ethan's six Chasm slices live in `palettes/chasm.tags` (`slice n …` lines); the config's Value colours group tunes the wave, smooth/flat and saturation. Palettes without slices fall back to the piece colours lightening toward text. Each group also has a base colour (the palette colour at its slice's middle); the ramp lies over it at the config's overlay opacity, 1 by default (2026-12-06, Ethan).
- [ ] 4b. Tuning on Ethan's phone (the panel's Palette section pins roles live; Copy pins sends them back).
- [ ] 5. Record it in both spec docs; leave falling-entropy-engine a written scaffold (no code) for joining later.
- [ ] 6. Later: sand opts in; a monochrome palette proves the scoring.

**The fewest tags, each carrying a score.** It's easy to blur "a distinct tag" with "a different score on the same tag". Tags are lightness, chroma and hue; `lightness: high` is a score, not a `light` tag, and warm or cool is a region of hue. Add a tag only when those three can't express something.

### Later: Phosphor-Sand joins the platform
A separate undertaking under the same umbrella. It's plain JS + WGSL today, so joining means porting the host to Rust/wgpu; the WGSL shaders can largely carry over. Plan it once phases 0–1 have settled the engine.

## Next

- [ ] Ethan's phone pass on config panel v3, and his call on what "Device default" does (now: a fresh visit starts from it, a new build still starts from Shipped).
- [ ] Ethan's look at the select screen's halftone on his phone; its tunables show in the config panel with Dev mode on.
- [ ] Palette system: step 4b, tune Chasm on Ethan's phone (pins from the panel go into `palettes/chasm.tags`). Then step 5: record the palette system in both spec docs and leave falling-entropy-engine a written scaffold.
- [ ] Ethan's phone pass on the overflow warning, saved games, the menu, Dev mode, both openings, group novas, difficulty and the three new colours.
- [ ] Check the loading screen and the no-WebGPU message on screen; neither has been seen yet.
- [ ] Phase 5 design pass, when Ethan calls it.
- [ ] Ethan's phone pass on the pool schedule, and on a nova of 40 seeds with cooldowns (he'll judge whether piling up needs more).
- [ ] Ethan's phone pass on the digit padding and largest size. (Settled 2026-12-06: light shadows on dark digits stay at 80%, letter suffixes after T, the score abbreviates past 9 digits.)
- [ ] Ethan's look through Blob's implementation zoo on his phone: which effects still need a toggle.
- [ ] Ethan's look through Dice's implementation zoo on his phone: which effects still need a toggle, and whether acceleration and drop settle (off as shipped) are worth switching on.

## Open decisions

None right now.

## Decision log

| Date | Decision | Why |
| --- | --- | --- |
| 2026-10-22 | Rebuild both games in Rust + WebGPU (wgpu) in a new monorepo, `contra-ethos-games`. | A shared engine and later a shared UI; contra-ethos.com stays a static site. |
| 2026-10-22 | The specs are the source of truth; the old builds are reference for feel only. | The specs were deliberately revised ahead of the code. |
| 2026-10-22 | Game logic crates have no rendering dependencies. | Native tests against the spec, and freedom to change the renderer or UI. |
| 2026-10-22 | WebGPU only; no WebGL2 fallback. | Ethan doesn't need older browsers, and WebGPU now ships in every major browser. One backend means one set of shaders to tune. |
| 2026-10-22 | Trunk is the web build tool. | Dev server with rebuild on save, and a static `dist/` that drops into any host. |
| 2026-10-22 | egui for the dev tuning panel, standardised across both games on the dice schema (initial / default / current per tunable). | Fast to build and works on the web; Ethan already used in-game tuning in both old builds to find good values. |
| 2026-10-22 | Host at play.contra-ethos.com: GitHub Pages from this repo (public), built by Actions on every push to `main`. | The same pattern as sand.contra-ethos.com; each push puts a build on Ethan's phone with no tunnel. |
| 2026-10-22 | Everything players see is drawn with our own primitives: no DOM or CSS UI. | Full control over animation and feel; CSS fought the dice build. |
| 2026-10-22 | Rendering feedback loop: headless PNG strips for Claude, the live phone link for Ethan, and every look/feel constant in the dev panel. Ethan tunes on the phone and pastes "Copy values" text back; those become the new initials. | Ethan judges feel on a phone; Claude needs to see frames without a browser. |
| 2026-10-22 | One SDF pipeline for shapes and text; text from a runtime-built distance-field atlas of Fredoka SemiBold (OFL, the old dice display font). | Outlines, glow and any size for free, in one draw call that keeps draw order. The font is a placeholder until the visual design pass. |
| 2026-10-22 | The egui panel uses the game font, not egui's bundled fonts, and ships in every build for now. | Saves about 2 MB of wasm; Ethan tunes on the deployed build. Gate it out of player builds in phase 4. |
| 2026-10-23 | Config panel v2: egui sees every window event and runs every frame; the overlay decides who owns a press when it goes down (open panel: all; shut: only the button and widget, from last frame's rects). "Make default" sets this device's startup profile and copies its values for Claude to ship. New profile names come from the browser's prompt, since the canvas can't raise a phone keyboard. | v1 fed egui only while open, so a press that straddled opening or closing left egui with a stuck pointer (the freeze), and ownership came from last frame's `consumed`, so fresh taps leaked to the game. |
| 2026-10-23 | UI is placed by viewport anchor and sized in ems or viewport units, never raw pixels. | Ethan's standard, borrowed from game UI: one layout reads right on every phone and desktop, and text never shrinks below readable. |
| 2026-10-22 | Place ages dice by Manhattan distance from the anchor. | For 1–3-cell clusters it's the path distance through the cluster; Chebyshev would make an L's far end and corner tie. |
| 2026-10-22 | Every Place spawns, the final one included; `End` follows `Spawn` in the timeline. | Supply says each Place removes the head and appends a new cluster, so the queue length is always fixed. |
| 2026-10-22 | A dead queued cluster is re-rolled from the normal distribution up to 64 times, then falls back to a single die. | Keeps the spawn distribution where possible; a single die fits any empty cell, and a full board ends the game anyway. |
| 2026-10-22 | `rustfmt.toml`: 120 columns, `use_small_heuristics = "Max"`. | Matches how the engine was already written; `cargo fmt --all` keeps it consistent. |
| 2026-10-23 | Dice Spawn draws shapes uniformly up to rotation (I and L trominoes equally likely), then turns each a random number of quarter-turns. | Ethan's call over the old build's fixed-orientation odds; spec updated. |
| 2026-10-23 | Both spawn variety rules are on by default: exactly one pair in every 3-die cluster, no repeated value otherwise. | Ethan's call; spec updated. |
| 2026-10-23 | Dice show traditional pips up to 6, digits from 7. | Ethan's call. |
| 2026-10-23 | Placing while a turn still animates jumps that animation to its end. | Rapid play never waits on animation, and the board on screen never disagrees with the rules for long. |
| 2026-10-23 | The dice app's package is `dice-app` (binary `dice`), since the rules crate is `dice`. | Cargo package names must be unique in a workspace. |
| 2026-10-23 | Blob physics: a custom integrator in `crates/blob`, not a physics crate. | The forces are bespoke (Lennard-Jones, a saturating well, bond springs), and determinism matters for tests. |
| 2026-10-23 | Blob world units are the old build's pixels on a 600-unit field; its per-16 ms constants convert by ÷ 0.016 (damping: −ln(keep) ÷ 0.016). | The old presets carry over exactly as starting points. |
| 2026-10-23 | The launch speed is set by its reach: speed = reach × ring × damping. | Under linear damping a blob coasts speed ÷ damping, so the launch lands where intended whatever the fluid preset. |
| 2026-10-24 | Pool window: below a peak of 8 the window stays at 3 values rather than narrowing (the spec's floor((log₂ peak − 3) / 6) goes negative there). | A narrower window would offer only 4s and 8s on a field whose peak is lower. |
| 2026-10-24 | A queued entry the pool no longer allows re-rolls its value and keeps its group. | The player may already be aiming for that colour. |
| 2026-10-24 | Purge skips blobs that are merging or held for a merge; the merge finishes first. | Removing a blob mid-merge would cancel a merge the player already earned. |
| 2026-10-24 | Nova seeds around the last blob; a field emptied outright (only possible by purging) reseeds as a new game, without the bonus. | The spec covers one blob remaining, not none. |
| 2026-10-24 | Ending times each blob separately, by its centre's distance from the field centre; once over, the field keeps moving but the rules and launches stop. | Matches "any blob stays outside the rim for a continuous grace period". |
| 2026-10-26 | Seed opens with values 2–8. | Seeded 1s fell below the opening pool and were purged at once; a 1 also stood out too much visually. |
| 2026-10-26 | Values start at 2 everywhere: Seed, the pool's floor, and a nova's half value. | Ethan: a 1 stands out too much. The spec now says so. |
| 2026-10-26 | The pool's ceiling stays at half the peak; it widens every 3 doublings instead of 6. | Ethan's restatement describes the same shape; his floor felt like it rose too fast. |
| 2026-10-26 | The combo is 1 plus the merge credit (n − 1 per merge) over the last 3 launch windows; a window runs from one launch to the moment before the next. Merges before the first launch count in an opening window. | Ethan: combo by merges, not time. Waiting never resets it, and spamming launches moves old merges out rather than inflating it. |
| 2026-10-26 | Draw stays 1 / 1.25^i: over doubling values that is a power law, weight ∝ value^−0.32. | Ethan asked for a power law; the geometric weight already is one. |
| 2026-10-26 | Glimmer shows only once the peak is above the pool; gold blobs keep their group colour, warmed, with a gold rim. | At the start the peak (8) is in the pool and half the field would glimmer. Only identical blobs merge, so the group must stay readable. |
| 2026-10-26 | Goo groups fuse identical blobs whose surfaces come within the blend, plus merging and bonded ones; other blobs keep their gap. | Fusing only what can merge keeps the look honest to the rules. |
| 2026-10-27 | Dice supply is staging slots (two by default), any of which may be placed; a placed slot restocks in place (`Rules::slots`). The board fills the screen width (or the height left after a minimum staging band), and staged clusters size to fit their slot in any rotation, never larger than on the board. | Ethan's call: choice instead of a fixed queue, and no next-in-queue preview. |
| 2026-10-31 | The games stay at play.contra-ethos.com; there's no `contra-ethos.com/play/`. | Ethan: the plan meant one or the other, and the subdomain was set up ahead of schedule. |
| 2026-10-31 | Persistent state and the in-game menu land together in Phase 4. | Ethan wants games to survive reloads, with New game always close; a saved game needs that exit. |
| 2026-10-31 | The config panel stays in the published builds for now. | Ethan still tunes on the deployed build; gating it out waits for Phase 5's player UI. This supersedes the 2026-10-22 plan to gate it in Phase 4. |
| 2026-10-31 | Saves are hand-written text, versioned by their first word (`dice1`, `blob1`), not serde. | No new dependency for a few short formats. A save that doesn't parse or fit the rules starts a new game. |
| 2026-10-31 | Blob saves drop merges in progress; their blobs are still touching and merge again on restore. | Keeps the format small, and a half-finished merge is the only thing lost. |
| 2026-10-31 | Dev mode is off by default, remembered per device under one key, so it carries between games. The sandbox has no menu, so its overlay always shows. | Players get a clean game, and Ethan flips it once per device. |
| 2026-10-31 | The contra-ethos games doc is the authority over this file and holds the specs; the old standalone spec docs point to it. | Ethan's call, matching the website's doc. |
| 2026-10-31 | The workflow stays on `main`, and the deploy gates on tests. | PRs aren't needed while Ethan and Claude work closely. |
| 2026-11-01 | A nova takes the last blob of a group, not of the whole field; a toggle switches back. One nova per launch, and it seeds 4 blobs per group in play. | Ethan's opening implies it. In tests, a one-colour seed of 12 chained novas until the peak reached about 2^30. |
| 2026-11-01 | Dice keeps exp(−mass / T) as its one law; the mature draw shifts it to the board's average. | Elegant modelling over a literal power law, on Ethan's principle. The point is fairness on a mature board. |
| 2026-11-01 | Difficulty levers are picked at random by weight, so a future lever only needs a weight. | Ethan's suggestion, and the ratio is tunable. |
| 2026-11-01 | Blob saves move to `blob2`: games in progress on `blob1` start fresh. Dice stays `dice1`, and accepts one slot for the opening. | Blob's new state (groups, difficulty, the script) has no default worth guessing. |
| 2026-11-01 | New groups count as in play from their first launch, entering through `Game::script`. | One path for the opening and for difficulty, and seeds can't introduce a colour before the launcher does. |
| 2026-11-26 | The engine delivers a right-mouse press as `Input::Secondary(pos)`, outside the gesture recognizer; touch has no equivalent. | The falling-sand brush cancels a pending stamp on a right click (Ethan's design doc); other games ignore it. |
| 2026-12-01 | The combined contra-ethos games doc is retired: each game has its own spec doc, the Overview (status, Next, decisions) moves into this file, and the Inbox is replaced by the project chat. The old doc, the standalone specs and the hosted demo are archived. | Ethan's call: the project's coordinator now does the Inbox's job, and one doc per game is easier to find. |
| 2026-12-03 | Palette system: colours have generated Tailwind-style names (`chasm.cyan-78`: hue family plus OKLCH lightness ×100); tags are three scores (lightness, chroma, hue), not a hierarchy; roles are weighted scoring rules, with pins by hand; dice and blobs share one set of piece colours. Chasm is the first palette. | Ethan's calls on the plan doc: names that say how a colour behaves, scores over hierarchies ("hierarchies are scoring but less precise"), and one look across the games. |
| 2026-12-05 | Blob value colours follow palette slices on a wave (dark at 2, light at 64, dark at 2048), blended smoothly; slices are stored in the palette's `.tags` file and shuffled across groups per game. | Ethan chose the wave ("C") and tuned six slices in the gallery's Slices page; slices belong to the palette so a new palette brings its own ramps. |
| 2026-12-03 | Blob groups draw their colours per game from the piece colours, farthest-apart with jitter, saved with the game; blob digits pick light or dark by contrast. | Ethan: blob groups have no order, "variety would be better than a strict order". On Chasm the light pieces made white digits unreadable. |
| 2026-12-06 | Numbers abbreviate from five digits by dropping the remainder (16k, 131k, 1M), with suffixes k, M, B, T and then aa, ab, … zz, aaa, … that never run out (`engine::number`). Blob values are kept as exponents and the score as an exact big integer (num-bigint), so there's no largest value. | Ethan: "don't assume about the highest value a player will ever reach". Before this, values saturated at 2^32, reachable in about a hundred good launches. Letter pairs are the idle-game convention and never run out; named scales (Qa, Qi, …) end at 10^303. |
| 2026-12-06 | The glyph atlas is baked at build time (`crates/engine/build.rs`) from 8× supersampled distance fields, instead of built at startup from a 64 px bitmap. | The 64 px bitmap's pixel steps showed as jagged edges on large digits. Baking makes the finer field free at page load (it was about 10 ms to build before; 8× would be seconds), for about 100 KB more gzipped wasm. |
| 2026-12-07 | Dice Merge has three modes: Packed (5 × 5, no gravity, clusters to 3, the old game), Stacked (4 × 4, gravity up, clusters to 2) and Custom (width, height, gravity, largest cluster and merge threshold, set in the menu and remembered per device). Boards are W × H; `Rules::largest` caps cluster size; each mode keeps its own save and best (Packed keeps the old keys, so existing games and bests carry over). Saves record the board shape, gravity and largest, so a game resumes as it was started. | Ethan's design. Stacked's size matches the old demo's. The menu screen is rebuilt from the old demo's (logo dice, Continue, a card per mode) with Custom de-emphasized, as Ethan asked; it lives in `apps/dice/src/menu.rs`, since Blob Merge keeps the engine's small menu. |
| 2026-12-07 | Blob difficulty is a fixed schedule on the earned record (`Game::level`), replacing the random group/pool levers: growth, grace from 2^12, slip every 4 doublings from 2^19, a new group at 2^24, repeating as eras of `group_at − grace_at` doublings. Saves move to `blob3`; `blob2` saves load with their record as the level. | Ethan's description of the pool (grace, slip, new group); he asked for an algorithm that emulates the periods. Ethan chose repeating eras past 16M (2026-12-07) over cushioning each new group or a steady slip. |
| 2026-12-07 | Dice's falling dice have their own timing (`fall_ms`, `fall_max_ms`, `fall_gravity` in a Gravity group), apart from merge flights (`hop_ms`, `hop_max_ms`); every falling die follows one shared curve, starting at one cell per `fall_ms` and gaining speed at `fall_gravity` cells/s². The menu's logo dice spin as a finger slides across them. | Ethan wanted to tune gravity without touching merge timing; before, one hop setting drove both. A shared curve keeps dice in a line from overlapping, and acceleration is independent of mass, as real gravity is. Defaults match the old feel (acceleration 0). |
| 2026-12-07 | Dice's three heavy-dice caps (rotate, fall, hop) become one ratio, `heavy_ratio` (1.5×): a die moves mass^exponent times slower than a value-1 die, never more than the ratio. Blob ships Ethan's look pass (ramp overlay 0.8, digit outline 0.8 at width 0.045, shadow offset 0.055 × 0.045). | Ethan: fewer knobs where a ratio does the job, and he isn't attached to heavy pieces turning slower than they fall (rotation's cap was about 3.3×). The Blob values are his panel copy. |
| 2026-12-09 | The pool schedule reads the record peak itself, nova seeds' doublings included; Exclude runs after the record updates. Saves move to `blob4`; `blob3` and `blob2` load. | Ethan saw blobs of 64 excluded. Novas fed the peak without raising the earned level, so the pool's floor rose long before 4096. Counting every doubling makes each period start at the peak Ethan named. |
| 2026-12-09 | Nova seeds get varied merge cooldowns (uniform up to 3 s); a cooling blob is in no neighborhood and joins no merge. Saves move to `blob5`; older saves load with no cooldowns. | Ethan saw a 40-seed nova collapse into one giant blob (the whole touching neighborhood merged at once, doubling per extra blob). He chose staggered cooldowns over changing the merge rule. In a probe, 40 seeds of 512/1024 went from 10 merges and a 33M blob to 26 merges topping out at 32k. |
| 2026-12-13 | Shipped Ethan's tuning: 12 nova seeds per group, nova seeds wait up to 1 s, ramp over base 0.5. | Ethan's config tweak after playing the staggered cooldowns. |
| 2026-12-15 | Ordered choices can be a notched slider (`Schema::steps`); unordered ones stay chips (`Schema::choice`). | Ethan asked for a notched slider for stepped choices such as the sand game's Density; chips of long names filled a phone screen. |
| 2026-12-20 | The site's root is an engine app (`apps/home`), the game select screen: "contra-ethos games" top left, the two titles stacked, tap to open. It replaces `web/index.html`; the sandbox and the gallery stay at their URLs, unlinked. | Ethan asked for a simple select screen built in the engine. Everything on it comes from Chasm roles. |
| 2026-12-20 | The select screen's background is a halftone: two dot screens (magenta `danger` at 45°, cyan `accent` at 15°) whose dot area follows a tone field, clear in the top left and heavy in the bottom right, with slow drifting swells. Drawn as instanced circles; every knob in the config panel (shown with the games' Dev mode on). | Ethan asked for a simple but compelling comic-print background in Chasm. |
| 2026-12-20 | Select screen titles get a hover state: with the mouse over one, it eases 0.5 em right and into the `accent` role (gold while pressed). The engine gains `Input::Leave` for when the mouse leaves the window. | Ethan asked for a simple hover state. Only the mouse hovers; touches keep the press look. |
| 2026-12-20 | Dice spawn values follow a power law in mass, P(v) ∝ mass(v)^(−α) with α = 1, for v from 1 up to the board's largest value less a headroom (0). It replaces exp(−mass / T), the mature draw and the fixed highest value. | Ethan: the 20% mature draw spawned values above anything on the board. Capping at the board's top means spawns never outrun it, and at α = 1 each value up to the top brings equal mass on average, so supply climbs with the board on its own. |
| 2026-12-21 | Config panel v3. Order at start: a new build gives Shipped; else a fresh visit with a device default set gives that; else the profile and values as they were left. A build is recognised by the hash in its wasm file name, so a deploy that doesn't change an app doesn't reset it. "Mark to ship" is gone; "Copy values" does the job. | Ethan's list. Shipped after every update so he sees what shipped, not old tweaks; the refinement count goes up even when unsaved, so he knows how often he started tuning. Where "Device default" fits between "always persist" and "always reset" is Claude's reading, to be confirmed. |
| 2026-12-21 | The panel's sliders are our own and answer only on the selected card; on/off and option buttons still take one tap. A drag moves in the smallest 1, 2 or 5 × 10ⁿ that gives about 50 positions; "-" and "+" take the field's own step. | Ethan asked for selecting a card before it sets, logical units and notches. A scroll can't press a button by accident, so only sliders need the extra tap. Wide ranges are kept on purpose, so the slider has to make them usable. |
| 2026-12-24 | Dice defaults from Ethan's play: α 1 → 0.15, headroom 0 → 1, score per mass 10 → 8, board side padding 1 → 0.5 em, staged cluster padding 1 → 0.25 em. | At α = 1 the average spawn stalls near 2 however high the board climbs, so the slider only showed an effect near 0. At 0.15 each value is about 90% as likely as the one below it, and the average climbs with the board's top. |
| 2026-12-24 | Dice's rarity is set as a ratio, P(v) ∝ r^(v−1), shown as "each value is this likely next to the one below" (90%, range 10 to 150%). It replaces α (0.15), and no longer depends on the mass base. | Nearly all of α's useful range sat between 0 and 0.5 on a slider to 4. Past 100%, high values come more often than low ones. |
| 2026-12-24 | Pasted config values are compared with the shipped ones by a command, `--diff`, on each game's native app. | Ethan wants shipping his tuned values to be trivial; the schema already knows every field, so nothing is matched by hand. |
| 2026-12-24 | Dice cluster size is an average (1.85) and a variety (100%) instead of three weights. Full variety gives 41 / 33 / 26, close to the old 40 / 35 / 25. | Ethan asked for a proper slider. Every blend of the variety keeps the average exact. |
| 2026-12-24 | Dice gets experiment controls, all off by default: `uniformity` (clusters all one value), `board_match` (odds blend from the 90% ratio toward each value's share of the board) and `distinct_slots` (staged pieces lead with different values). Pieces staged goes to 12, changes mid-game, and tiles the staging space. | Ethan wants to find out what makes the game hard by playing the extremes: every value on offer, uniform clusters, pulls that mirror the board. |
| 2026-12-25 | The config panel can show charts: a schema declares one (`Schema::chart`), the game fills it in (`Tuner::set_chart`), and it pins like any card. Dice's first is "Pull odds": each value's exact share of the next piece's dice, marked with its share if the board's mix didn't count, and the cluster sizes. | Ethan wanted to see the distribution while tuning. The odds are worked out exactly from the same draw the spawns use, and a test checks them against dealt clusters, so the chart can't drift from the game. |
| 2026-12-27 | Dice defaults from Ethan's play: value ratio 90 → 50%, board match 0 → 35%, average cluster size 1.85 → 1.7, size variety 100 → 74% (sizes 44 / 41 / 14). | Low values stay the common ones, and the board's share of the odds is what lifts pulls as the game climbs. This is the shape Ethan described from the start: mostly low, some suited to the board. |
| 2026-12-27 | Blob's pool shows as one grey blob per value, 1.75 em across, in as few centred rows as fit; the band eases taller when a row is added. Grey is a mix of background and text, not a palette hue. | Ethan wanted the pool shown rather than described, in neutral blobs. Any hue can belong to a group. Eleven values, the pool from 2k to 512k, fit one row on a 360 px phone. |
| 2026-12-27 | Features still being tried ship switched off and are switched on in a built-in "In-dev" profile. | Blob Merge has players now, so what they see changes only when Ethan says so. |
| 2026-12-27 | A freeze frame stops the game's clock in the app, not in `crates/blob`, and holds launches made meanwhile. | It's presentation, so the rules stay the same with it on or off, and rapid-fire launching loses nothing. |
| 2026-12-27 | Each game has a version, x.y.z, starting at 1.0.0: x when Ethan calls a new iteration, y for what players notice as new, z for revisions. It lives in the top line of `apps/<game>/VERSIONS.md`, one line per change, and shows in the menu. | Ethan asked for version numbers with a light touch. Several pull requests are often open at once: two that take the same number both edit the top of the file, so they conflict instead of quietly sharing it, and a test checks the sequence. |
| 2026-12-27 | Blob's playfield (`apps/blob/src/stage.rs`) is split from the app, and the implementation zoo runs one per card. The view isn't a tunable, so no profile or "Copy values" holds it, and each visit starts on Play; the game in progress waits. | Ethan asked for honest loops of the effects in the engine: the same code draws both, and only the starting conditions are staged. |
| 2026-12-27 | The zoo has one section per animation with toggles that edit the config, replacing a card per effect. Off sets a value to 0; on brings back what it was, else the selected profile's value, else In-dev's. A tap starts that section's loop over. | Ethan: disable all, then switch on one effect or several, is the intuitive way to compare, and being the config's own values, profiles work with them. |
| 2026-12-27 | Blob ships part of the flair: freeze frames (0.32 s nova, 0.2 s exclusion), both shakes, 40 droplets for each, the cross-out, shards and the value's name. The nova's flash is off and stays in In-dev with dim, glow, rays, glints and the exclusion's flash. The nova's droplets take the blob's colour instead of gold. Zoo loops are 4.5 s. | Ethan's values from comparing in the zoo. |
| 2026-12-29 | Blurbs show on the selected card only, with one checkbox to show them all; a group's always shows while it's open. The card just tapped keeps its place on screen when the one before it shuts its blurb. | Ethan's call: keep the panel compact, especially vertically, and flexible rather than limited, so a long blurb wraps and stretches its card. |
| 2026-12-31 | The zoo's page (scrolling, sections, toggles, loop) lives in `engine::zoo`; each game supplies its sections and playfield through `Exhibit`. A field can name an off value other than 0 (`Schema::off`), so Dice's scales (survivor beat, new piece start) keep their ids and Ethan's saved profiles still load. | Ethan asked for Blob's design in Dice. One page keeps the two alike, and a third game costs only its sections. |
| 2026-12-31 | A motion's curve is two numbers, its start and end speed × its average (a cubic, `engine::Curve`), rather than a list of named easings or a Bézier's four. Gravity keeps its physics: the added distance goes by time to a power, up to a top speed, and `fall_time` finds the landing by bisection. | Ethan asked for curve controls in one value or a few. Two speeds hold every easing the games had exactly (3 and 0, 0 and 0, and the seeds' overshoot at 4.7 and 0), read as what they do, and off is 1 and 1. |
| 2026-12-31 | A curve is a named shape (linear, ease in, ease out, ease in-out, overshoot) and one strength, drawn on its card, replacing the start and end speeds. A fall is plain constant acceleration up to a top speed. Dice's hop and pop use ease in-out 1.7, within 1.5% of the smoothstep they had; everything else shipped is exact. | Ethan: the start and end speeds made no sense, even with a lot of exposure to curves; the ask was the curve drawn, compact, with simpler parameters. |
| 2026-12-31 | The font renderer's crates build at `opt-level = 3`, and release builds keep no log messages below a warning. | Blob had passed its 1,250,000-byte budget. Optimizing those crates for speed makes them 8 KB smaller, for size 160 KB larger. |
