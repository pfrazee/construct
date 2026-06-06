# 0006 — Widget framework & reconciler

- **Status:** accepted
- **Date:** 2026-06-06
- **Deciders:** Paul

## Context

Dash will *frequently* add new widgets and window types and customize windows
per task/data source ([0001](0001-vision-and-goals.md)). The framework must
make authoring a widget cheap, compose widgets into trees, and bind them to
rapidly-changing data — all while preserving the universal-animation rule
([0005](0005-animation-model.md)). Paul chose a **reactive reconciler** model.
This spec defines the widget abstraction, the retained node tree it targets,
and the reconciliation that connects them.

## Decision

### Retained node tree over ECS

The persistent UI is a tree of **nodes** with stable keys and parent/child
links ([0004](0004-rendering-engine-architecture.md)). Nodes are **ECS
entities** (`bevy_ecs`, per [0002](0002-technology-stack.md)); aspects are
**components**:

- `Transform` (position, scale, rotation, depth) — animated values
- `Bounds` / layout box (taffy output as targets)
- `Style` / theme refs
- `Opacity`, `Clip`, content components (`Text`, `Image`, `Mesh`, `Custom`)
- `Lifecycle` (entering/present/exiting)
- `Focusable`, `Keymap`
- `Parent` / `Children` relations

**Systems** run the pipeline each frame: reconcile → layout → animation tick
→ emit draws ([0004](0004-rendering-engine-architecture.md) data flow). ECS
is the *engine* substrate; widgets (below) are the authoring layer on top —
authors rarely touch entities directly.

### The View abstraction (declarative)

A widget is authored as a **View**: given its props/state, it returns a
declarative description of its subtree each update. Sketch:

```rust
fn view(state) -> impl View {
    Window::new("alerts").children(
        state.alerts.iter().map(|a| AlertCard::new(a.id, a))
    )
}
```

- Views are cheap, allocation-light descriptions — **not** the retained
  nodes. They are produced on demand and diffed away.
- Each child carries a **key** (here `a.id`); keys are how identity is
  preserved across updates.
- Views compose: a View may embed other Views, building arbitrarily complex
  widgets from smaller ones.
- A View also declares its **animatable props** (targets), **keymap**, and
  optional **enter/exit** presets ([0005](0005-animation-model.md)).

### Reconciler

Each update, the reconciler diffs the new View tree against the retained node
tree, **matched by key within a parent**:

- **Added** key → create node, run **enter** lifecycle.
- **Removed** key → mark node `exiting`, run **exit**; cull on completion
  (node is not destroyed immediately) ([0005](0005-animation-model.md)).
- **Persisted** key → update the node: set property **targets** (never snap),
  push new content to animated-text, recurse into children.
- **Reordered** keys → update layout targets; positions animate to new slots.

The invariant: **updates set targets and reconcile by key**, so visual change
is always interpolated, never popped. This is the mechanism that makes
"everything animates" automatic for widget authors.

### Local widget state & effects

- Persisted nodes retain **local state** across updates (e.g. scroll offset,
  expanded/collapsed, input cursor) keyed to the node, not the View.
- Views may declare **effects** tied to mount/unmount/data-change for
  starting/stopping subscriptions to data sources
  ([0004](0004-rendering-engine-architecture.md)).

### Data binding

Application/data-source state ([0004](0004-rendering-engine-architecture.md))
is the input to `view(state)`. When a source pushes (new metric, feed item,
agent token), state updates and the affected View re-renders; the reconciler
turns the diff into animated node changes. Streaming text routes into the
typewriter ([0005](0005-animation-model.md)).

### Widget catalog & theming

- A **catalog** crate (`crates/widgets`,
  [0004](0004-rendering-engine-architecture.md)) ships the standard set:
  Window, Card, List/Feed, Gauge, Chart (line/bar), Text, plus content
  widgets (Image, Model, Video, Terminal) as their subsystems land.
- **Theming** is centralized (color tokens, spacing, enter/exit presets,
  motion config) so reduced-motion and visual language are global knobs, not
  per-widget.
- New widgets are added by writing a View + its keymap + optional custom draw
  — the intended common task.

## Rationale

- A reactive View/reconciler makes data-source-driven UIs (feeds, metrics)
  and animation-correctness nearly free: authors describe *what*, the
  reconciler handles enter/exit/move ([0005](0005-animation-model.md)).
- Keying by identity is the precondition for interpolated updates; without it
  changing data would destroy/recreate nodes and break animation.
- ECS underneath gives data-oriented performance for many dynamic nodes
  (large feeds, topology) and matches [0002](0002-technology-stack.md);
  keeping it under the View layer avoids ECS awkwardness leaking into widget
  authoring.
- This is the same family as Linebender's Xilem (views + reconcile on
  vello/wgpu) — useful prior art — but built in-house for the animation-first
  and maximal-control goals ([0001](0001-vision-and-goals.md),
  [0002](0002-technology-stack.md)) rather than adopted, so the reconciler
  drives our animation lifecycle directly.

## Consequences

- The reconciler must integrate tightly with the animation lifecycle
  ([0005](0005-animation-model.md)): this is the project's riskiest
  integration and should be prototyped early (roadmap M0–M1 in
  [0004](0004-rendering-engine-architecture.md)).
- Need clear rules for key stability; unstable/duplicate keys cause
  spurious enter/exit churn. Authoring guidance + debug warnings required.
- Diffing cost scales with View size; large lists need windowing/virtualization
  (only reconcile visible/near range).
- The View ↔ ECS bridge (how a View maps to entities/components) is the key
  internal API and will need its own detailed design as M0 lands.
