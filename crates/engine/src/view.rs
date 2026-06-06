//! Declarative view items for the reconciler (spec 0006).
//!
//! M1 scope: a flat, keyed list — enough to prove the reconciliation model
//! (key-diff → animated enter / exit / move / in-place update). The full
//! nested `View`/`Element` tree and the widget catalog build on this.

use glam::Vec4;

/// One item in a declarative list. `key` is the stable identity the reconciler
/// matches on — same key across updates = the same node, so it animates instead
/// of being recreated.
#[derive(Clone)]
pub struct Item {
    pub key: u64,
    pub label: String,
    pub color: Vec4,
}

impl Item {
    pub fn new(key: u64, label: impl Into<String>, color: Vec4) -> Self {
        Self {
            key,
            label: label.into(),
            color,
        }
    }
}
