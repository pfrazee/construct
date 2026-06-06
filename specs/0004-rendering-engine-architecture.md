# 0004 — Rendering engine architecture

- **Status:** accepted
- **Date:** 2026-06-06
- **Deciders:** Paul

## Context

Dash ([0001](0001-vision-and-goals.md)) needs a rendering engine that hosts a
windowing + widget system for rich, frequently-changing content (otel
metrics/alerts, k8s topology, social notifications, content feeds, AI agent
and chat conversations, eventually terminals). It must render text, media,
built-in 3D, and complex (non-rectangular) visuals; be easy to extend with
new widgets and window types; and be driven entirely by the keyboard.

The hard constraint, stated by Paul: **every state change animates.** Window
and widget reposition/resize/appear/close all animate; text appears via a
typewriter effect and changes in place with an effect; any visual is
constructed via animated steps.

This spec defines the *elements* of the engine and how they fit together.
Subsystems get their own specs: animation [0005](0005-animation-model.md),
widget framework + reconciler [0006](0006-widget-framework-and-reconciler.md),
window manager + keyboard [0007](0007-window-manager-and-keyboard.md). It
builds on the compositor seed in [0003](0003-rendering-architecture.md) and the
stack in [0002](0002-technology-stack.md).

## Decision

### The architectural consequence of "everything animates"

Universal animation dictates the core shape:

- **Retained, not immediate-mode.** Animations have per-element state
  (current value, target, velocity) that must persist across frames, which
  requires stable element identity. Immediate-mode UI is therefore ruled out.
- **Target vs current separation.** Layout and data produce *target* state;
  an animation layer holds *current* state and continuously interpolates
  toward the target. Rendering always draws *current*.
- **Identity-preserving updates.** Updating the UI must reconcile against the
  existing tree by stable key, so a changed item animates rather than being
  destroyed and recreated.

### The elements (engine layers, bottom to top)

1. **Node tree** — the retained scene graph. Windows → widgets →
   sub-widgets, each a node with a **stable key** and parent/child links.
   Backed by ECS entities + components (per [0002](0002-technology-stack.md));
   see [0006](0006-widget-framework-and-reconciler.md).

2. **Animation core** — every animatable property is an *animated value*
   (spring by default, tween for scripted motion) with current+target.
   Node lifecycle `entering → present → exiting` (exiting nodes live until
   their exit animation completes). Choreography (timelines, staggering) and
   a frame **scheduler** that animates only while needed. Full design in
   [0005](0005-animation-model.md).

3. **Layout** — `taffy` (flex/grid) computes layout *targets* from
   constraints; animated values interpolate toward them, so reflow/resize
   animate for free.

4. **Render graph / compositor** — extends [0003](0003-rendering-architecture.md).
   Composites multiple **layer types** with 2.5D depth + global effects:
   - **Vector layer** (vello): most widgets — arbitrary vector paths, fills,
     gradients, clips, and text. Covers "complex visuals, not just squares".
   - **3D passes** (wgpu): built-in models/graphics (e.g. k8s topology).
   - **Media textures**: decoded images/video sampled into widgets.
   - **Custom widget draws**: a widget may emit its own wgpu draw / shader
     into a layer for bespoke visuals.
   Each node declares which backend(s) it emits into; the compositor orders
   and blends them by depth and applies global effects.

5. **Text engine** — `parley` (shape/layout) → vello (draw), with an
   **animated-text** primitive: typewriter reveal and in-place transitions
   (cross-fade / scramble / digit-roll) via per-glyph animated values
   ([0005](0005-animation-model.md)).

6. **Media subsystem** — image and video decode → GPU textures, with texture
   lifetime/atlas management. (Detailed in a future spec when built.)

7. **3D subsystem** — model loading (glTF) + a 3D render pass composited into
   the 2.5D scene. (Detailed in a future spec when built.)

8. **Widget framework** — a `Widget`/`View` abstraction above the node layer;
   widgets are described declaratively and updated through a **reactive
   reconciler** that diffs by key and drives enter/exit/move animations
   automatically. Plus a widget catalog and theming. Full design in
   [0006](0006-widget-framework-and-reconciler.md).

9. **Keyboard input + window manager** — focus system, command routing
   (focused widget → parent → window → global), leader-key/command-palette,
   directional focus nav, and hint-mode jumping; the WM uses a **hybrid
   zoned + spatial-depth** model (workspaces; windows snap into animated
   tiling zones on a 2.5D plane with depth/parallax; focus raises). Full
   design in [0007](0007-window-manager-and-keyboard.md).

10. **Data sources** — async producers (otel, k8s, social, chat, AI agents,
    terminal PTYs) that push updates into application state, which the
    reconciler turns into animated UI changes. (`tokio` on worker threads.)

11. **Demo gallery** — a kitchen-sink app exercising every widget and every
    animation; the primary progress-check harness.

### Per-frame data flow

```
winit events ─▶ input/command routing ─▶ app + widget state
data sources ─▶ (async) ───────────────▶ app state
                                            │
                      reactive view(state)  ▼
                 reconcile vs retained node tree
                   (create / remove / update; set targets; enter/exit)
                                            │
                          layout (taffy) ─▶ transform/size *targets*
                                            │
                       animation tick (dt) ─▶ advance *current* toward target
                                            │
              render graph: per-layer draws ─▶ compositor (depth + effects)
                                            │
                  scheduler: animating? ──▶ request next frame : wait for events
```

### Crate layout (target)

Grow the workspace ([0003](0003-rendering-architecture.md)) into:

```
crates/
  engine/    # node tree, animation, layout, render graph, text, input core,
             # reconciler — the framework, no app/widget specifics
  widgets/   # the widget catalog built on engine
  shell/     # binary `dash`: winit glue, window manager, workspaces,
             # data sources, and the demo gallery (initially a run mode)
```

Media/3D may become their own crates under `engine/` as they grow.

## Rationale

- Retained + reconciler is the only model consistent with "everything
  animates" while still supporting rapidly-changing data sources — the
  reconciler keeps identity stable so updates interpolate instead of popping.
- Spring-based animation (see [0005](0005-animation-model.md)) handles
  constantly-retargeting values (live metrics) gracefully, which fixed
  tweens do not.
- A layered render graph (vector + 3D + media + custom) is required because
  the content types genuinely differ; forcing everything through one
  rasterizer would block 3D topology and video.
- The hybrid WM ([0007](0007-window-manager-and-keyboard.md)) keeps
  keyboard-driven efficiency (zones, focus-nav) while delivering the 2.5D
  spatial character of [0001](0001-vision-and-goals.md).

## Consequences

- Significant framework to build before app features; mitigated by the
  demo-gallery-first approach and the roadmap below.
- The reconciler + animation + ECS interplay is the riskiest integration
  point and is specced separately ([0005](0005-animation-model.md),
  [0006](0006-widget-framework-and-reconciler.md)).
- All content types are in scope for the first widget suite (Paul selected
  core+text+vector, images, 3D/topology, and video+terminal). They are
  **sequenced by dependency**, not dropped — see roadmap.

## Roadmap (first widget suite + demo)

Everything below targets the demo gallery as the running checkpoint.

- **M0 — Engine skeleton.** ✅ *Implemented 2026-06-06.* Node store + ECS
  (`bevy_ecs`), spring animation core + enter/present/exit lifecycle, render
  graph over the [0003](0003-rendering-architecture.md) compositor. Gallery
  (`crates/shell`) shows boxes that stagger in and can move/resize/recolor
  (Space), spawn (Enter), and animate out (Backspace). New crate split:
  `crates/engine` (animation/stage/render) + `crates/shell` (gallery).
  **Deferred to later milestones:** taffy layout (boxes are positioned
  manually for now — "layout-as-target" not yet wired); hierarchy (nodes are
  flat); settle-gated idle (`Stage::is_animating()` exists but redraw is still
  continuous because the procedural background animates every frame).
- **M1 — Text + vector widgets.** 🚧 *In progress.* Landed 2026-06-06:
  parley→vello **text rendering** (`engine::text`), **animated typewriter**
  labels with in-place re-type on change (spec 0005), and the **reactive
  reconciler** — `Stage::reconcile` diffs a keyed `view::Item` list onto the
  retained nodes so adds animate in, removals animate out (deferred despawn),
  survivors slide to new slots, and changed text re-types in place. Verified
  by unit tests (`crates/engine`: keyed add/keep/remove, deferred despawn,
  survivor relayout; spring settle + retarget). Gallery now drives a reconciled
  feed (enter: add, backspace: remove, space: shuffle).
  **Still to do in M1:** the full nested `View`/`Element` tree (current
  reconciler is a flat keyed list, not hierarchical); taffy layout (a built-in
  centered vertical-stack layouter stands in); the broader widget catalog
  (cards/lists exist as the reconciled item; gauges + line/bar charts pending);
  a `crates/widgets` crate.
- **M2 — Keyboard + WM.** Focus, command palette/leader, hint-mode; hybrid
  zoned+spatial workspaces with animated arrangement.
- **M3 — Images.** Decode → texture; avatars and feed media.
- **M4 — 3D / topology.** 3D pass + glTF; k8s topology widget.
- **M5 — Video + terminal.** Video decode pipeline; PTY terminal emulator.

Each milestone updates the demo gallery and may add follow-up specs.
