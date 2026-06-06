//! Dash rendering engine.
//!
//! The animation-first, retained-mode core that the Dash shell and widgets are
//! built on. See `../../../specs` (0004 architecture, 0005 animation,
//! 0006 widgets/reconciler).
//!
//! M0 surface: spring [`animation`], an ECS-backed [`stage::Stage`] of animated
//! nodes, and a [`render::Renderer`] that composites them.

pub mod animation;
pub mod render;
pub mod stage;
pub mod text;
pub mod view;

pub use animation::{Animatable, Animated, Spring};
pub use render::Renderer;
pub use stage::{BoxSpec, Label, Phase, Stage};
pub use view::Item;

// Re-export math so downstream crates share the same glam version.
pub use glam;
