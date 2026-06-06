# Dash specs

Decisions and designs for **Dash**, a GPU-rendered personal operating
environment. The code says *what* we built; these specs say *what we
decided and why*. See the [`specs-driven`](../.claude/skills/specs-driven/SKILL.md)
skill for the convention.

**Resuming work?** See [STATUS.md](STATUS.md) — current build state, how to
run/test, and where to pick up.

| Spec | Status | Summary |
|------|--------|---------|
| [0001 — Vision & goals](0001-vision-and-goals.md) | accepted | What Dash is: a futuristic personal OS shell with its own WM, rendered on the GPU. |
| [0002 — Technology stack](0002-technology-stack.md) | accepted | winit + wgpu + vello foundation; maximal-control, hybrid-2.5D, self-contained. |
| [0003 — Rendering architecture](0003-rendering-architecture.md) | accepted | Single fullscreen window; hand-rolled composite pass blends a custom shader background with a vello UI layer. |
| [0004 — Rendering engine architecture](0004-rendering-engine-architecture.md) | accepted | The engine elements: retained tree + reconciler, animation core, layout, render graph, content subsystems, WM/input, data sources; crate layout + roadmap. |
| [0005 — Animation model](0005-animation-model.md) | accepted | Universal animation: animated values (springs/tweens), enter/present/exit lifecycle, choreography, animated text, settle-aware scheduler. |
| [0006 — Widget framework & reconciler](0006-widget-framework-and-reconciler.md) | accepted | Reactive View abstraction over an ECS node tree; key-based reconciliation that drives animated enter/exit/move; widget catalog + theming. |
| [0007 — Window manager & keyboard](0007-window-manager-and-keyboard.md) | accepted | Hybrid zoned + spatial-depth WM with workspaces; keyboard model: focus, bubbling command routing, leader/modal, directional nav, hint mode, command palette. |
