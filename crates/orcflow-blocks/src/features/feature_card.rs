//! FeatureCard: one feature on a card, with its tags and its switch (hex's labs card).
//!
//! ```ignore
//! FeatureCard::new("dictation", "Dictation").icon(&icons::MICROPHONE).new_tag(true).tag("Beta", Tone::Info)
//!     .description("Speak anywhere and the words are typed for you.")
//!     .note("Audio is sent to the transcription service you choose.")
//!     .on(s.dictation).on_toggle(|s: &mut App, on, _| s.dictation = on).build(t)
//! ```
//!
//! - **Look**: a card on `bg_base` with a hairline edge on `RADIUS.lg`, [`SPACE`]`.md` inside.
//!   A 32 pt [`IconTile`] leads (when `.icon(..)` is given); beside it the title
//!   ([`TextRole::Strong`], one line, truncated) with its tags, then the kit's mini
//!   [`Switch`](rune_kit::Switch) at the end of the same line; under it the description
//!   ([`TextRole::Description`], muted) clamped to **two lines** and the note, the same type,
//!   clamped to **three**, so a caveat is never cut short at one line. The tags are the "New"
//!   tag (`.new_tag(true)`, accent, `t!("blocks.features.new")`) first, then each
//!   `.tag(label, Tone)` in order.
//! - **Reading — a group with its switch**: the card is a `group` named by the title and
//!   described by the description; inside it the tags read as statuses and the kit's switch is
//!   the one `switch`, named by the title too, `checked` while on, a Tab stop (disabled when
//!   `.disabled(true)`). Only the switch presses: the card is not one big button, so a tag or
//!   a caveat can be read without flipping the feature. (Compare
//!   [`ToggleRow`](orcflow_ui::forms::setting_row::ToggleRow), whose whole row is the switch:
//!   a row has no tags to read apart from it.) The words inside stay out of the accessibility
//!   tree.
//! - **Callback**: `.on_toggle(|s, on, tx| ..)` is handed the value the press asks for (`!on`),
//!   whatever order the builder was called in. A disabled switch runs nothing.
//! - **Width**: the card takes the width it is given (a [`FeatureGroup`](super::feature_group)
//!   gives each card an equal column) and its title truncates before the switch gives way.
//!
//! Keys: `<key>` is the card; its parts are `<key>-tile`, `-title-row`, `-title`, `-new`,
//! `-tag0`, `-tag1`…, `-switch`, `-description` and `-note`.

use orcflow_ui::elements::{IconTile, Tag};
use orcflow_ui::foundations::{RADIUS, SPACE, TextRole, Theme, Tone};
use rune::{El, Icon, Tx, col, el, row};
use rune_kit::Switch;

/// The icon tile's side.
const TILE: f32 = 32.0;
/// The card's inside room, and the tile to its words.
const CARD_PAD: f32 = SPACE.md;
const TILE_GAP: f32 = SPACE.md;
/// Between the title, its tags and the switch, on the title line.
const TITLE_GAP: f32 = SPACE.sm;
/// The least room between the tags and the switch.
const SPACER_MIN: f32 = SPACE.sm;
/// Between the title line, the description and the note.
const LINE_GAP: f32 = SPACE.xxs;
/// How many lines the description and the note may take.
pub const DESCRIPTION_LINES: usize = 2;
pub const NOTE_LINES: usize = 3;

const _: () = assert!(DESCRIPTION_LINES < NOTE_LINES);

fn part(key: &str, name: &str) -> String {
    format!("{key}-{name}")
}

/// Puts the app's press on the switch, given the value the switch shows (made at `build`).
type Toggle = Box<dyn FnOnce(Switch, bool) -> Switch>;

/// `FeatureCard::new("dictation", "Dictation").icon(..).description(..).on(true).on_toggle(..)
/// .build(t)`.
pub struct FeatureCard {
    key: String,
    title: String,
    icon: Option<&'static Icon>,
    tags: Vec<(String, Tone)>,
    new_tag: bool,
    description: Option<String>,
    note: Option<String>,
    on: bool,
    disabled: bool,
    toggle: Option<Toggle>,
}

impl FeatureCard {
    pub fn new(key: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            title: title.into(),
            icon: None,
            tags: Vec::new(),
            new_tag: false,
            description: None,
            note: None,
            on: false,
            disabled: false,
            toggle: None,
        }
    }

    /// The glyph on the 32 pt tile that leads the card. Without it there is no tile.
    pub fn icon(mut self, icon: &'static Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// A tag after the title: `label` in `tone`.
    pub fn tag(mut self, label: impl Into<String>, tone: Tone) -> Self {
        self.tags.push((label.into(), tone));
        self
    }

    /// The accent "New" tag (`t!("blocks.features.new")`), before the others.
    pub fn new_tag(mut self, on: bool) -> Self {
        self.new_tag = on;
        self
    }

    /// What the feature does: muted, wrapping, at most two lines. The card's description.
    pub fn description(mut self, s: impl Into<String>) -> Self {
        self.description = Some(s.into());
        self
    }

    /// A caveat under the description: the same type, at most three lines.
    pub fn note(mut self, s: impl Into<String>) -> Self {
        self.note = Some(s.into());
        self
    }

    /// Whether the feature is on: the app's state, flipped in [`on_toggle`](Self::on_toggle).
    pub fn on(mut self, on: bool) -> Self {
        self.on = on;
        self
    }

    /// A switch that cannot be pressed (a feature held off by the system).
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// The switch pressed: `f` is handed the value it asks for (`true` to turn on), to store as
    /// [`on`](Self::on). Not run while [`disabled`](Self::disabled).
    pub fn on_toggle<S: 'static>(mut self, f: impl Fn(&mut S, bool, &mut Tx) + 'static) -> Self {
        self.toggle = Some(Box::new(move |switch: Switch, on: bool| switch.on_toggle_tx(move |s: &mut S, tx: &mut Tx| f(s, !on, tx))));
        self
    }

    pub fn build(self, t: Theme) -> El {
        let c = &t.k.c;
        let key = self.key;

        let mut title = row()
            .key(part(&key, "title-row"))
            .min_w(0.0)
            .gap(TITLE_GAP)
            .center_y()
            .child(t.typeset(TextRole::Strong, self.title.clone()).key(part(&key, "title")).truncate().shrink().min_w(0.0).a11y_hidden());
        if self.new_tag {
            title = title.child(Tag::new(orcflow_i18n::t!("blocks.features.new")).tone(Tone::Accent).build(t).key(part(&key, "new")));
        }
        for (i, (label, tone)) in self.tags.into_iter().enumerate() {
            title = title.child(Tag::new(label).tone(tone).build(t).key(part(&key, &format!("tag{i}"))));
        }
        let mut switch = Switch::new(self.on).label(self.title.clone()).hide_label().disabled(self.disabled);
        if let Some(toggle) = self.toggle {
            switch = toggle(switch, self.on);
        }
        title = title.child(el().grow(1.0).min_w(SPACER_MIN)).child(switch.build(t.k).key(part(&key, "switch")));

        let mut copy = col().key(part(&key, "copy")).grow(1.0).shrink().min_w(0.0).gap(LINE_GAP).child(title);
        let mut card = row().key(key.clone()).role("group").label(self.title);
        if let Some(d) = self.description {
            card = card.description(d.clone());
            copy = copy.child(t.typeset(TextRole::Description, d).key(part(&key, "description")).wrap().max_lines(DESCRIPTION_LINES).a11y_hidden());
        }
        if let Some(n) = self.note {
            copy = copy.child(t.typeset(TextRole::Description, n).key(part(&key, "note")).wrap().max_lines(NOTE_LINES).a11y_hidden());
        }
        if let Some(glyph) = self.icon {
            card = card.child(IconTile::new(glyph).size(TILE).build(t).key(part(&key, "tile")));
        }
        card.min_w(0.0).padding(CARD_PAD).gap(TILE_GAP).items_start().radius(RADIUS.lg).fill(c.bg_base).border(t.hair, t.border_muted()).child(copy)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use orcflow_ui::elements::testing::{Mounted, a11y, both, click, info, mount, states};
    use orcflow_ui::icons;

    const LONG: &str = "Speak anywhere and the words are typed for you, in any app, as you talk, with punctuation added and the \
                        pauses left out, until you stop talking and press the key again to finish.";
    /// The description's line, from the type scale.
    const LINE: f32 = 16.0;

    fn full(t: Theme<'static>) -> El {
        FeatureCard::new("c", "Dictation")
            .icon(&icons::CUBE)
            .new_tag(true)
            .tag("Dev", Tone::Neutral)
            .description(LONG)
            .note(LONG)
            .on(true)
            .on_toggle(|s: &mut Mounted, on, _: &mut Tx| s.log.push(if on { "on" } else { "off" }))
            .build(t)
            .w(320.0)
    }

    fn off(t: Theme<'static>) -> El {
        FeatureCard::new("c", "Dictation")
            .description("Short.")
            .on(false)
            .on_toggle(|s: &mut Mounted, on, _: &mut Tx| s.log.push(if on { "on" } else { "off" }))
            .build(t)
            .w(320.0)
    }

    fn locked(t: Theme<'static>) -> El {
        FeatureCard::new("c", "Dictation").disabled(true).on_toggle(|s: &mut Mounted, _, _: &mut Tx| s.log.push("flipped")).build(t).w(320.0)
    }

    #[test]
    fn blocks_feature_card_is_a_group_named_by_its_title_with_one_switch_named_the_same() {
        for t in both() {
            let rt = mount(t, full);
            let card = a11y(&rt, "c").unwrap_or_default();
            assert_eq!((card["role"].clone(), card["name"].clone()), ("group".into(), "Dictation".into()), "{card}");
            assert_eq!(card["description"], LONG, "{card}");
            let switch = a11y(&rt, "c-switch").unwrap_or_default();
            assert_eq!((switch["role"].clone(), switch["name"].clone()), ("switch".into(), "Dictation".into()), "{switch}");
            assert_eq!(states(&rt, "c-switch"), r#"["checked"]"#);
            let n = rt.elements().iter().filter(|e| e.role == "switch").count();
            assert_eq!(n, 1, "one switch in the card");
            for words in ["c-title", "c-description", "c-note"] {
                assert!(a11y(&rt, words).is_none(), "{words} is out of the tree");
            }
            assert!(info(&rt, "c-switch").focusable);
            let rt = mount(t, off);
            assert_eq!(states(&rt, "c-switch"), r#"["unchecked"]"#);
        }
    }

    #[test]
    fn blocks_feature_card_tags_read_as_statuses_new_first() {
        for t in both() {
            let rt = mount(t, full);
            let (new, dev) = (info(&rt, "c-new"), info(&rt, "c-tag0"));
            assert_eq!((new.role, new.label.as_deref()), ("status", Some("New")));
            assert_eq!((dev.role, dev.label.as_deref()), ("status", Some("Dev")));
            assert!(new.rect[0] < dev.rect[0], "New comes before the other tags");
            let ink = t.tone(Tone::Accent);
            assert_eq!((new.fill, new.border_color), (ink.bg, Some(ink.border)));
            let rt = mount(t, off);
            assert!(rt.elements().iter().all(|e| e.role != "status"), "no tags unless asked");
        }
    }

    #[test]
    fn blocks_feature_card_clamps_the_description_to_two_lines_and_the_note_to_three() {
        for t in both() {
            let rt = mount(t, full);
            let (d, n) = (info(&rt, "c-description"), info(&rt, "c-note"));
            assert_eq!(d.rect[3], DESCRIPTION_LINES as f32 * LINE, "two lines of a long description");
            assert_eq!(n.rect[3], NOTE_LINES as f32 * LINE, "three lines of a long note");
            assert_eq!((d.text_color, n.text_color), (Some(t.muted()), Some(t.muted())));
            let rt = mount(t, off);
            assert_eq!(info(&rt, "c-description").rect[3], LINE, "a short one keeps its one line");
            assert!(rt.elements().iter().all(|e| e.key.as_deref() != Some("c-note")), "no note unless given");
        }
    }

    #[test]
    fn blocks_feature_card_looks_like_a_card_with_a_32_point_tile_and_the_switch_at_the_end_of_the_title_line() {
        for t in both() {
            let rt = mount(t, full);
            let (card, tile, switch, title) = (info(&rt, "c"), info(&rt, "c-tile"), info(&rt, "c-switch"), info(&rt, "c-title"));
            assert_eq!((card.fill, card.border_color, card.radius), (t.k.c.bg_base, Some(t.border_muted()), RADIUS.lg));
            assert_eq!((tile.rect[2], tile.rect[3]), (TILE, TILE));
            assert_eq!((tile.rect[0] - card.rect[0], tile.rect[1] - card.rect[1]), (CARD_PAD, CARD_PAD));
            assert!(switch.rect[0] + switch.rect[2] <= card.rect[0] + card.rect[2] - CARD_PAD + 0.5, "the switch stays inside");
            assert!(title.rect[0] + title.rect[2] <= switch.rect[0], "the title ends before the switch");
            let on_title_line = |e: &rune::ElementInfo| (e.rect[1] + e.rect[3] / 2.0 - (title.rect[1] + title.rect[3] / 2.0)).abs() < LINE;
            assert!(on_title_line(&switch));
            assert!(info(&rt, "c-description").rect[1] >= title.rect[1] + title.rect[3], "the description is under the title");
        }
    }

    #[test]
    fn blocks_feature_card_without_an_icon_has_no_tile() {
        let rt = mount(both()[0], off);
        assert!(rt.elements().iter().all(|e| e.key.as_deref() != Some("c-tile")));
    }

    #[test]
    fn blocks_feature_card_a_long_title_truncates_before_the_switch_gives_way() {
        fn view(t: Theme<'static>) -> El {
            FeatureCard::new("c", "A feature whose name is far too long to fit on one line of a narrow card").new_tag(true).on(true).build(t).w(240.0)
        }
        for t in both() {
            let rt = mount(t, view);
            let (card, switch, new) = (info(&rt, "c"), info(&rt, "c-switch"), info(&rt, "c-new"));
            assert!(switch.rect[0] + switch.rect[2] <= card.rect[0] + card.rect[2], "the switch is not pushed out: {switch:?}");
            assert!(new.rect[0] + new.rect[2] <= switch.rect[0], "the tag stays whole before the switch");
            assert!(info(&rt, "c-title").rect[3] < 2.0 * LINE, "one line");
        }
    }

    #[test]
    fn blocks_feature_card_press_hands_over_the_value_it_asks_for() {
        let mut rt = mount(both()[0], off);
        click(&mut rt, "c-switch");
        assert_eq!(rt.state.log, ["on"]);
        let mut rt = mount(both()[0], full);
        click(&mut rt, "c-switch");
        assert_eq!(rt.state.log, ["off"]);
    }

    #[test]
    fn blocks_feature_card_only_the_switch_presses() {
        let mut rt = mount(both()[0], full);
        click(&mut rt, "c-description");
        click(&mut rt, "c-new");
        assert!(rt.state.log.is_empty(), "the words and tags are not a button");
    }

    #[test]
    fn blocks_feature_card_disabled_switch_reads_disabled_and_runs_nothing() {
        for t in both() {
            let mut rt = mount(t, locked);
            let switch = a11y(&rt, "c-switch").unwrap_or_default();
            assert!(switch.to_string().contains("disabled"), "{switch}");
            assert!(!info(&rt, "c-switch").focusable);
            click(&mut rt, "c-switch");
            assert!(rt.state.log.is_empty());
        }
    }

    #[test]
    fn blocks_feature_card_on_toggle_may_come_before_on() {
        fn late(t: Theme<'static>) -> El {
            FeatureCard::new("c", "Late").on_toggle(|s: &mut Mounted, on, _: &mut Tx| s.log.push(if on { "on" } else { "off" })).on(true).build(t)
        }
        let mut rt = mount(both()[0], late);
        click(&mut rt, "c-switch");
        assert_eq!(rt.state.log, ["off"]);
    }
}
