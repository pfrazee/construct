//! The retained node store (spec 0004/0006), backed by a `bevy_ecs` world.
//!
//! M0 scope: a flat set of animated "boxes" — enough to prove the
//! animation core, the enter/present/exit lifecycle (spec 0005), and the
//! ECS-as-substrate bet (spec 0002). Hierarchy, the View layer, and the
//! reconciler arrive in M1.

use std::collections::HashMap;

use bevy_ecs::prelude::*;
use glam::{Vec2, Vec4};

use crate::animation::{Animated, Spring};
use crate::view::Item;

/// Center position of a node, in logical pixels.
#[derive(Component)]
pub struct Position(pub Animated<Vec2>);

/// Box size (width, height) in logical pixels.
#[derive(Component)]
pub struct Size(pub Animated<Vec2>);

/// Uniform scale applied about the center (used by enter/exit).
#[derive(Component)]
pub struct Scale(pub Animated<f32>);

/// Fill color, RGBA in 0..1. The alpha channel doubles as opacity.
#[derive(Component)]
pub struct Tint(pub Animated<Vec4>);

/// Corner radius in logical pixels (static for M0).
#[derive(Component)]
pub struct Corner(pub f32);

/// A text label attached to a node, revealed with a typewriter effect
/// (spec 0005). Centered on the node's `Position`.
#[derive(Component)]
pub struct Label {
    pub text: String,
    pub font_size: f32,
    pub color: Vec4,
    /// Characters revealed so far (animated up to `total`).
    pub revealed: f32,
    /// Typewriter speed, characters per second.
    pub cps: f32,
    total: f32,
}

impl Label {
    pub fn new(text: impl Into<String>, font_size: f32, color: Vec4, cps: f32) -> Self {
        let text = text.into();
        let total = text.chars().count() as f32;
        Self {
            text,
            font_size,
            color,
            revealed: 0.0,
            cps,
            total,
        }
    }

    /// Replace the text; re-types from scratch (an in-place change, spec 0005).
    pub fn set_text(&mut self, text: impl Into<String>) {
        let text = text.into();
        if text != self.text {
            self.text = text;
            self.total = self.text.chars().count() as f32;
            self.revealed = 0.0;
        }
    }

    fn is_revealing(&self) -> bool {
        self.revealed < self.total
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
    Entering,
    Present,
    Exiting,
}

/// Node lifecycle (spec 0005). Drives enter/exit and deferred despawn.
#[derive(Component)]
pub struct Lifecycle {
    pub phase: Phase,
    /// Seconds to wait before the enter animation begins (for stagger).
    pub enter_delay: f32,
    /// The intended steady-state values, applied once the delay elapses.
    rest_scale: f32,
    rest_alpha: f32,
}

/// Description of a box to spawn.
pub struct BoxSpec {
    pub center: Vec2,
    pub size: Vec2,
    pub color: Vec4,
    pub corner: f32,
    pub enter_delay: f32,
    /// Optional typewriter label centered in the box.
    pub label: Option<String>,
}

/// A flattened snapshot of one box's *current* values, for rendering.
pub struct RenderBox {
    pub center: Vec2,
    pub size: Vec2,
    pub color: Vec4,
    pub corner: f32,
}

/// A flattened snapshot of one label, for rendering.
pub struct RenderLabel {
    /// Node center; text is centered on this point.
    pub center: Vec2,
    pub text: String,
    pub font_size: f32,
    pub color: Vec4,
    /// Glyphs to reveal (typewriter); `usize::MAX` once complete.
    pub max_glyphs: usize,
}

pub struct Stage {
    world: World,
    /// Reconciler bookkeeping: view key → retained entity (spec 0006).
    keyed: HashMap<u64, Entity>,
}

impl Stage {
    pub fn new() -> Self {
        Self {
            world: World::new(),
            keyed: HashMap::new(),
        }
    }

    /// Spawn a box that animates in (fade + slight scale-up).
    pub fn spawn_box(&mut self, spec: BoxSpec) -> Entity {
        let rest_alpha = spec.color.w;
        let entering = spec.enter_delay <= 0.0;

        // While delayed, hold invisible/shrunk; otherwise begin animating in.
        let (scale, tint) = if entering {
            (
                Animated::animating_from(0.85, 1.0, Spring::SNAPPY),
                Animated::animating_from(
                    spec.color.with_w(0.0),
                    spec.color,
                    Spring::SMOOTH,
                ),
            )
        } else {
            (
                Animated::with_spring(0.85, Spring::SNAPPY),
                Animated::with_spring(spec.color.with_w(0.0), Spring::SMOOTH),
            )
        };

        let mut entity = self.world.spawn((
            Position(Animated::with_spring(spec.center, Spring::SMOOTH)),
            Size(Animated::with_spring(spec.size, Spring::SMOOTH)),
            Scale(scale),
            Tint(tint),
            Corner(spec.corner),
            Lifecycle {
                phase: Phase::Entering,
                enter_delay: spec.enter_delay,
                rest_scale: 1.0,
                rest_alpha,
            },
        ));
        if let Some(text) = spec.label {
            entity.insert(Label::new(
                text,
                26.0,
                Vec4::new(0.04, 0.05, 0.10, 1.0),
                36.0,
            ));
        }
        entity.id()
    }

    /// Spawn a standalone typewriter text node (no box) centered on `center`.
    pub fn spawn_text(&mut self, center: Vec2, label: Label) -> Entity {
        self.world
            .spawn((
                Position(Animated::with_spring(center, Spring::SMOOTH)),
                Lifecycle {
                    phase: Phase::Present,
                    enter_delay: 0.0,
                    rest_scale: 1.0,
                    rest_alpha: 1.0,
                },
                label,
            ))
            .id()
    }

    /// Retarget a box's center (animated move).
    pub fn move_to(&mut self, e: Entity, center: Vec2) {
        if let Some(mut p) = self.world.get_mut::<Position>(e) {
            p.0.set_target(center);
        }
    }

    /// Retarget a box's size (animated resize).
    pub fn resize(&mut self, e: Entity, size: Vec2) {
        if let Some(mut s) = self.world.get_mut::<Size>(e) {
            s.0.set_target(size);
        }
    }

    /// Retarget a box's color (animated recolor). Alpha is taken as opacity.
    pub fn recolor(&mut self, e: Entity, color: Vec4) {
        if let Some(mut t) = self.world.get_mut::<Tint>(e) {
            t.0.set_target(color);
        }
        if let Some(mut lc) = self.world.get_mut::<Lifecycle>(e) {
            lc.rest_alpha = color.w;
        }
    }

    /// Begin animating a box out; it is despawned when the exit completes.
    pub fn remove(&mut self, e: Entity) {
        let mut tint_target = None;
        if let Some(mut lc) = self.world.get_mut::<Lifecycle>(e) {
            lc.phase = Phase::Exiting;
        }
        if let Some(mut s) = self.world.get_mut::<Scale>(e) {
            s.0.set_spring(Spring::SNAPPY);
            s.0.set_target(0.8);
        }
        if let Some(t) = self.world.get::<Tint>(e) {
            tint_target = Some(t.0.target().with_w(0.0));
        }
        if let (Some(target), Some(mut t)) = (tint_target, self.world.get_mut::<Tint>(e)) {
            t.0.set_target(target);
        }
    }

    /// Reconcile a declarative list against the retained nodes (spec 0006).
    ///
    /// Matched by `key`: new items animate in, removed items animate out,
    /// survivors slide to their new slot, and changed labels re-type in place
    /// — all by setting *targets*, never snapping. Laid out as a centered
    /// vertical stack within `viewport`.
    pub fn reconcile(&mut self, items: &[Item], viewport: Vec2) {
        let card_w = (viewport.x * 0.46).min(460.0);
        let card_h = 64.0;
        let gap = 16.0;
        let n = items.len() as f32;
        let total_h = n * card_h + (n - 1.0).max(0.0) * gap;
        let start_y = (viewport.y - total_h) * 0.5 + card_h * 0.5;
        let cx = viewport.x * 0.5;

        let mut present: std::collections::HashSet<u64> = std::collections::HashSet::new();
        for (i, item) in items.iter().enumerate() {
            present.insert(item.key);
            let center = Vec2::new(cx, start_y + i as f32 * (card_h + gap));
            let size = Vec2::new(card_w, card_h);

            if let Some(&e) = self.keyed.get(&item.key) {
                self.move_to(e, center);
                self.resize(e, size);
                self.recolor(e, item.color);
                if let Some(mut l) = self.world.get_mut::<Label>(e) {
                    l.set_text(item.label.clone());
                }
            } else {
                let e = self.spawn_box(BoxSpec {
                    center,
                    size,
                    color: item.color,
                    corner: 16.0,
                    enter_delay: 0.0,
                    label: Some(item.label.clone()),
                });
                self.keyed.insert(item.key, e);
            }
        }

        // Anything whose key disappeared animates out and stops being tracked.
        let stale: Vec<u64> = self
            .keyed
            .keys()
            .copied()
            .filter(|k| !present.contains(k))
            .collect();
        for k in stale {
            if let Some(e) = self.keyed.remove(&k) {
                self.remove(e);
            }
        }
    }

    /// Entities currently alive (excluding none for M0).
    pub fn entities(&mut self) -> Vec<Entity> {
        self.world
            .query::<(Entity, &Lifecycle)>()
            .iter(&self.world)
            .map(|(e, _)| e)
            .collect()
    }

    /// True while any value is unsettled or any node is entering/exiting —
    /// the scheduler (spec 0005) keeps requesting frames while this holds.
    pub fn is_animating(&mut self) -> bool {
        let mut q = self
            .world
            .query::<(&Position, &Size, &Scale, &Tint, &Lifecycle)>();
        for (p, s, sc, t, lc) in q.iter(&self.world) {
            if lc.phase != Phase::Present || lc.enter_delay > 0.0 {
                return true;
            }
            if !p.0.is_settled()
                || !s.0.is_settled()
                || !sc.0.is_settled()
                || !t.0.is_settled()
            {
                return true;
            }
        }
        let mut lq = self.world.query::<&Label>();
        for l in lq.iter(&self.world) {
            if l.is_revealing() {
                return true;
            }
        }
        false
    }

    /// Advance all animations and the lifecycle by `dt` seconds.
    pub fn tick(&mut self, dt: f32) {
        // 1. Consume enter delays; release into the enter animation.
        let mut to_release = Vec::new();
        {
            let mut q = self.world.query::<(Entity, &mut Lifecycle)>();
            for (e, mut lc) in q.iter_mut(&mut self.world) {
                if lc.enter_delay > 0.0 {
                    lc.enter_delay -= dt;
                    if lc.enter_delay <= 0.0 {
                        lc.enter_delay = 0.0;
                        to_release.push((e, lc.rest_scale, lc.rest_alpha));
                    }
                }
            }
        }
        for (e, rest_scale, rest_alpha) in to_release {
            if let Some(mut s) = self.world.get_mut::<Scale>(e) {
                s.0.set_target(rest_scale);
            }
            if let Some(mut t) = self.world.get_mut::<Tint>(e) {
                let c = t.0.target().with_w(rest_alpha);
                t.0.set_target(c);
            }
        }

        // 2. Tick the animated values.
        macro_rules! tick_all {
            ($comp:ty, $field:tt) => {{
                let mut q = self.world.query::<&mut $comp>();
                for mut c in q.iter_mut(&mut self.world) {
                    c.$field.tick(dt);
                }
            }};
        }
        tick_all!(Position, 0);
        tick_all!(Size, 0);
        tick_all!(Scale, 0);
        tick_all!(Tint, 0);

        // Advance typewriter reveals.
        {
            let mut q = self.world.query::<&mut Label>();
            for mut l in q.iter_mut(&mut self.world) {
                if l.revealed < l.total {
                    l.revealed = (l.revealed + l.cps * dt).min(l.total);
                }
            }
        }

        // 3. Lifecycle transitions + deferred despawn.
        let mut to_despawn = Vec::new();
        {
            let mut q = self
                .world
                .query::<(Entity, &mut Lifecycle, &Scale, &Tint)>();
            for (e, mut lc, scale, tint) in q.iter_mut(&mut self.world) {
                match lc.phase {
                    Phase::Entering => {
                        if lc.enter_delay <= 0.0 && scale.0.is_settled() && tint.0.is_settled() {
                            lc.phase = Phase::Present;
                        }
                    }
                    Phase::Exiting => {
                        if tint.0.current().w <= 0.02 {
                            to_despawn.push(e);
                        }
                    }
                    Phase::Present => {}
                }
            }
        }
        for e in to_despawn {
            self.world.despawn(e);
        }
    }

    /// Snapshot current values for rendering.
    pub fn render_boxes(&mut self) -> Vec<RenderBox> {
        let mut out = Vec::new();
        let mut q = self
            .world
            .query::<(&Position, &Size, &Scale, &Tint, &Corner)>();
        for (p, s, sc, t, corner) in q.iter(&self.world) {
            out.push(RenderBox {
                center: p.0.current(),
                size: s.0.current() * sc.0.current(),
                color: t.0.current(),
                corner: corner.0 * sc.0.current(),
            });
        }
        out
    }

    /// Snapshot labels for rendering.
    pub fn render_labels(&mut self) -> Vec<RenderLabel> {
        let mut out = Vec::new();
        let mut q = self
            .world
            .query::<(&Position, &Label, Option<&Tint>, Option<&Lifecycle>)>();
        for (p, label, tint, lc) in q.iter(&self.world) {
            // Fade the label together with its box (if any).
            let mut color = label.color;
            if let (Some(t), Some(lc)) = (tint, lc) {
                if lc.rest_alpha > 0.0 {
                    color.w *= (t.0.current().w / lc.rest_alpha).clamp(0.0, 1.0);
                }
            }
            let max_glyphs = if label.revealed >= label.total {
                usize::MAX
            } else {
                label.revealed.floor() as usize
            };
            out.push(RenderLabel {
                center: p.0.current(),
                text: label.text.clone(),
                font_size: label.font_size,
                color,
                max_glyphs,
            });
        }
        out
    }
}

impl Default for Stage {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(key: u64) -> Item {
        Item::new(key, format!("item {key}"), Vec4::new(1.0, 1.0, 1.0, 0.9))
    }

    fn settle(stage: &mut Stage) {
        // Tick generously so all springs settle and exits despawn.
        for _ in 0..2000 {
            stage.tick(1.0 / 60.0);
            if !stage.is_animating() {
                break;
            }
        }
    }

    #[test]
    fn reconcile_adds_keeps_and_removes_by_key() {
        let mut stage = Stage::new();
        let vp = Vec2::new(1000.0, 800.0);

        let items: Vec<Item> = (0..3).map(item).collect();
        stage.reconcile(&items, vp);
        assert_eq!(stage.entities().len(), 3, "three nodes created");

        // Remove the middle key. The node should begin exiting (still alive)...
        let pruned: Vec<Item> = items.iter().filter(|i| i.key != 1).cloned().collect();
        stage.reconcile(&pruned, vp);
        assert_eq!(
            stage.entities().len(),
            3,
            "exiting node stays alive until its exit animation completes"
        );

        // ...and be despawned once the exit animation finishes.
        settle(&mut stage);
        assert_eq!(stage.entities().len(), 2, "exited node is culled");

        // Adding a new key creates a node; existing keys are reused (no churn).
        let mut grown = pruned.clone();
        grown.push(item(99));
        stage.reconcile(&grown, vp);
        assert_eq!(stage.entities().len(), 3, "new key adds exactly one node");
    }

    #[test]
    fn reconcile_moves_survivors_to_new_slots() {
        let mut stage = Stage::new();
        let vp = Vec2::new(1000.0, 800.0);

        let sorted_ys = |stage: &mut Stage| {
            let mut ys: Vec<f32> = stage.render_boxes().iter().map(|b| b.center.y).collect();
            ys.sort_by(|a, b| a.partial_cmp(b).unwrap());
            ys
        };

        let items: Vec<Item> = (0..3).map(item).collect();
        stage.reconcile(&items, vp);
        settle(&mut stage);
        // 3-item centered stack (card_h=64, gap=16) in an 800px viewport.
        let before = sorted_ys(&mut stage);
        assert_eq!(before, vec![320.0, 400.0, 480.0]);

        // Drop the first item: the survivors must retarget to the 2-slot layout.
        let pruned: Vec<Item> = items[1..].to_vec();
        stage.reconcile(&pruned, vp);
        assert!(stage.is_animating(), "a layout change leaves work to animate");

        settle(&mut stage);
        let after = sorted_ys(&mut stage);
        assert_eq!(
            after,
            vec![360.0, 440.0],
            "survivors slid to the new centered 2-slot layout"
        );
        assert!(
            after.iter().all(|y| !before.contains(y)),
            "every surviving card actually moved"
        );
    }
}
