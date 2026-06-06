# Status / resume notes

Living handoff doc — where the build is and how to pick it up on another
machine. Last updated **2026-06-06**. (Specs 0001–0007 hold the decisions;
this file holds the current state of the code.)

## Where we are

- **M0 — engine skeleton: ✅ done.** ECS node store (`bevy_ecs`), spring
  animation core + enter/present/exit lifecycle, render graph over the
  compositor.
- **M1 — text + reconciler: 🚧 in progress.**
  - ✅ Text rendering (parley → vello) — `crates/engine/src/text.rs`.
  - ✅ Animated typewriter labels + in-place re-type — `Label` in
    `crates/engine/src/stage.rs`.
  - ✅ Reactive reconciler — `Stage::reconcile` diffs a keyed `view::Item`
    list onto retained nodes (enter/exit/move/in-place), verified by unit
    tests in `crates/engine`.
  - ⛔ Not yet: nested `View`/`Element` tree (reconciler is a **flat keyed
    list**), taffy layout (a built-in centered vertical-stack layouter stands
    in), broader widget catalog (gauges/charts), `crates/widgets` crate.

## How to build / run / test

Rust toolchain must be on PATH. On the dev machine used so far, rustup lives
at `~/.cargo/bin` but is **not** on the default non-login shell PATH, so:

```bash
export PATH="$HOME/.cargo/bin:$PATH"     # if cargo isn't already found
cd <repo>
cargo build                 # builds engine + shell
cargo test -p dash-engine   # 4 tests: animation settle/retarget, reconciler diff
cargo run -p dash-shell     # launches the app (binary name: `dash`)
```

- The app opens **borderless fullscreen**. **Esc** (or window close) quits —
  it never traps you.
- Gallery keys: **Enter** = add a feed item, **Backspace** = remove the top
  item, **Space** = rotate + recolor. Every change animates through the
  reconciler.
- Toolchain at last build: cargo/rustc **1.95.0**, aarch64-apple-darwin.
- Headless visual check (macOS): run the app, then `screencapture -x out.png`
  in another shell (needs Screen Recording permission). Synthetic keystrokes
  via `osascript` are blocked without Accessibility permission — that's why
  reconciler dynamics are covered by unit tests instead.

## Code map

```
crates/engine/
  src/animation.rs   Animated<T> spring values (Animatable for f32/Vec2/Vec4) + tests
  src/stage.rs       bevy_ecs node store; components (Position/Size/Scale/Tint/
                     Corner/Lifecycle/Label); tick (anim + lifecycle + reveal);
                     Stage::reconcile (the keyed diff); render_boxes/render_labels;
                     reconciler tests
  src/text.rs        TextSystem (parley) + draw() glyph emission (typewriter limit)
  src/view.rs        Item { key, label, color } — the declarative list element
  src/render.rs      Renderer: wgpu + vello + composite pass; owns TextSystem;
                     build_scene (boxes) + draw_labels (text)
  src/shaders/composite.wgsl   animated background + UI composite (effects hook)
  src/lib.rs         re-exports; `pub use glam`
crates/shell/
  src/main.rs        event loop entry
  src/app.rs         winit ApplicationHandler; the M1 gallery (title + reconciled feed)
specs/               0001–0007 decisions; this STATUS.md; README.md index
```

## Dependency / version notes (important)

- Versions are pinned through **vello 0.9** → wgpu **29**, kurbo 0.13,
  peniko **0.6**, skrifa **0.42**. We consume wgpu/kurbo/peniko via
  `vello::…` re-exports so they can't drift.
- **parley 0.10** shares peniko 0.6 + skrifa 0.42 with vello (deduplicated),
  which is why `scene.draw_glyphs(run.font())` typechecks — keep them aligned
  on any upgrade.
- bevy_ecs **0.18**, glam **0.33** (re-exported from engine as
  `dash_engine::glam` so the shell/widgets share one version).
- wgpu 29 has several descriptor changes already absorbed in `render.rs`
  (e.g. `Instance::new` by value, `immediate_size`, `multiview_mask`,
  `CurrentSurfaceTexture` enum, `experimental_features`). If you bump vello,
  expect to re-check those.

## Known shortcuts / risks to revisit

- **Reconciler is flat**, not a nested Element tree — so widgets can't yet
  compose into independently-reconciling subtrees. This is the next real
  architectural step and where the View↔ECS bridge (spec 0006) gets fully
  exercised.
- **Layout is a built-in vertical stack**, not taffy yet (spec 0004/0006 call
  for taffy).
- **Continuous redraw**: `Stage::is_animating()` exists but we still redraw
  every frame because the procedural background animates. Settle-gated idle
  (`ControlFlow::Wait`) is wired-but-not-enabled in `app.rs::about_to_wait`.
- Label alpha is tied to its box's fade via `Lifecycle::rest_alpha`; nodes are
  flat (no hierarchy/parenting yet).
- Color is composited as Rgba8Unorm (UI) over an sRGB swapchain — fine for
  now, revisit for color correctness.

## Next steps (pick up here)

1. Make the reconciler **hierarchical**: nested `Element` tree + parent/child
   in the Stage (the View↔ECS bridge).
2. Bring in **taffy** for real layout (flex/grid) feeding animated targets.
3. Split out **`crates/widgets`** with Card / List / Gauge / Chart as Views.
4. Then continue the 0004 roadmap: M2 keyboard + window manager.
```
