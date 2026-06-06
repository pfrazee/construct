//! The animation primitive: spring-driven [`Animated<T>`] values.
//!
//! Per spec 0005, every animatable property stores `current` + `target` and is
//! advanced toward the target each frame. Widgets/layout set *targets*;
//! rendering reads *current*. Setting a target never snaps — it springs.

use glam::{Vec2, Vec4};

/// Value types that can be spring-animated. Implemented for `f32`, `Vec2`,
/// `Vec4` (colors), etc. Kept deliberately small.
pub trait Animatable: Copy {
    fn zero() -> Self;
    fn add(self, other: Self) -> Self;
    fn sub(self, other: Self) -> Self;
    fn scale(self, s: f32) -> Self;
    /// Squared magnitude — used only for the settle test.
    fn magnitude_sq(self) -> f32;
}

impl Animatable for f32 {
    fn zero() -> Self {
        0.0
    }
    fn add(self, other: Self) -> Self {
        self + other
    }
    fn sub(self, other: Self) -> Self {
        self - other
    }
    fn scale(self, s: f32) -> Self {
        self * s
    }
    fn magnitude_sq(self) -> f32 {
        self * self
    }
}

impl Animatable for Vec2 {
    fn zero() -> Self {
        Vec2::ZERO
    }
    fn add(self, other: Self) -> Self {
        self + other
    }
    fn sub(self, other: Self) -> Self {
        self - other
    }
    fn scale(self, s: f32) -> Self {
        self * s
    }
    fn magnitude_sq(self) -> f32 {
        self.length_squared()
    }
}

impl Animatable for Vec4 {
    fn zero() -> Self {
        Vec4::ZERO
    }
    fn add(self, other: Self) -> Self {
        self + other
    }
    fn sub(self, other: Self) -> Self {
        self - other
    }
    fn scale(self, s: f32) -> Self {
        self * s
    }
    fn magnitude_sq(self) -> f32 {
        self.length_squared()
    }
}

/// Spring parameters (mass-spring-damper). Tunes the *feel* of motion.
#[derive(Clone, Copy, Debug)]
pub struct Spring {
    pub stiffness: f32,
    pub damping: f32,
    pub mass: f32,
}

impl Spring {
    /// Quick, lively motion with a touch of overshoot.
    pub const SNAPPY: Spring = Spring {
        stiffness: 320.0,
        damping: 24.0,
        mass: 1.0,
    };
    /// Smooth, near-critically-damped motion.
    pub const SMOOTH: Spring = Spring {
        stiffness: 170.0,
        damping: 26.0,
        mass: 1.0,
    };
    /// Slow, heavy settle.
    pub const GENTLE: Spring = Spring {
        stiffness: 90.0,
        damping: 20.0,
        mass: 1.0,
    };
}

impl Default for Spring {
    fn default() -> Self {
        Spring::SMOOTH
    }
}

/// Settle thresholds (in value units²) — below these the value snaps to target
/// and reports settled.
const POS_EPS_SQ: f32 = 0.01; // ~0.1 unit
const VEL_EPS_SQ: f32 = 0.01;

/// Largest physics step we integrate at once, for stability after a stall.
const MAX_SUBSTEP: f32 = 1.0 / 120.0;

/// A spring-animated value of type `T`.
#[derive(Clone, Copy, Debug)]
pub struct Animated<T: Animatable> {
    current: T,
    target: T,
    velocity: T,
    spring: Spring,
    settled: bool,
}

impl<T: Animatable> Animated<T> {
    /// Create a value already at rest at `v`.
    pub fn new(v: T) -> Self {
        Self {
            current: v,
            target: v,
            velocity: T::zero(),
            spring: Spring::default(),
            settled: true,
        }
    }

    /// Create at rest at `v` with a specific spring.
    pub fn with_spring(v: T, spring: Spring) -> Self {
        Self {
            spring,
            ..Self::new(v)
        }
    }

    /// Start at `from` but animate toward `to` (e.g. an enter transition).
    pub fn animating_from(from: T, to: T, spring: Spring) -> Self {
        Self {
            current: from,
            target: to,
            velocity: T::zero(),
            spring,
            settled: false,
        }
    }

    pub fn current(&self) -> T {
        self.current
    }

    pub fn target(&self) -> T {
        self.target
    }

    pub fn is_settled(&self) -> bool {
        self.settled
    }

    pub fn set_spring(&mut self, spring: Spring) {
        self.spring = spring;
    }

    /// Retarget. Velocity is preserved, so retargeting mid-flight is smooth.
    pub fn set_target(&mut self, target: T) {
        if target.sub(self.target).magnitude_sq() > f32::EPSILON {
            self.target = target;
            self.settled = false;
        }
    }

    /// Jump immediately to `v`, killing velocity.
    pub fn snap(&mut self, v: T) {
        self.current = v;
        self.target = v;
        self.velocity = T::zero();
        self.settled = true;
    }

    /// Advance the spring by `dt` seconds. No-op once settled.
    pub fn tick(&mut self, dt: f32) {
        if self.settled {
            return;
        }
        let mut remaining = dt;
        let k = self.spring.stiffness;
        let c = self.spring.damping;
        let inv_mass = 1.0 / self.spring.mass;

        while remaining > 0.0 {
            let h = remaining.min(MAX_SUBSTEP);
            // Semi-implicit Euler: accel = (-k*x - c*v) / m
            let displacement = self.current.sub(self.target);
            let force = displacement.scale(-k).sub(self.velocity.scale(c));
            let accel = force.scale(inv_mass);
            self.velocity = self.velocity.add(accel.scale(h));
            self.current = self.current.add(self.velocity.scale(h));
            remaining -= h;
        }

        let off = self.current.sub(self.target).magnitude_sq();
        if off < POS_EPS_SQ && self.velocity.magnitude_sq() < VEL_EPS_SQ {
            self.snap(self.target);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settles_at_target() {
        let mut a = Animated::new(0.0f32);
        a.set_target(100.0);
        assert!(!a.is_settled());
        for _ in 0..1000 {
            a.tick(1.0 / 60.0);
            if a.is_settled() {
                break;
            }
        }
        assert!(a.is_settled(), "spring did not settle");
        assert!((a.current() - 100.0).abs() < 1.0, "settled near target");
    }

    #[test]
    fn retarget_preserves_motion_without_panicking() {
        let mut a = Animated::with_spring(0.0f32, Spring::SNAPPY);
        a.set_target(50.0);
        for _ in 0..5 {
            a.tick(1.0 / 60.0);
        }
        // Retarget mid-flight — should not snap or reset.
        a.set_target(-20.0);
        assert!(!a.is_settled());
        for _ in 0..1000 {
            a.tick(1.0 / 60.0);
            if a.is_settled() {
                break;
            }
        }
        assert!((a.current() - (-20.0)).abs() < 1.0);
    }
}
