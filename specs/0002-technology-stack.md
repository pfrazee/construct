# 0002 — Technology stack

- **Status:** accepted
- **Date:** 2026-06-06
- **Deciders:** Paul

## Context

Dash ([0001](0001-vision-and-goals.md)) is a hybrid-2.5D, maximal-control,
self-contained GPU desktop environment for macOS + Linux, in Rust. We need a
stack that gives raw GPU access (render + compute) for custom effects and a
custom window manager, without an engine dictating our architecture, while
not reinventing text shaping and 2D vector rasterization from scratch.

## Decision

### Core (committed)

| Layer | Crate | Role |
|-------|-------|------|
| Windowing + input | **winit** `0.30` | One OS window, input, event loop. The internal WM lives *inside* it. |
| GPU abstraction | **wgpu** `29` | Metal (macOS) + Vulkan (Linux) from one codebase; WGSL; raw render + compute passes. |
| 2D vector renderer | **vello** `0.9` | GPU-compute vector/text rasterization for the UI layer. |
| Math | **glam** | SIMD vec/mat/quat for 2.5D transforms. *(add when first needed)* |

We depend on wgpu/kurbo/peniko **through vello's re-exports**
(`vello::wgpu`, `vello::kurbo`, `vello::peniko`) so the versions can never
drift out of sync with vello.

### Planned / on-deck (chosen, not yet added)

- **Text:** `parley` (+ `swash`/`fontique`) for layout & shaping — pairs
  natively with vello. (`cosmic-text`/`glyphon` is the fallback.)
- **Layout:** `taffy` (flexbox/grid) for arranging windows/panels/widgets.
- **State model:** `bevy_ecs` standalone (NOT full Bevy) for organizing the
  world of windows/widgets as entities; `hecs` is the lighter alternative.
  This is the one "engine-ish" call and is revisitable early.
- **Async/IO:** `tokio` on worker threads (winit stays on the main thread).
- **Storage:** `redb` (pure-Rust embedded) or `rusqlite`.
- **Config/serde:** `serde` + `ron` (or `toml`).
- **Dev ergonomics:** `notify` to hot-reload shaders; `tracing` logging;
  `anyhow` + `thiserror` errors. `egui` kept around only as a throwaway
  debug overlay.

## Rationale

- **winit + wgpu** is the near-universal Rust foundation for custom GPU
  apps; wgpu specifically saves us writing Metal and Vulkan separately while
  still exposing compute shaders for effects. Raw `ash`/Metal was rejected
  as needless dual-platform cost.
- **vello over a GUI toolkit (egui/iced) or full Bevy:** a toolkit would
  fight our custom WM and bespoke effects; full Bevy imposes engine
  structure, conflicting with "maximal control" ([0001](0001-vision-and-goals.md)).
  vello gives gorgeous GPU vector output on *our* wgpu device, leaving us in
  charge of the compositor.
- Depending via vello's re-exports avoids the classic wgpu-version-mismatch
  pain between vello and our own render code.

## Consequences

- We are pinned to vello's wgpu major (currently 29). Upgrading vello may
  shift wgpu APIs in our renderer (we already absorbed several 29.x
  descriptor changes during scaffolding).
- We must build text, layout, and state-management integration ourselves
  from the on-deck crates — none come "for free".
- `bevy_ecs` is a deliberate, reversible bet; if it chafes, swap to `hecs`
  or a custom scene graph before too much depends on it.

## Environment notes

- Rust toolchain is installed via rustup at `~/.cargo/bin` but is **not on
  the default non-login shell PATH**; prefix commands with
  `export PATH="$HOME/.cargo/bin:$PATH"`.
- Toolchain at time of writing: cargo/rustc 1.95.0, aarch64-apple-darwin.
