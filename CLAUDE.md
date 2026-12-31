# CLAUDE.md

This file guides Claude Code when working in this repository. Read it, then `PLAN.md` and the spec for the game you're touching ([Dice Merge spec](https://claude.ai/artifact/QRSnQJdftGLfMRGVJ9PVMS), [Blob Merge spec](https://claude.ai/artifact/S7AQrY5WxxDhFBRrWFtrJh)), before starting any session.

contra-ethos-games is the Rust + WebGPU rebuild of two small merge games, **Dice Merge** and **Blob Merge**. They'll be published on contra-ethos.com. Later they'll share one custom UI, also built in Rust and WebGPU. The falling-sand game, [Phosphor-Sand](https://github.com/Ethan23p/Phosphor-Sand), joins this platform later as a separate effort. It's plain JS + WGSL today and is served at sand.contra-ethos.com. The work happens across many sessions. Each session picks up the next open step in `PLAN.md` and leaves the plan and the specs accurate.

## Sources of truth

1. **The spec docs are the authority.** Each game has one Claude Doc, read and written with the docs connector: the [Dice Merge spec](https://claude.ai/artifact/QRSnQJdftGLfMRGVJ9PVMS) and the [Blob Merge spec](https://claude.ai/artifact/S7AQrY5WxxDhFBRrWFtrJh). They outrank `PLAN.md`. Ethan brings new ideas through the project chat; whoever does the work moves them into the spec or the plan.

   The specs define what the games are. Every change Ethan greenlights goes into the spec in the same turn as the code. If code and spec disagree, the spec wins. If the spec is silent or ambiguous, ask Ethan (the user), then update the spec, not just the code. Each spec ends with open questions; don't settle those in code alone.
2. **`PLAN.md` holds the plan:** current status, Next, the ticked steps, the architecture and the decision log. Where it disagrees with a spec, the spec wins.
3. **The old JS/TS builds are reference for feel, not for rules.**
   - [Blob-Merge-Game](https://github.com/Ethan23p/Blob-Merge-Game) is React + Canvas, with an in-game config list and top bar.
   - [Dice-Merge-Testbed](https://github.com/Ethan23p/Dice-Merge-Testbed) is checked out at `../Dice-Game`. Its newest work (the main menu, game modes, the Tuning panel and the Sonar merge effect) is on the `claude/merge-pulse-train` branch, not on `main`.

   Use them to match timings, easing, colours and the gloopy merge look. Don't port their structure. The specs deliberately diverge from them in places.
4. **Ethan's own spec.** Ethan will keep a project-wide spec in Logseq, covering instructions and expectations. Once it exists, it ranks alongside the game specs.

## Roles

Ethan is the designer and project manager, and owns the specs. Claude is the engineer, and owns the implementation: architecture, code, tooling, the dev environment and how things get verified. Make engineering calls without asking. Bring design questions (feel, rules, look) back to Ethan as concrete options.

## Vocabulary

Code names follow the specs exactly, so a reader can go from a spec row straight to the code that implements it.

| Term | Meaning |
| --- | --- |
| **value** | The one word for a piece's tier or worth. Dice: 1, 2, 3, … Blobs: 1, 2, 4, 8, … Never "power", "rank" or "level". |
| **mass** | Value as the physics sees it. Dice: `mass(v) = b^(v−1)`; scoring and animation weight read it. Blobs: currently uniform, so a high value never gets sluggish. |
| **neighborhood** | A maximal connected set of identical pieces: orthogonal on the dice board; touch or bond on the blob field. |
| **cluster** | Dice only: the 1–3-die polyomino on offer in a staging slot. Once placed it's just dice. |
| **m** | Merge size, in both games. |
| **survivor** | Dice only: the youngest die in a neighborhood. Blob merges converge on the neighborhood's shared centre instead. |

Prefer fewer variables. Add a value-like quantity beyond value and mass only when the spec needs it.

## Architecture rules

- **Game logic has no rendering or platform dependencies.** `crates/dice` and `crates/blob` are plain Rust: state, rules, a fixed-timestep sim. No wgpu, no winit, no web-sys. They compile and test natively with `cargo test`.
- **Presentation reads logic and never changes rules.** The app crates turn game state and events into animation and draw calls. Animation code never branches on *why* something moved.
- **Determinism:** every bit of randomness comes from a seeded RNG owned by the game state, and the blob physics steps at a fixed dt. With the same seed and the same inputs you get the same game, which is what makes tests and replays possible.
- **The config is the one source of truth for tunables.** Every constant a spec calls tunable lives in one typed config per game, which the config panel and the shaders both read. The code's `Default` is the shipped values; the panel adds named profiles on top. Slider ranges go past what seems reasonable and stop just short of where the game would technically break: overly conservative limits are frustrating when tuning. A feature still being tried ships switched off, and the built-in "In-dev" profile (`Config::in_dev` in Blob) switches it on. Expose more controls rather than fewer; guard real breakage (an endless spring, say) in the code, not by narrowing the range.
- **A timed motion takes an `engine::Curve`** from the config (a familiar shape and one strength, 1 to 8), declared with `Schema::curve`, which draws it on its card, never a hard-coded easing. A motion that isn't an easing, such as a fall, can draw itself on a field's card with `Schema::plot`.
- **Every effect has a toggle in its game's implementation zoo** (`apps/<game>/src/zoo/exhibits.rs`, a view in the config panel; the page itself is `engine::zoo`). The zoo has one section per animation, each playing exactly the panel's current values, with the panel's own cards under it (`engine::page`), each with a switch (`Tuner::switch`); they are the config's own fields, so profiles hold them. A new effect brings a config field where 0 or false is off (or name another value with `Schema::off`, as for a scale of 1), listed in its animation's `toggles`; a new animation brings a section. A test fails if In-dev switches on something without a toggle. In Dice, what a toggle turns on for an effect that ships off is in `Config::spare`, and a test fails if a toggle doesn't change what its section draws.
- **Tests are named after spec policies:** `threshold_*`, `survivor_*`, `yield_*`, … When a policy changes in the spec, its tests change in the same commit.

- **We own the primitives.** Everything on screen, including UI, text and animation, is drawn by our own renderer from shapes, shaders and springs. There's no DOM, no CSS and no layout engine to negotiate with. The HTML page is only a canvas and a loader. The config panel (egui) is the one exception, and it's a scaffold.
- **Anchor, then size relatively.** As in game UI, place each element by an anchor point of the viewport (`engine::Anchor`, via `frame.screen()`) plus an offset, and size it in ems (one em is 16 logical px, the height of body text) or viewport units (`vw`, `vh`, `vmin`), never raw pixels. Text is sized in ems so it stays readable on any screen. A game's play area is a world fitted into the space the HUD leaves (`View::fit_area`); things that belong to the play area (dice, the board) stay in world units.
- **WebGPU only.** No WebGL fallback; a browser without WebGPU gets a short message.

The workspace layout and the reasoning behind it are in `PLAN.md` (Architecture).

## Working with Ethan

- Ethan plays on a phone. Judge feel on a touch screen and under rapid input (spamming launches is a real strategy), not just on desktop.
- Show, don't just tell. After a visual change, capture screenshots or a short recording and send them.
- Ethan likes being offered two or three concrete design options with a recommendation, and dislikes skepticism without a reason behind it.
- The environment is Windows with PowerShell 7 and Git Bash. Commit and push (which deploys) when the changes are ones Ethan explicitly asked for and we're in close communication; never ship anything he isn't aware of without asking.

## Session protocol

1. Read `PLAN.md` and find the first open item under Next.
2. Re-read the spec sections that step touches.
3. Work in small, verified increments: tests for logic, screenshots for visuals.
4. Before ending: tick finished steps in `PLAN.md`, add any decision to the decision log with its date and reason, and note what the next session should do first.

## Versions

Dice Merge and Blob Merge each have a version, x.y.z, shown at the bottom of their menu. The top line of `apps/<game>/VERSIONS.md` is the only place it's stated (the crates' `Cargo.toml` versions mean nothing).
- **x**, a major iteration: only when Ethan says so.
- **y**, a new version: something a player would notice as new, such as a feature, a mode or a changed rule.
- **z**, a revision: everything else that changes the game, such as fixes, tuning, polish, and dev tools or features that ship switched off.
- One line per pull request and game, at the top: `- 1.2.0 (date): what changed`, in a player's words. A change to the engine or a palette gets a line in each game it changes. Docs, tests and refactors get none.
- Pull requests run in parallel, so pick the number last, just before merging: merge `main` in, then add your line. If the file conflicts, another change got there first: keep both lines, and renumber yours to follow. A test fails on a repeated or skipped number, and the deploy runs the tests; a merged line keeps its number.

## Commands

Run these from the repo root unless noted. The toolchain is Rust stable plus the `wasm32-unknown-unknown` target and Trunk (`cargo install --locked trunk`). Trunk fetches a matching `wasm-bindgen` by itself.

- Tests: `cargo test --workspace`. Lint: `cargo clippy --workspace --all-targets`. Format: `cargo fmt --all` (120 columns, from `rustfmt.toml`).
- Native window: `cargo run -p sandbox`, `cargo run -p dice-app` for Dice Merge, `cargo run -p blob-app` for Blob Merge, `cargo run -p palette-app` for the palette gallery, or `cargo run -p home` for the game select screen (the site's root; `-- --snapshot <file.png>` renders it at phone size, two frames 4 s apart; `--size 1280x720` for desktop).
- Headless snapshot: `cargo run -p sandbox -- --snapshot <file.png>` renders a strip of frames at fixed times. Look at it after any visual change. Dice: `cargo run -p dice-app -- --snapshot <file.png>` plays a scripted two-step cascade; `--snapshot-drag` shows the drop preview; `--snapshot-zoo <file.png>` shows the implementation zoo (`--size`, `--at` as for Blob's; 390x9000 fits the whole page, with the cards drawn by `headless::snapshot_overlay`); `--snapshot-modes <dir>` writes the menu (folded and with Custom open) and a game in each mode; add `--set <file>` to give those games values in the "Copy values" format. Blob: `cargo run -p blob-app -- --snapshot <file.png>` shows a seeded field taking launches, the last one in flight; `--snapshot-goo` is a close-up of a bonded trio merging, a tethered pair and a glimmering peak. `--snapshot-flair <file.png>` writes the In-dev profile's nova and exclusion, each from its freeze frame on. `--snapshot-pool` shows the pool's blobs at five stages of a game, one file each (`--size 1280x720` for desktop). `--snapshot-digits` is a big close-up of digits on blobs, light and dark, through the first abbreviated values, to check text edges and the shadow. `--snapshot-menu` shows the open menu. `--snapshot-zoo <file.png>` shows the implementation zoo, at each `--at 1.2,5` time side by side (a tall `--size 390x9000` fits the whole page).
- Palettes: every colour comes from `palettes/` through a role (`engine::palette`, `theme.color(role::TEXT)`). After changing a `.hex`, a `.tags` file or `palettes/roles`, run `cargo run -p engine --example palette-report` to rewrite `palettes/<name>.md`; a test fails while it's stale. Read that report to work with a palette as numbers. `cargo run -p palette-app -- --snapshot <file.png>` renders the gallery; add `--slices` for its Slices page (the spec box with draggable slices, `engine::palette::spectrum`).
- Web dev server: `trunk serve` from `apps/<app>/`. The sandbox serves at http://127.0.0.1:8765, dice at :8766, blob at :8767 the palette gallery at :8768 and the game select screen at :8769; port 8080 belongs to Steam on this machine. Trunk must run from the app's folder, because it can't find the crate from the repo root. Each app's `Trunk.toml` watches `../../crates` too, so engine edits rebuild.
- Config panel: the translucent sliders button in the bottom right corner (long press moves it and the panel to the left side), or F1 / backquote. A game exposes tunables by implementing `engine::Tunable` on its config struct (its `Default` is the shipped values) and returning its `Tuner` from `App::config`; `App::config_actions` adds buttons such as "New game" beside the palette's. The panel (`engine/src/panel.rs`) is one column, a third of the width (all of it on a phone): cards on top, and in the bottom fifth the global section with the palette, the profiles and the button. It takes the touches that land on it and leaves the rest to the game, which keeps running. Tapping a card selects it, and only the selected card's slider answers, so scrolling can't change a value. Drags snap to round units derived from the field's range and step, "-" and "+" take the step itself, ranges with up to 25 steps get notches, and ranges spanning a factor of 100 are logarithmic (`engine/src/slider.rs`); on the web, tapping the selected card's value types one. The bracketed profile value, too, can be tapped only on the selected card. An app with more than one view names them with `Schema::views`; a card at the top switches, and `Tuner::view` says which. Pinned fields show in a widget as the same cards while the panel is shut. Editing a built-in profile starts "refinements N", kept only if saved. The selected profile and current values persist in localStorage, but a new build of the app always starts from Shipped (rules in `engine/src/tune.rs`). "Copy values" copies `id = value` lines. A field, chart or group gets a blurb by chaining `.about("...")` right after it in the schema, and a built-in profile through `Tunable::about_profile`; a field's shows on the selected card, or on all with "All blurbs" ticked (the checkbox appears only where some field has a blurb). A built-in profile covers every group unless `Tunable::profile_groups` names some; loading it then leaves the other groups alone. A chart card is declared with `Schema::chart` and filled in with `Tuner::set_chart` (Dice's "Pull odds"); `cargo run -p dice-app -- --snapshot-panel <file.png>` renders the panel, and the chart pinned beside it in `<file>-pinned.png` (`SCROLL=760` in the environment brings the Spawn group into view).
- Shipping values Ethan pastes: save them to a file and run `cargo run -q -p dice-app -- --diff <file>` (also `blob-app` and `sandbox`; no file reads stdin). It lists what differs from the shipped values, plus unknown ids, values out of range and ids the paste lacks. Put the changes in the config's `Default` (for Dice's rules, `Rules::default` in `crates/dice`), then run it again: it should say 0 changed.
- Web release build: `trunk build --release` from `apps/<app>/`, written to that app's `dist/`. The phase-1 sandbox is about 2.7 MB of wasm (1.1 MB gzipped), mostly egui; phase 0 without egui was 295 KB.
- Site build: `bash web/build.sh` builds every app into `target/site/`, which is exactly what Pages serves. Add each new app to the `apps` list there. The root page is the `home` app, the game select screen; add a game to its `GAMES` list.
- Deploy: every push to `main` runs `.github/workflows/pages.yml` (tests, then the site build, then GitHub Pages), taking about 5 minutes. The site is https://play.contra-ethos.com, with each app at `/<app>/`. This is also how Ethan tries builds on his phone. DNS is a Cloudflare CNAME, `play` → `ethan23p.github.io`, set to DNS only.

Gotchas:
- The glyph atlas is baked at build time by `crates/engine/build.rs` from `src/atlas.rs`; change text quality there, not in `text.rs`. Numbers on pieces go through `engine::number::abbreviate`.
- wgpu 30 differs from most examples online. `get_current_texture()` returns a `CurrentSurfaceTexture` enum, presenting is `queue.present(frame)`, pipeline layouts and vertex buffers take `Option`s, and the field is `multiview_mask`. When unsure, read the source in `~/.cargo/registry/src/*/wgpu-30.*`.
- Git Bash rewrites arguments that look like absolute paths, such as `/sandbox/`, into Windows paths. `web/build.sh` sets `MSYS_NO_PATHCONV=1` for Trunk, and keeps `--dist` relative for the same reason.
- epaint panics in debug builds if a `TexturesDelta` is dropped without `clear()`; the runner clears it after applying.
- In the in-app browser, screenshots after a click on the canvas can come back zoomed on the focused canvas. It's the screenshot tool, not the render; check with `getBoundingClientRect` before chasing it.
- Surfaces use a non-sRGB format on purpose, so colours are authored and blended in sRGB the same way on desktop and on the web.
