//! Skeleton and ShimmerText: room held for what is still loading.
//!
//! A [`Skeleton`] is opencode's placeholder rows (a square and a bar of each, at fixed widths)
//! or one bar or box, in a quiet layer, breathing; a [`ShimmerText`] is a label with a light
//! band sweeping across it (opencode's `Working…`). Both loop with `El::looping`, which the
//! renderer runs without laying the page out again, and which Rune holds still under Reduce
//! Motion, so a page that shows them comes to rest.
//!
//! Each is one element for assistive technology (a `status` named "Loading", or the label);
//! its parts are hidden from it.

use rune::{Easing, El, LoopSpec, col, el, row, text};

use crate::foundations::{METRICS, RADIUS, SPACE, TextRole, Theme};

/// A placeholder row's height.
const ROW_H: f32 = 40.0;
/// The square leading a row, where a row's icon would be, and its corners.
const MARK: f32 = METRICS.icon;
/// Between rows: a hairline's worth, as a list's dividers leave.
const ROWS_GAP: f32 = SPACE.xxs / 2.0;
/// A bar's height; its corners are half of it.
const BAR_H: f32 = 8.0;
/// How wide each row's bar is, in percent of the room it has; the rows past the sixth start the
/// list again.
const BAR_WIDTHS: [f32; 6] = [56.0, 38.0, 66.0, 46.0, 30.0, 52.0];
/// One breath: full down to [`BREATH_LOW`] and back.
const BREATH_PERIOD: f64 = 1.6;
const BREATH_LOW: f32 = 0.45;
/// A skeleton starts full, and Rune holds a loop's first value under Reduce Motion, so a still
/// frame shows it full.
const BREATH: LoopSpec = LoopSpec::opacity(BREATH_PERIOD, 0.0, 1.0, BREATH_LOW);

/// What a skeleton stands in for.
enum Kind {
    Rows(usize),
    Block(f32, f32),
}

/// `Skeleton::rows("sessions-loading", 6).build(t)` or `Skeleton::block("avatar-loading", 40.0,
/// 40.0).build(t)`: placeholders in the quiet layer, all breathing together.
pub struct Skeleton {
    key: String,
    shape: Kind,
    label: Option<String>,
}

impl Skeleton {
    /// `n` rows of a square and a bar, as a list loading would show them.
    pub fn rows(key: impl Into<String>, n: usize) -> Self {
        Self { key: key.into(), shape: Kind::Rows(n), label: None }
    }

    /// One `w` × `h` box or bar.
    pub fn block(key: impl Into<String>, w: f32, h: f32) -> Self {
        Self { key: key.into(), shape: Kind::Block(w, h), label: None }
    }

    /// What is loading ("Loading sessions"), where "Loading" alone is too little.
    pub fn label(mut self, l: impl Into<String>) -> Self {
        self.label = Some(l.into());
        self
    }

    pub fn build(self, t: Theme) -> El {
        let name = self.label.unwrap_or_else(|| rune::labels::label(rune::Label::Loading).to_string());
        let ink = t.k.c.layer_02;
        match self.shape {
            Kind::Block(w, h) => el().key(self.key).role("status").label(name).size(w, h).radius(RADIUS.sm.min(h / 2.0)).fill(ink).looping(BREATH),
            Kind::Rows(n) => {
                let mut rows = col().key(self.key.clone()).role("status").label(name).w_full().gap(ROWS_GAP);
                for i in 0..n {
                    rows = rows.child(placeholder_row(&self.key, i, ink));
                }
                rows.looping(BREATH)
            }
        }
    }
}

/// Row `i` of the skeleton keyed `key`: the square, then the bar.
fn placeholder_row(key: &str, i: usize, ink: rune::Color) -> El {
    let width = BAR_WIDTHS[i % BAR_WIDTHS.len()] / 100.0;
    let bar = row().key("bar").grow(1.0).shrink().min_w(0.0).child(el().key("fill").w_frac(width).h(BAR_H).radius(BAR_H / 2.0).fill(ink));
    row()
        .key(format!("{key}-row{i}"))
        .w_full()
        .h(ROW_H)
        .px(SPACE.md)
        .gap(SPACE.sm)
        .center_y()
        .a11y_hidden()
        .child(el().key("mark").size(MARK, MARK).radius(RADIUS.sm).fill(ink))
        .child(bar)
}

/// The sweep's band: how wide it is and how soft each edge is.
const BAND: f32 = 48.0;
const SOFT: f32 = 16.0;
/// One pass of the band over the label, then straight on to the next.
const SWEEP_PERIOD: f64 = 1.6;

/// `ShimmerText::new("working", "Working…").build(t)`: a muted label with a light band
/// sweeping across it, for work in progress with no figure to show.
///
/// Rune has no gradient text, so the band is a soft-edged window (`clip_fade`) that slides
/// across the label with a renderer loop, holding the label again in the bright ink; that copy
/// slides back by as much, so it stays over the words. Nothing is laid out again as it moves.
/// Under Reduce Motion the loop holds its middle: the band rests over the middle of the label.
pub struct ShimmerText {
    key: String,
    label: String,
    role: TextRole,
}

impl ShimmerText {
    pub fn new(key: impl Into<String>, label: impl Into<String>) -> Self {
        Self { key: key.into(), label: label.into(), role: TextRole::Row }
    }

    /// The label's type, a row's by default.
    pub fn role(mut self, role: TextRole) -> Self {
        self.role = role;
        self
    }

    pub fn build(self, t: Theme) -> El {
        let font = t.font(self.role);
        let w = rune::text::measure(&self.label, &[], font, None).0;
        let sweep = |from: f32, to: f32| LoopSpec::slide(SWEEP_PERIOD, [from / BAND, 0.0], [to / BAND, 0.0]).easing(Easing::LINEAR);
        // The band's left edge goes from just before the label to just past it.
        let (x0, x1) = (-BAND, w);
        let lit = el()
            .key("lit")
            .absolute(0.0, 0.0)
            .w(BAND)
            .h_full()
            .looping(sweep(-x0, -x1))
            .child(text(self.label.clone()).key("lit-text").absolute(0.0, 0.0).font(font).color(t.text()));
        let sheen = el().key("sheen").absolute(0.0, 0.0).w(BAND).h_full().clip_fade(SOFT, 0.0, SOFT, 0.0).looping(sweep(x0, x1)).child(lit);
        row()
            .key(self.key)
            .role("status")
            .label(self.label.clone())
            .w(w)
            .child(text(self.label).key("label").font(font).color(t.muted()).a11y_hidden())
            .child(sheen.a11y_hidden())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::testing::{a11y, both, info, inside, mount};

    fn rows(t: Theme<'static>) -> El {
        Skeleton::rows("sk", 8).build(t)
    }

    fn block(t: Theme<'static>) -> El {
        Skeleton::block("sk", 120.0, 12.0).label("Loading avatar").build(t)
    }

    #[test]
    fn feedback_skeleton_rows_breathe_and_say_loading() {
        for t in both() {
            let rt = mount(t, rows);
            let sk = info(&rt, "sk");
            assert!(sk.loop_phase.is_some(), "a skeleton breathes with a renderer loop");
            assert_eq!(sk.role, "status");
            assert_eq!(sk.label.as_deref(), Some(&*rune::labels::label(rune::Label::Loading)));
            assert_eq!(info(&rt, "sk-row0").rect[3], ROW_H);
        }
    }

    #[test]
    fn feedback_skeleton_rows_hide_their_parts_from_assistive_technology() {
        let rt = mount(both()[0], rows);
        assert!(a11y(&rt, "sk").is_some());
        for i in 0..8 {
            assert!(a11y(&rt, &format!("sk-row{i}")).is_none(), "row {i} is placeholder, not content");
        }
    }

    #[test]
    fn feedback_skeleton_rows_hold_their_bars_at_fixed_widths_in_the_quiet_layer() {
        for t in both() {
            let rt = mount(t, rows);
            let share = |i: usize| {
                let row = format!("sk-row{i}");
                inside(&rt, &row, "fill").rect[2] / inside(&rt, &row, "bar").rect[2]
            };
            for (i, want) in BAR_WIDTHS.iter().enumerate() {
                assert!((share(i) - want / 100.0).abs() < 0.01, "row {i}: {} of {want}%", share(i));
            }
            assert!((share(6) - share(0)).abs() < 1e-6 && (share(7) - share(1)).abs() < 1e-6, "past the sixth, the list starts again");
            let (mark, fill) = (inside(&rt, "sk-row0", "mark"), inside(&rt, "sk-row0", "fill"));
            assert_eq!((mark.rect[2], mark.rect[3], fill.rect[3]), (MARK, MARK, BAR_H));
            assert_eq!((mark.fill, fill.fill), (t.k.c.layer_02, t.k.c.layer_02));
        }
    }

    #[test]
    fn feedback_skeleton_block_is_one_named_breathing_box() {
        for t in both() {
            let rt = mount(t, block);
            let sk = info(&rt, "sk");
            assert_eq!((sk.rect[2], sk.rect[3], sk.fill), (120.0, 12.0, t.k.c.layer_02));
            assert_eq!((sk.role, sk.label.as_deref()), ("status", Some("Loading avatar")));
            assert!(sk.loop_phase.is_some());
        }
    }

    fn shimmer(t: Theme<'static>) -> El {
        ShimmerText::new("shimmer", "Working…").build(t)
    }

    #[test]
    fn feedback_shimmer_text_is_named_by_its_label_and_hides_its_copies() {
        for t in both() {
            let rt = mount(t, shimmer);
            let s = info(&rt, "shimmer");
            assert_eq!((s.role, s.label.as_deref()), ("status", Some("Working…")));
            assert!(a11y(&rt, "label").is_none() && a11y(&rt, "sheen").is_none(), "the words are said once, by the status");
            assert_eq!(inside(&rt, "shimmer", "label").text_color, Some(t.muted()));
            assert_eq!(inside(&rt, "shimmer", "lit-text").text_color, Some(t.text()));
        }
    }

    #[test]
    fn feedback_shimmer_text_sweeps_a_band_with_a_renderer_loop() {
        for t in both() {
            let rt = mount(t, shimmer);
            let (sheen, lit) = (inside(&rt, "shimmer", "sheen"), inside(&rt, "shimmer", "lit"));
            assert!(sheen.loop_phase.is_some() && lit.loop_phase.is_some(), "the window and its copy both move");
            assert!(info(&rt, "shimmer").loop_phase.is_none(), "the label itself never moves");
            assert_eq!(sheen.rect[2], BAND);
            let label = inside(&rt, "shimmer", "label");
            let row = info(&rt, "shimmer").rect[2];
            assert!(
                (row - label.rect[2]).abs() <= t.hair,
                "the row is as wide as its words ({row} vs {}), so nothing around it moves",
                label.rect[2]
            );
        }
    }
}
