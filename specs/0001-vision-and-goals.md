# 0001 — Vision & goals

- **Status:** accepted
- **Date:** 2026-06-06
- **Deciders:** Paul

## Context

We want a brand-new desktop application — not a utility, but an
*environment*: a "futuristic personal operating system". It runs as a
native app on macOS and Linux and uses the GPU to render a fully custom
interface, including its own window manager and graphics effects.

## Decision

Build **Dash**: a GPU-rendered personal operating environment.

Defining characteristics, decided up front (see [0002](0002-technology-stack.md)
for how these map to technology):

- **Visual/spatial model: hybrid 2.5D.** Predominantly a flat UI, but with
  real depth layering, perspective flourishes, and heavy custom shader
  effects. Not a flat compositor, not a full 3D world.
- **Build posture: maximal control.** We own the render loop, the scene
  model, and the compositor. We assemble best-in-class libraries rather
  than adopting an engine/framework that dictates structure.
- **Scope: self-contained world.** Dash provides its own widgets, its own
  "apps", and its own data. Embedding external OS windows or web content is
  explicitly *not* an initial goal (revisit later if needed).

## Rationale

The whole point is a bespoke look and bespoke behavior — its own window
manager and graphics effects. That demands shader-level control, which
rules out higher-level GUI toolkits as the core. A self-contained world
keeps the early surface area tractable: no embedding/IPC/webview complexity
while we build the rendering and WM foundations.

## Consequences

- We are signing up to build a renderer, a scene/compositor, and a window
  manager largely from scratch. That is the intended cost.
- Cross-platform from day one (macOS + Linux) constrains GPU/runtime choices.
- "Personal OS" implies future concerns — an app/extension model, persistent
  user data/state, possibly sandboxing — to be specced when we get there.
- Detailed product features, the WM model, and the visual language are still
  open and will get their own specs.
