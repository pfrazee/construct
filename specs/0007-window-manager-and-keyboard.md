# 0007 — Window manager & keyboard interaction

- **Status:** accepted
- **Date:** 2026-06-06
- **Deciders:** Paul

## Context

Dash is driven **entirely by the keyboard** ([0001](0001-vision-and-goals.md))
and hosts many windows of differing kinds (metrics, topology, feeds, chats,
agents, terminals). Paul chose a **hybrid zoned + spatial-depth** window model:
workspaces; within a workspace, windows snap into animated tiling zones but
live on a 2.5D plane with depth/parallax, and focus raises the active window.
This spec defines that WM and the keyboard interaction model on top of the
engine ([0004](0004-rendering-engine-architecture.md)).

## Decision

### Window manager model: hybrid zoned + spatial-depth

- **Workspaces.** The top level is a set of workspaces; one is active.
  Switching workspaces is an animated transition
  ([0005](0005-animation-model.md)).
- **Zones, not pixels.** Within a workspace, windows occupy **zones** of a
  layout (splits/grid via taffy). Users manipulate zones (split, move, swap,
  resize, zoom), not raw coordinates. Zone changes set layout *targets*;
  windows animate into place.
- **2.5D plane.** Zones are arranged on a depth-aware plane: focused window
  raises toward the viewer, unfocused windows recede (depth + subtle
  parallax), giving the futuristic spatial character without free-floating
  chaos. Depth is an animated transform component
  ([0006](0006-widget-framework-and-reconciler.md)).
- **Window = top-level node.** Each window is a root node subtree
  ([0004](0004-rendering-engine-architecture.md)) owning a content widget; the
  WM owns zone assignment, focus, depth/z-order, and workspace membership.

### Keyboard interaction model

- **Focus system.** Exactly one focused node chain (window → … → focused
  widget). Focus changes animate (raise/highlight). `Focusable` +
  `Keymap` components ([0006](0006-widget-framework-and-reconciler.md)) define
  what can take focus and what keys it handles.
- **Command routing (bubbling).** A key event resolves against the keymap
  chain: focused widget → ancestors → window → workspace → global. First
  handler wins; unhandled bubbles up. This keeps widget keybindings local and
  composable.
- **Modal + leader layer.** A leader key (e.g. `Space`) opens a
  discoverable command layer for WM and app actions (split, move, zoom,
  switch workspace, open window, …). Modes (normal vs an input/insert mode
  inside text fields/terminals) gate whether keys go to navigation or content.
- **Directional focus navigation.** `hjkl`/arrows move focus between zones by
  spatial direction; tab-order within a widget.
- **Hint mode.** A vimium-style jump: press a key to label focusable targets
  with short hint strings; typing the hint jumps focus. Primary fast-reach
  mechanism for keyboard-only use, especially in dense content (feeds,
  topology).
- **Command palette.** A fuzzy-searchable list of all commands (WM, app,
  per-widget) for discoverability and for rarely-used actions — the
  keyboard-first analog of a menu.

### Customization

- Keybindings, leader, and the command set are **configurable**
  ([0002](0002-technology-stack.md): serde/ron config). Defaults ship sane
  (vim-flavored), but the model is data-driven, not hardcoded.
- Per-widget keymaps come from the widget's View
  ([0006](0006-widget-framework-and-reconciler.md)), so a custom widget
  contributes its own bindings that participate in routing automatically.

## Rationale

- Zones (vs free pixel placement) make keyboard control tractable and
  deterministic while the 2.5D depth layer preserves the spatial,
  futuristic feel — the blend Paul selected over pure tiling (too flat) and
  pure spatial canvas (navigation too abstract).
- Bubbling command routing mirrors the node tree, so widget authors get
  composable keybindings without central registration.
- Hint mode + command palette are the proven patterns for reaching arbitrary
  targets and actions without a pointer.

## Consequences

- The WM needs a zone/layout model layered on taffy with animated retargeting
  on every split/move/zoom/workspace change.
- Focus, hint targets, and command routing must respect node lifecycle —
  `exiting` nodes ([0005](0005-animation-model.md)) are excluded from focus
  and hints.
- An input/insert mode is required before terminals and text fields land
  (roadmap M5 / forms), so the modal layer must exist early (M2).
- Discoverability depends on commands being registered with metadata
  (name, scope, binding) — define a command registry as part of M2.
- Builds in roadmap **M2** ([0004](0004-rendering-engine-architecture.md)),
  after the engine skeleton and first widgets.
