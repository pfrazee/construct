//! M0 demo gallery + window/event glue (winit `ApplicationHandler`).
//!
//! Exercises the engine's animation core and lifecycle (spec 0005) with a set
//! of boxes that stagger in and can be moved/resized/recolored/removed — the
//! progress harness called for in spec 0004. Real widgets, keyboard nav, and
//! the window manager arrive in later milestones.

use std::sync::Arc;
use std::time::Instant;

use dash_engine::glam::{Vec2, Vec4};
use dash_engine::{Item, Label, Renderer, Stage};
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Fullscreen, Window, WindowId};

const SAMPLES: [&str; 8] = [
    "metric   cpu 91% and rising",
    "alert    pod CrashLoopBackOff",
    "social   @ada mentioned you",
    "agent    build finished in 42s",
    "k8s      node drained: worker-3",
    "chat     new message from Lin",
    "metric   p99 latency 320ms",
    "alert    disk 88% on db-1",
];

#[derive(Default)]
pub struct App {
    window: Option<Arc<Window>>,
    renderer: Option<Renderer>,
    stage: Option<Stage>,
    start: Option<Instant>,
    last_frame: Option<Instant>,
    rng: u64,
    items: Vec<Item>,
    next_key: u64,
}

impl App {
    /// A futuristic-leaning palette indexed by position.
    fn palette(i: usize) -> Vec4 {
        const COLORS: [(u8, u8, u8); 5] = [
            (40, 200, 255),  // cyan
            (120, 110, 255), // indigo
            (255, 90, 200),  // magenta
            (90, 255, 200),  // mint
            (255, 200, 90),  // amber
        ];
        let (r, g, b) = COLORS[i % COLORS.len()];
        Vec4::new(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 0.9)
    }

    fn viewport(&self) -> Vec2 {
        let (w, h) = self.renderer.as_ref().unwrap().size();
        Vec2::new(w as f32, h as f32)
    }

    /// Re-run reconciliation; the engine animates the diff.
    fn reconcile_now(&mut self) {
        let vp = self.viewport();
        if let Some(stage) = self.stage.as_mut() {
            stage.reconcile(&self.items, vp);
        }
    }

    fn make_item(&mut self) -> Item {
        let key = self.next_key;
        self.next_key += 1;
        let text = SAMPLES[key as usize % SAMPLES.len()];
        let mut color = Self::palette(key as usize);
        color.w = 0.92;
        Item::new(key, text, color)
    }

    fn seed_demo(&mut self) {
        let vp = self.viewport();

        // Typewriter title + tagline (standalone nodes, not reconciled).
        let stage = self.stage.as_mut().unwrap();
        stage.spawn_text(
            Vec2::new(vp.x * 0.5, vp.y * 0.14),
            Label::new("DASH", 72.0, Vec4::new(0.85, 0.95, 1.0, 1.0), 9.0),
        );
        stage.spawn_text(
            Vec2::new(vp.x * 0.5, vp.y * 0.14 + 64.0),
            Label::new(
                "enter: add   backspace: remove   space: shuffle",
                22.0,
                Vec4::new(0.5, 0.7, 0.85, 0.85),
                40.0,
            ),
        );

        // Seed the reconciled feed.
        for _ in 0..4 {
            let item = self.make_item();
            self.items.push(item);
        }
        self.reconcile_now();
    }

    /// Add a feed item — reconciler animates it in and slides the rest.
    fn spawn_one(&mut self) {
        let item = self.make_item();
        self.items.push(item);
        self.reconcile_now();
    }

    /// Remove the top feed item — it animates out and the rest slide up.
    fn remove_one(&mut self) {
        if !self.items.is_empty() {
            self.items.remove(0);
            self.reconcile_now();
        }
    }

    /// Rotate order + recolor — survivors slide to new slots, labels re-type.
    fn shuffle(&mut self) {
        if self.items.is_empty() {
            return;
        }
        self.items.rotate_left(1);
        let bump = (self.rng & 3) as usize;
        for (i, it) in self.items.iter_mut().enumerate() {
            let mut c = Self::palette(i + bump);
            c.w = 0.92;
            it.color = c;
        }
        self.rng = self.rng.wrapping_add(1);
        self.reconcile_now();
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }

        let attrs = Window::default_attributes()
            .with_title("Dash")
            .with_fullscreen(Some(Fullscreen::Borderless(None)));
        let window = Arc::new(
            event_loop
                .create_window(attrs)
                .expect("failed to create window"),
        );

        let renderer = pollster::block_on(Renderer::new(window.clone()));

        self.window = Some(window);
        self.renderer = Some(renderer);
        self.stage = Some(Stage::new());
        self.start = Some(Instant::now());
        self.rng = 0x9e3779b97f4a7c15;

        self.seed_demo();
        if let Some(w) = self.window.as_ref() {
            w.request_redraw();
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _id: WindowId,
        event: WindowEvent,
    ) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),

            WindowEvent::KeyboardInput { event, .. } if event.state.is_pressed() => {
                match event.logical_key.as_ref() {
                    Key::Named(NamedKey::Escape) => event_loop.exit(),
                    Key::Named(NamedKey::Space) => self.shuffle(),
                    Key::Named(NamedKey::Enter) => self.spawn_one(),
                    Key::Named(NamedKey::Backspace) => self.remove_one(),
                    _ => {}
                }
                if let Some(w) = self.window.as_ref() {
                    w.request_redraw();
                }
            }

            WindowEvent::Resized(size) => {
                if let Some(r) = self.renderer.as_mut() {
                    r.resize(size.width, size.height);
                }
                // Relayout the feed to the new viewport (animated).
                self.reconcile_now();
            }

            WindowEvent::RedrawRequested => {
                let now = Instant::now();
                let dt = self
                    .last_frame
                    .map(|p| (now - p).as_secs_f32())
                    .unwrap_or(0.0)
                    .min(0.064);
                self.last_frame = Some(now);

                let time = self.start.map(|s| s.elapsed().as_secs_f32()).unwrap_or(0.0);

                if let (Some(stage), Some(renderer)) =
                    (self.stage.as_mut(), self.renderer.as_mut())
                {
                    stage.tick(dt);
                    renderer.render(stage, time);
                }
            }

            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        // Spec 0005 calls for a settle-aware scheduler that drops to
        // ControlFlow::Wait once everything has settled. In M0 the composite
        // pass animates a procedural background every frame, so we keep
        // redrawing continuously. `is_animating()` below is the hook we'll
        // gate on once the background can rest.
        let _settled = !self.stage.as_mut().map(|s| s.is_animating()).unwrap_or(true);
        event_loop.set_control_flow(ControlFlow::Poll);
        if let Some(w) = self.window.as_ref() {
            w.request_redraw();
        }
    }
}
