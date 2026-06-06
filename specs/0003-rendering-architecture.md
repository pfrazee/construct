# 0003 — Rendering architecture (scaffold)

- **Status:** accepted
- **Date:** 2026-06-06
- **Deciders:** Paul

## Context

We need a running canvas to build the Dash desktop on, structured so the
compositor and window manager have a natural home. Per [0001](0001-vision-and-goals.md)
we want maximal control over the frame and a place for global graphics
effects; per [0002](0002-technology-stack.md) the tools are winit + wgpu +
vello.

## Decision

### Process & window model

- A **single OS window** (borderless fullscreen) created via winit. This one
  window *is* the Dash compositor surface; Dash's own window manager will
  manage virtual windows drawn inside it — there is no use of native OS
  windows per app.
- Escape always exits, so fullscreen never traps the user.
- Continuous redraw (`ControlFlow::Poll` + `request_redraw`) for now, since
  we animate every frame. Switch to repaint-on-change once the compositor
  tracks dirty state.

### Frame pipeline (the compositor seed)

Each frame:

1. **vello → offscreen.** Build a `vello::Scene` (the UI) and rasterize it
   into an offscreen `Rgba8Unorm` texture (`STORAGE_BINDING | TEXTURE_BINDING`,
   vello's required usage) with a transparent base color.
2. **Composite pass → swapchain.** A single fullscreen-triangle render pass
   runs our WGSL shader, which (a) generates an animated background
   procedurally on the GPU and (b) blends the vello UI texture over it
   (premultiplied-alpha "over").

We deliberately **do not** let vello blit straight to the surface. Owning
the composite is the whole point: that fragment shader is where Dash's
global graphics effects (bloom, glass, depth/parallax for the 2.5D look,
chromatic aberration, …) will live.

### Code layout

Cargo **workspace** (room to grow into multiple crates: wm, compositor,
renderer, apps). Today, one member:

```
dash/
  Cargo.toml                      # workspace
  crates/shell/                   # binary `dash` — the shell
    src/main.rs                   #   event loop entry
    src/app.rs                    #   winit ApplicationHandler (window/input)
    src/renderer.rs               #   wgpu + vello + composite pass
    shaders/composite.wgsl        #   the composite/effects shader
  specs/                          # this directory
```

Separation: `app.rs` owns OS concerns (window, input, resize, redraw);
`renderer.rs` owns the GPU. The window manager will sit *above* the renderer
later, not inside `app.rs`.

### Uniforms

A small uniform buffer feeds the composite shader `resolution`, `time`
(seconds since start), padded to 16 bytes. Animation time comes from
`std::time::Instant`.

## Rationale

- One fullscreen window matches "our own window manager" — we can't let the
  OS WM manage our panels.
- Offscreen-vello + hand-rolled composite is the minimal structure that
  already demonstrates a custom shader pass *and* a vector UI layer
  composited together — i.e. it is the real compositor in miniature, not a
  throwaway demo.
- A workspace now avoids a painful restructure once crates multiply.

## Consequences

- The offscreen UI texture and its bind group are re-created on every
  resize.
- `Rgba8Unorm` (UI) vs the sRGB swapchain format: acceptable for the
  scaffold; revisit color management when we care about correctness.
- The current `build_ui` (a bobbing rounded panel + orbiting dot) is a
  placeholder standing in for everything the WM will eventually draw.
- Next steps (future specs): text rendering, the window-manager model, input
  routing to virtual windows, and the 2.5D depth/effects in the composite
  shader.
