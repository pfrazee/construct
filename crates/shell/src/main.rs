//! Dash — a GPU-rendered personal operating environment.
//!
//! This binary is the shell: it owns the single OS window and the render
//! loop, and draws the entire Dash desktop into it. See `../../specs` for
//! the technology and architecture decisions behind this.

mod app;

use winit::event_loop::EventLoop;

fn main() -> anyhow::Result<()> {
    // The app drives ControlFlow itself: it polls while animations run and
    // waits when everything has settled (the spec 0005 scheduler).
    let event_loop = EventLoop::new()?;
    let mut app = app::App::default();
    event_loop.run_app(&mut app)?;
    Ok(())
}
