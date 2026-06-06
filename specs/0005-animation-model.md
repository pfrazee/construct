# 0005 — Animation model

- **Status:** accepted
- **Date:** 2026-06-06
- **Deciders:** Paul

## Context

Dash's defining rule ([0001](0001-vision-and-goals.md),
[0004](0004-rendering-engine-architecture.md)): **every state change
animates** — window/widget reposition, resize, appear, close; text via
typewriter and in-place transitions; any visual built via animated steps.
This spec defines the animation system that makes that universal and cheap,
so widget authors get animation by default rather than wiring it per case.

## Decision

### Animated values

The primitive is the **animated value**: a property that stores `current`,
`target`, and motion state, and is advanced toward `target` each frame by
`dt`. Widgets and layout set *targets*; rendering reads *current*. Setting a
target never snaps — it animates, by construction.

Two motion kinds:

- **Spring (default).** Physics spring (stiffness, damping, mass) with
  velocity carried across retargets. Chosen as the default because Dash's
  values retarget constantly (live metrics, reflow, focus changes) and
  springs absorb mid-flight target changes without restarting — fixed-
  duration tweens visibly stutter when retargeted.
- **Tween.** Duration + easing curve, for scripted/choreographed motion
  where exact timing matters (typewriter cadence, build-in sequences).

Animatable property types: scalars, 2D/3D vectors (transform: position,
scale, rotation, **depth/z** for 2.5D), colors (interpolated in a perceptual
space), and normalized progress `0..1` (reveals, clips, content effects).

A value is **settled** when it is at target with ~zero velocity; settledness
drives the scheduler (below).

### Node lifecycle (enter / present / exit)

Every node has a lifecycle phase: `entering → present → exiting`.

- **Enter:** on creation the node plays an enter animation (e.g. fade+rise,
  scale-in, or a build-in sequence) from an initial to its present state.
- **Present:** steady state; property targets track layout/data.
- **Exit:** on removal the node is **not** immediately freed — it is marked
  `exiting`, plays its exit animation, and is culled only when that
  completes. This is what makes "closing" animate.

Enter/exit presets are themeable and overridable per widget.

### Choreography

Beyond single values, the engine provides:

- **Timelines / sequences** — ordered, possibly overlapping steps with
  delays; the basis for "visual constructed via animated steps".
- **Staggering** — apply a per-index delay across a node's children, so
  lists/feeds cascade in instead of appearing at once.
- **Groups** — fire/await sets of animations together.

Choreography schedules *targets* over time on the same animated values; it
does not bypass the value layer.

### Animated text

Text is a first-class animation case, built on parley glyph layout
([0004](0004-rendering-engine-architecture.md)) with per-glyph animated
values:

- **Typewriter reveal** — glyphs reveal over time (tween cadence); used for
  initial appearance of text content (agent/chat output, etc.).
- **In-place change** — when text content changes but the node persists,
  transition old → new with an effect rather than a hard swap:
  - cross-fade (default),
  - scramble/decode (cycle random glyphs settling to target),
  - digit-roll (for numeric/metric values),
  - per-glyph diff (only changed glyphs animate when alignment allows).
- Streaming text (agent tokens) feeds the typewriter incrementally.

### Frame scheduler

To keep an all-day desktop power-friendly:

- The scheduler tracks whether **any** animated value is unsettled, any
  lifecycle animation is in flight, or any timeline is pending.
- While animating: request continuous redraw (replaces the unconditional
  `ControlFlow::Poll` of [0003](0003-rendering-architecture.md)).
- When everything settles: drop to event-driven (`Wait`); the next input or
  data update wakes it.
- Streaming sources keep it awake while they stream.

### Determinism & timing

- Animation advances by real elapsed `dt` (`std::time::Instant`), clamped to
  a max step to survive stalls (no huge jumps after a hitch).
- Reduced-motion: a global setting can shorten/disable animations
  (accessibility + a "calm" mode); widgets read presets, so this is central.

## Rationale

- The animated-value-with-target indirection is what lets *every* property
  animate without each widget hand-coding transitions — it is the mechanism
  behind the [0001](0001-vision-and-goals.md) rule.
- Springs-by-default specifically address constantly-retargeting data, the
  common case here; tweens remain for when timing must be exact.
- Deferring node destruction until exit completes is the only clean way to
  animate removal in a retained tree
  ([0004](0004-rendering-engine-architecture.md)).
- A settle-aware scheduler avoids the cost of "always animating everything"
  on a persistent desktop.

## Consequences

- Reconciliation ([0006](0006-widget-framework-and-reconciler.md)) must route
  enter/exit through the lifecycle and set targets (not values) on update.
- Hit-testing/layout for `exiting` nodes needs a policy (typically excluded
  from focus/layout while animating out).
- Per-glyph animation has a cost ceiling for very large text; long bodies may
  reveal by block/line rather than glyph.
- Color interpolation needs a chosen perceptual space (revisit when the
  theming spec lands).
