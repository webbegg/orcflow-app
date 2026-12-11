//! A code surface's tokens, in one place: the row height, the code face, the syntax colours, the
//! ground, the gutter's inks and the fills a row and a find match take. The view, the find bar's
//! matches and the editor all read them here, so a file reads the same in each.
//!
//! The values follow opencode's code view (`opencode-code-view/src/lib.rs`, `CodeLook`): rows of
//! 24 pt in the 13 pt mono face, numbers faint until their row is selected, a match washed toward
//! the warning hue in Oklab (stronger for the active one, a little more in dark, where the wash
//! reads weaker), a selected row in the diff's selection fill, and a line comment's ground a
//! faint wash of the accent.

use rune::{Color, TextStyle};
use rune_kit::syntax::SyntaxTheme;
use sleipnir_ui::content::prose::syntax_theme;
use sleipnir_ui::foundations::{TextRole, Theme};

/// The height of one line of code: every row of the view and of the editor.
pub const LINE_H: f32 = 24.0;

/// The advance of one mono character, as a share of the face's size: what a column of code is
/// measured in (the gutter, the widest line). The face is monospaced, so it holds for any glyph.
pub const ADVANCE: f32 = 0.6;

/// How far a find match's ground leans toward the warning hue, in light and in dark.
const MATCH_WASH: [f32; 2] = [0.22, 0.28];
/// How far the active match's leans: past the others', so it stands out among them.
const ACTIVE_WASH: [f32; 2] = [0.38, 0.48];
/// How far a line comment's ground leans toward the accent, in light and in dark: opencode's 6%
/// over the code ground, a little more in dark, where the wash reads weaker.
const COMMENT_WASH: [f32; 2] = [0.06, 0.08];

/// A code surface's tokens for one theme.
#[derive(Clone, Debug)]
pub struct CodeLook {
    /// The code face: [`TextRole::Code`] on rows of [`LINE_H`].
    pub mono: TextStyle,
    /// One column of code in points.
    pub adv: f32,
    /// The syntax colours.
    pub syntax: SyntaxTheme,
    /// The ground code sits on.
    pub ground: Color,
    /// Code no token colours.
    pub plain: Color,
    /// A line number.
    pub number: Color,
    /// A selected line's number.
    pub selected_number: Color,
    /// A line under the pointer, or the keyboard's line.
    pub hover: Color,
    /// A selected line, its number cell too.
    pub selected: Color,
    /// Selected text.
    pub selection: Color,
    /// A find match's ground, and the active match's.
    pub found: Color,
    pub found_active: Color,
    /// The ground a line comment (its card, and the composer that makes one) sits on under a
    /// diff row: the code ground with a faint wash of the accent.
    pub comment: Color,
    /// A quiet message in place of code (loading, binary, missing).
    pub muted: Color,
}

impl CodeLook {
    pub fn new(t: Theme) -> Self {
        let mono = t.font(TextRole::Code).lh(LINE_H);
        let ground = t.p.code_bg;
        let dark = usize::from(t.dark());
        let wash = |share: [f32; 2]| tint(ground, t.p.warning, share[dark]);
        Self {
            mono,
            adv: ADVANCE * mono.size,
            syntax: syntax_theme(t),
            ground,
            plain: t.text(),
            number: t.faint(),
            selected_number: t.accent(),
            hover: t.p.diff.hover,
            selected: t.p.diff.selected,
            selection: t.p.timeline_selection,
            found: wash(MATCH_WASH),
            found_active: wash(ACTIVE_WASH),
            comment: tint(ground, t.p.accent, COMMENT_WASH[dark]),
            muted: t.muted(),
        }
    }

    /// The width of `columns` columns of code.
    pub fn columns_w(&self, columns: usize) -> f32 {
        columns as f32 * self.adv
    }
}

/// `base` leaned `share` of the way toward `hue` in Oklab, keeping `base`'s alpha.
fn tint(base: Color, hue: Color, share: f32) -> Color {
    let [a, b] = [base.to_oklab(), hue.to_oklab()];
    Color::from_oklab([a[0] + (b[0] - a[0]) * share, a[1] + (b[1] - a[1]) * share, a[2] + (b[2] - a[2]) * share, a[3]])
}

#[cfg(test)]
mod tests {
    use super::*;
    use sleipnir_ui::elements::testing::both;

    #[test]
    fn editor_look_rows_are_a_line_tall_in_the_code_face_and_matches_lean_toward_warning() {
        for t in both() {
            let l = CodeLook::new(t);
            assert_eq!(l.mono.line_height, LINE_H);
            assert_eq!(l.mono.size, t.font(TextRole::Code).size);
            assert!((l.columns_w(10) - 10.0 * ADVANCE * l.mono.size).abs() < 1e-4);
            let lean = |c: Color| {
                let [g, w, c] = [l.ground.to_oklab(), t.p.warning.to_oklab(), c.to_oklab()];
                let d = |x: [f32; 4]| ((x[0] - w[0]).powi(2) + (x[1] - w[1]).powi(2) + (x[2] - w[2]).powi(2)).sqrt();
                d(g) - d(c)
            };
            assert!(lean(l.found) > 0.0, "a match leans toward the warning hue");
            assert!(lean(l.found_active) > lean(l.found), "the active match leans further");
            assert_eq!(l.found.a, l.ground.a, "the wash keeps the ground's alpha");
            let [g, a, c] = [l.ground.to_oklab(), t.p.accent.to_oklab(), l.comment.to_oklab()];
            let d = |x: [f32; 4]| ((x[0] - a[0]).powi(2) + (x[1] - a[1]).powi(2) + (x[2] - a[2]).powi(2)).sqrt();
            assert!(d(g) - d(c) > 0.0, "a comment's ground leans toward the accent");
            assert!(d(c) > 0.8 * d(g), "and only a little");
            assert_eq!(l.comment.a, l.ground.a);
        }
    }
}
