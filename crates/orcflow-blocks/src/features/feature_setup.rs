//! FeatureSetup: the opt-in screen of a feature that is off (hex's Meetings setup): what it
//! does, the few things worth deciding first, and one action.
//!
//! ```ignore
//! FeatureSetup::new("meetings", "Transcribe your meetings").icon(&icons::MICROPHONE)
//!     .lead("Records your mic and call audio locally. No bots join your calls.")
//!     .row(SettingRow::new("System audio").control(allow).build(t))
//!     .row(ToggleRow::new("Start when a call starts", on).on_toggle(..).build(t))
//!     .on_turn_on(|s: &mut App, _| s.meetings = true).build(t)
//! ```
//!
//! - **Look**: one column centred in the space it is given, a little above the middle, held to
//!   the text measure ([`MEASURE`], 440 pt; narrower when the space is). From the top: a
//!   40 pt [`IconTile`], the title ([`TextRole::Display`], centred), the lead
//!   ([`TextRole::Description`], muted, centred, wrapping), a raised card of the rows told apart
//!   by hairlines inset to the text rail, and the one primary action, `t!("blocks.features.turn_on")`
//!   ("Turn on"), centred under the card.
//! - **Rows act in place**: each row is an element the caller builds (a
//!   [`SettingRow`](orcflow_ui::forms::setting_row::SettingRow) with its control, a
//!   [`ToggleRow`](orcflow_ui::forms::setting_row::ToggleRow), a permission control), with its
//!   own handlers: the block only lays them out, so nothing waits for a second screen. There are
//!   at most [`MAX_ROWS`] (three): a screen with more is a settings page, not a prompt. Rows
//!   after the third are **ignored** (not built into the tree), and no row at all leaves out the
//!   card.
//! - **Reading**: a `group` named by the title and described by the lead; its words stay out of
//!   the accessibility tree. The action is a `button` named "Turn on". It runs the callback of
//!   [`on_turn_on`](FeatureSetup::on_turn_on); turning the feature on (and so replacing this
//!   screen) is the app's.
//!
//! Keys: `<key>` is the screen; `<key>-tile`, `-title`, `-lead`, `-rows` (the card),
//! `-rule0`, `-rule1` (the hairline above row 1, row 2) and `-turn-on`; key the rows you pass.

use orcflow_ui::elements::IconTile;
use orcflow_ui::elements::icon_tile::TILE_MD;
use orcflow_ui::foundations::{Elevation, RADIUS, SPACE, TextRole, Theme};
use rune::{Align, El, Icon, Tx, col, el};
use rune_kit::{Acts, Button, ButtonVariant};

/// How many rows a setup screen holds.
pub const MAX_ROWS: usize = 3;
/// The widest the column runs: the text measure the onboarding steps hold their copy to.
pub const MEASURE: f32 = 440.0;
/// The tile to the title, the title to the lead.
const TILE_GAP: f32 = SPACE.md;
const COPY_GAP: f32 = SPACE.xs;
/// Between the header, the card and the action.
const BLOCK_GAP: f32 = SPACE.xl;
/// Room left clear at the foot, so the column sits a little above the middle.
const LIFT: f32 = SPACE.xxl;

fn part(key: &str, name: &str) -> String {
    format!("{key}-{name}")
}

/// `FeatureSetup::new("meetings", "Transcribe your meetings").icon(..).lead(..).row(r)
/// .on_turn_on(..).build(t)`.
pub struct FeatureSetup {
    key: String,
    title: String,
    icon: Option<&'static Icon>,
    lead: Option<String>,
    rows: Vec<El>,
    turn_on: Acts,
}

impl FeatureSetup {
    pub fn new(key: impl Into<String>, title: impl Into<String>) -> Self {
        Self { key: key.into(), title: title.into(), icon: None, lead: None, rows: Vec::new(), turn_on: Acts::new() }
    }

    /// The glyph on the tile over the title.
    pub fn icon(mut self, icon: &'static Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// What the feature does: muted, centred, wrapping. The screen's description.
    pub fn lead(mut self, s: impl Into<String>) -> Self {
        self.lead = Some(s.into());
        self
    }

    /// The next row of the card (see [`MAX_ROWS`]: rows after the third are ignored).
    pub fn row(mut self, e: El) -> Self {
        self.rows.push(e);
        self
    }

    /// The one action pressed.
    pub fn on_turn_on<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.turn_on.press_tx(f);
        self
    }

    pub fn build(self, t: Theme) -> El {
        let c = &t.k.c;
        let key = self.key;

        let mut header = col().key(part(&key, "header")).items_center().gap(COPY_GAP).w_full();
        if let Some(glyph) = self.icon {
            header = header.child(IconTile::new(glyph).size(TILE_MD).build(t).key(part(&key, "tile")).mb(TILE_GAP - COPY_GAP));
        }
        header = header.child(t.typeset(TextRole::Display, self.title.clone()).key(part(&key, "title")).wrap().align(Align::Center).a11y_hidden());
        let mut root = col().key(key.clone()).role("group").label(self.title);
        if let Some(lead) = self.lead {
            root = root.description(lead.clone());
            header = header.child(t.typeset(TextRole::Description, lead).key(part(&key, "lead")).wrap().align(Align::Center).a11y_hidden());
        }

        let mut column = col().key(part(&key, "column")).w_full().max_w(MEASURE).gap(BLOCK_GAP).child(header);
        if !self.rows.is_empty() {
            let mut card = t.elevate(col().key(part(&key, "rows")).w_full().fill(c.bg_base).radius(RADIUS.lg), Elevation::Raised);
            for (i, r) in self.rows.into_iter().take(MAX_ROWS).enumerate() {
                if i > 0 {
                    let rule = el().key(part(&key, &format!("rule{}", i - 1))).h(t.hair).mx(t.metrics().row_px).fill(t.border_muted());
                    card = card.child(rule.a11y_hidden());
                }
                card = card.child(r);
            }
            column = column.child(card);
        }
        let action = Button::new(orcflow_i18n::t!("blocks.features.turn_on")).variant(ButtonVariant::Submit).build(t.k);
        column = column.child(col().key(part(&key, "foot")).items_center().child(self.turn_on.apply(action, true).key(part(&key, "turn-on"))));

        root.grow(1.0).shrink().center().pb(LIFT).child(column)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use orcflow_ui::elements::testing::{Mounted, a11y, both, click, info, inside, mount};
    use orcflow_ui::forms::setting_row::{SettingRow, ToggleRow};
    use orcflow_ui::icons;
    use rune_kit::Switch;

    fn rows(t: Theme<'static>, n: usize) -> Vec<El> {
        let all = [
            SettingRow::new("System audio").description("Needed to hear the others").control(Switch::new(true).build(t.k)).build(t).key("r0"),
            ToggleRow::new("Start with a call", false)
                .on_toggle(|s: &mut Mounted, on, _: &mut Tx| s.log.push(if on { "call on" } else { "call off" }))
                .build(t)
                .key("r1"),
            SettingRow::new("Calendar").control(Switch::new(false).build(t.k)).build(t).key("r2"),
            SettingRow::new("A fourth").build(t).key("r3"),
        ];
        all.into_iter().take(n).collect()
    }

    fn screen(t: Theme<'static>, n: usize) -> El {
        let mut s = FeatureSetup::new("s", "Transcribe your meetings")
            .icon(&icons::CUBE)
            .lead("Records your mic and call audio locally. No bots join your calls.")
            .on_turn_on(|s: &mut Mounted, _: &mut Tx| s.log.push("turn on"));
        for r in rows(t, n) {
            s = s.row(r);
        }
        s.build(t).w(480.0).h(360.0)
    }

    fn three(t: Theme<'static>) -> El {
        screen(t, 3)
    }

    fn four(t: Theme<'static>) -> El {
        screen(t, 4)
    }

    fn none(t: Theme<'static>) -> El {
        screen(t, 0)
    }

    #[test]
    fn blocks_feature_setup_is_a_group_named_by_its_title_with_one_turn_on_button() {
        for t in both() {
            let rt = mount(t, three);
            let g = a11y(&rt, "s").unwrap_or_default();
            assert_eq!((g["role"].clone(), g["name"].clone()), ("group".into(), "Transcribe your meetings".into()), "{g}");
            assert_eq!(g["description"], "Records your mic and call audio locally. No bots join your calls.", "{g}");
            for words in ["s-title", "s-lead", "s-tile"] {
                assert!(a11y(&rt, words).is_none(), "{words} is out of the tree");
            }
            let b = info(&rt, "s-turn-on");
            assert_eq!((b.role, b.label.as_deref(), b.focusable), ("button", Some("Turn on"), true));
            assert_eq!(rt.elements().iter().filter(|e| e.key.as_deref() == Some("s-turn-on")).count(), 1);
        }
    }

    #[test]
    fn blocks_feature_setup_turn_on_runs_the_callback() {
        let mut rt = mount(both()[0], three);
        click(&mut rt, "s-turn-on");
        assert_eq!(rt.state.log, ["turn on"]);
    }

    #[test]
    fn blocks_feature_setup_rows_act_in_place_with_their_own_handlers() {
        let mut rt = mount(both()[1], three);
        click(&mut rt, "r1");
        assert_eq!(rt.state.log, ["call on"], "the row's press is the row's, not the screen's");
    }

    #[test]
    fn blocks_feature_setup_holds_three_rows_told_apart_by_hairlines_and_ignores_the_rest() {
        const _: () = assert!(MAX_ROWS == 3);
        for t in both() {
            let rt = mount(t, four);
            assert!(rt.elements().iter().all(|e| e.key.as_deref() != Some("r3")), "the fourth row is not built");
            let (a, b, c) = (info(&rt, "r0"), info(&rt, "r1"), info(&rt, "r2"));
            let (r0, r1) = (inside(&rt, "s", "s-rule0"), inside(&rt, "s", "s-rule1"));
            assert!(a.rect[1] < r0.rect[1] && r0.rect[1] < b.rect[1] && b.rect[1] < r1.rect[1] && r1.rect[1] < c.rect[1]);
            assert_eq!((r0.rect[3], r0.fill), (t.hair, t.border_muted()));
            assert_eq!(r0.rect[0] - info(&rt, "s-rows").rect[0], t.metrics().row_px, "inset to the text rail");
            assert!(rt.elements().iter().all(|e| e.key.as_deref() != Some("s-rule2")));
            let card = info(&rt, "s-rows");
            assert_eq!((card.radius, card.fill), (RADIUS.lg, t.k.c.bg_base));
        }
    }

    #[test]
    fn blocks_feature_setup_without_rows_has_no_card() {
        let rt = mount(both()[0], none);
        assert!(rt.elements().iter().all(|e| e.key.as_deref() != Some("s-rows")));
        assert_eq!(info(&rt, "s-turn-on").label.as_deref(), Some("Turn on"));
    }

    #[test]
    fn blocks_feature_setup_is_one_centred_column_on_the_measure_a_little_above_the_middle() {
        for t in both() {
            let rt = mount(t, three);
            let (col, window) = (info(&rt, "s-column"), info(&rt, "s"));
            assert_eq!(col.rect[2], MEASURE, "held to the measure");
            assert_eq!(col.rect[0] - window.rect[0], (480.0 - MEASURE) / 2.0, "centred across");
            let (tile, title, lead, card, button) =
                (info(&rt, "s-tile"), info(&rt, "s-title"), info(&rt, "s-lead"), info(&rt, "s-rows"), info(&rt, "s-turn-on"));
            assert_eq!((tile.rect[2], tile.rect[3]), (TILE_MD, TILE_MD));
            assert!(tile.rect[1] < title.rect[1] && title.rect[1] < lead.rect[1] && lead.rect[1] < card.rect[1] && card.rect[1] < button.rect[1]);
            let below = window.rect[1] + window.rect[3] - (button.rect[1] + button.rect[3]);
            let above = tile.rect[1] - window.rect[1];
            assert!(below > above, "it sits above the middle: {above} over, {below} under");
            assert_eq!(title.text_color, Some(t.text()));
            assert_eq!(lead.text_color, Some(t.muted()));
            assert!((button.rect[0] + button.rect[2] / 2.0 - 240.0).abs() < 0.5, "the action is centred");
        }
    }

    #[test]
    fn blocks_feature_setup_the_column_gives_way_when_the_space_is_narrower_than_the_measure() {
        fn narrow(t: Theme<'static>) -> El {
            FeatureSetup::new("s", "Title").row(SettingRow::new("Row").build(t).key("r0")).build(t).w(320.0).h(300.0)
        }
        let rt = mount(both()[0], narrow);
        assert_eq!(info(&rt, "s-column").rect[2], 320.0);
    }
}
