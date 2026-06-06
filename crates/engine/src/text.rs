//! Text shaping/layout (parley) → drawing (vello). Spec 0004/0005.
//!
//! `TextSystem` owns the parley font + layout contexts and is the single place
//! text is measured and rasterized. Typewriter reveal is expressed by limiting
//! how many glyphs we emit (`reveal`), which the stage animates over time.

use parley::{FontContext, Layout, LayoutContext, PositionedLayoutItem, StyleProperty};
use vello::kurbo::Affine;
use vello::peniko::{self, Color};
use vello::{Glyph, Scene};

/// Brush type for parley layouts. We apply color at draw time via vello, so a
/// trivial brush suffices (parley blanket-impls `Brush` for any sane type).
type Brush = [u8; 4];

pub struct TextSystem {
    font_cx: FontContext,
    layout_cx: LayoutContext<Brush>,
}

impl TextSystem {
    pub fn new() -> Self {
        Self {
            // Loads system fonts via fontique's default sources.
            font_cx: FontContext::new(),
            layout_cx: LayoutContext::new(),
        }
    }

    /// Shape + line-break `text`. `max_width = None` lays out on one line.
    pub fn layout(&mut self, text: &str, font_size: f32, max_width: Option<f32>) -> Layout<Brush> {
        let mut builder = self
            .layout_cx
            .ranged_builder(&mut self.font_cx, text, 1.0, true);
        builder.push_default(StyleProperty::FontSize(font_size));
        let mut layout = builder.build(text);
        layout.break_all_lines(max_width);
        layout
    }

    /// Measured (width, height) of `text` at `font_size`.
    pub fn measure(&mut self, text: &str, font_size: f32, max_width: Option<f32>) -> (f32, f32) {
        let l = self.layout(text, font_size, max_width);
        (l.width(), l.height())
    }
}

impl Default for TextSystem {
    fn default() -> Self {
        Self::new()
    }
}

/// Total glyph count of a layout (used to drive typewriter completion).
pub fn glyph_count(layout: &Layout<Brush>) -> usize {
    let mut n = 0;
    for line in layout.lines() {
        for item in line.items() {
            if let PositionedLayoutItem::GlyphRun(run) = item {
                n += run.glyphs().count();
            }
        }
    }
    n
}

/// Draw a laid-out text at `origin` (top-left), in `color`, revealing at most
/// `max_glyphs` glyphs (for the typewriter effect; `None` = all).
pub fn draw(
    scene: &mut Scene,
    layout: &Layout<Brush>,
    origin: (f64, f64),
    color: Color,
    max_glyphs: Option<usize>,
) {
    let limit = max_glyphs.unwrap_or(usize::MAX);
    let mut drawn = 0usize;
    let transform = Affine::translate(origin);

    for line in layout.lines() {
        for item in line.items() {
            let PositionedLayoutItem::GlyphRun(glyph_run) = item else {
                continue;
            };
            if drawn >= limit {
                return;
            }
            let run = glyph_run.run();
            let remaining = limit - drawn;
            let glyphs: Vec<Glyph> = glyph_run
                .positioned_glyphs()
                .take(remaining)
                .map(|g| Glyph {
                    id: g.id as u32,
                    x: g.x,
                    y: g.y,
                })
                .collect();
            if glyphs.is_empty() {
                continue;
            }
            drawn += glyphs.len();

            scene
                .draw_glyphs(run.font())
                .font_size(run.font_size())
                .normalized_coords(run.normalized_coords())
                .brush(color)
                .transform(transform)
                .draw(peniko::Fill::NonZero, glyphs.into_iter());
        }
    }
}
