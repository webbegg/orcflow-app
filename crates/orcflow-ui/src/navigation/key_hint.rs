//! KeySequenceHint: the keys of a shortcut pressed in turn ("Ctrl+K Ctrl+S"), as a card.
//!
//! The card lists the keys held so far as keycaps, then each key that can go on with the
//! command it runs, or "…" (muted) when more keys follow. It is the shell's key-sequence card
//! drawn from data: the library knows nothing of chords or the keymap, the app hands over the
//! keycap labels of each chord (`Chord::keycaps_on(platform)`) and the title of each command.
//! Where the card sits on screen, and when it shows, stay the app's: it is a plain surface for
//! a floating layer.
//!
//! ```ignore
//! KeySequenceHint::new("key-sequence")
//!     .held(held.iter().map(|c| c.keycaps_on(platform)))
//!     .next(next.into_iter().map(|(chord, title)| (chord.keycaps_on(platform), title)))
//!     .build(t)
//! ```
//!
//! [`KeySequenceHint::build`] gives `None` while no keys are held: there is nothing to show.
//!
//! The card is a `status` that takes no presses (`inert`); read once, as the keys change. Parts
//! are keyed from the card's `key`: `{key}-card`, `{key}-held` (the keys so far, a
//! `{key}-held-{n}` keycap group per chord),
//! `{key}-keys` (the column of continuations' keys) with a `{key}-key-{n}` row per
//! continuation, and `{key}-names` with a `{key}-name-{n}` line each.

use rune::{El, col, row, text};

use crate::foundations::{Elevation, RADIUS, SPACE, Theme};
use crate::style::UI;
use crate::widgets::keycaps;

/// The card is at least this wide, and at most [`MAX_W`]: its words truncate past that.
pub const MIN_W: f32 = 240.0;
pub const MAX_W: f32 = 420.0;
/// The room between the card's edge and what it holds.
pub const PADDING: f32 = SPACE.md;
/// The card's corners.
pub const CARD_RADIUS: f32 = RADIUS.xl;
/// The keys held, over the continuations: no step of the spacing scale is 10.
pub const SECTION_GAP: f32 = 10.0;
/// Between the keycaps of the keys held, and between one continuation and the next: no step of
/// the spacing scale is 6.
pub const LINE_GAP: f32 = 6.0;
/// A continuation's line: its keycaps (14 tall) and its words (a 16 line) centre in it.
pub const LINE_H: f32 = 16.0;
/// Between the column of keys and the column of what they run.
pub const COLUMN_GAP: f32 = SPACE.lg;
/// What a continuation says while more keys follow.
pub const MORE: &str = "…";

/// What a key that goes on runs: a command's title, or `None` while more keys follow.
type Next = (Vec<String>, Option<String>);

/// `KeySequenceHint::new("key-sequence").held(held).next(next).build(t)`: a card of the keys
/// held and each key that goes on.
pub struct KeySequenceHint {
    key: String,
    held: Vec<Vec<String>>,
    next: Vec<Next>,
}

impl KeySequenceHint {
    pub fn new(key: impl Into<String>) -> Self {
        Self { key: key.into(), held: Vec::new(), next: Vec::new() }
    }

    /// The keys pressed so far, each chord as the labels of its keycaps (`["⌘", "K"]`).
    pub fn held(mut self, chords: impl IntoIterator<Item = Vec<String>>) -> Self {
        self.held = chords.into_iter().collect();
        self
    }

    /// Each key that can go on, as its keycaps, with the title of the command it runs, or
    /// `None` when more keys follow (drawn "…", muted).
    pub fn next(mut self, next: impl IntoIterator<Item = (Vec<String>, Option<String>)>) -> Self {
        self.next = next.into_iter().collect();
        self
    }

    /// The card, or `None` while no keys are held.
    pub fn build(self, t: Theme) -> Option<El> {
        if self.held.is_empty() {
            return None;
        }
        let (p, key) = (t.p, self.key);
        // Each chord's keycaps are keyed from its place: the keycaps' own key would repeat among siblings.
        let so_far = self
            .held
            .iter()
            .enumerate()
            .fold(row().key(format!("{key}-held")).gap(LINE_GAP), |r, (n, caps)| r.child(keycaps(p, caps).key(format!("{key}-held-{n}"))));
        let mut keys = col().key(format!("{key}-keys")).gap(LINE_GAP);
        let mut names = col().key(format!("{key}-names")).gap(LINE_GAP).grow(1.0).shrink().min_w(0.0);
        for (n, (caps, title)) in self.next.into_iter().enumerate() {
            keys = keys.child(row().key(format!("{key}-key-{n}")).h(LINE_H).center_y().child(keycaps(p, &caps)));
            let (name, ink) = title.map_or_else(|| (MORE.to_owned(), p.muted), |title| (title, p.text));
            names = names.child(text(name).key(format!("{key}-name-{n}")).font(UI).color(ink).truncate());
        }
        let card = col()
            .key(format!("{key}-card"))
            .inert()
            .role("status")
            .min_w(MIN_W)
            .max_w(MAX_W)
            .padding(PADDING)
            .gap(SECTION_GAP)
            .radius(CARD_RADIUS)
            .fill(p.bg_base)
            .child(so_far)
            .child(row().gap(COLUMN_GAP).child(keys).child(names));
        Some(t.elevate(card, Elevation::Overlay))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::testing::{a11y, both, info, inside, mount};

    fn caps(keys: &[&str]) -> Vec<String> {
        keys.iter().map(|k| (*k).to_owned()).collect()
    }

    fn one_held(t: Theme<'static>) -> El {
        KeySequenceHint::new("seq")
            .held([caps(&["Ctrl", "K"])])
            .next([(caps(&["Ctrl", "S"]), Some("Open settings".to_owned())), (caps(&["T"]), Some("Choose theme".to_owned())), (caps(&["M"]), None)])
            .build(t)
            .unwrap_or_else(rune::el)
    }

    fn two_held(t: Theme<'static>) -> El {
        KeySequenceHint::new("seq")
            .held([caps(&["Ctrl", "K"]), caps(&["M"])])
            .next([(caps(&["L"]), Some("Language".to_owned()))])
            .build(t)
            .unwrap_or_else(rune::el)
    }

    fn long(t: Theme<'static>) -> El {
        let title = "A command whose title is far too long to fit a card of this width, however wide it grows";
        KeySequenceHint::new("seq")
            .held([caps(&["Ctrl", "K"])])
            .next([(caps(&["Ctrl", "S"]), Some(title.to_owned()))])
            .build(t)
            .unwrap_or_else(rune::el)
    }

    fn has(rt: &rune::Runtime<crate::elements::testing::Mounted>, key: &str) -> bool {
        rt.elements().iter().any(|e| e.key.as_deref() == Some(key))
    }

    #[test]
    fn navigation_key_hint_is_none_while_no_keys_are_held() {
        for t in both() {
            assert!(KeySequenceHint::new("seq").build(t).is_none());
            assert!(KeySequenceHint::new("seq").next([(caps(&["S"]), None)]).build(t).is_none());
        }
    }

    #[test]
    fn navigation_key_hint_keys_every_part_from_its_key() {
        for t in both() {
            let rt = mount(t, one_held);
            for key in
                ["seq-card", "seq-held", "seq-keys", "seq-key-0", "seq-key-1", "seq-key-2", "seq-names", "seq-name-0", "seq-name-1", "seq-name-2"]
            {
                assert!(has(&rt, key), "{key}");
            }
            assert!(!has(&rt, "seq-key-3") && !has(&rt, "seq-name-3"));
            let two = mount(t, two_held);
            assert!(has(&two, "seq-key-0") && !has(&two, "seq-key-1"));
        }
    }

    #[test]
    fn navigation_key_hint_card_is_a_240_to_420_status_of_12_pt_padding_and_10_pt_corners() {
        for t in both() {
            let rt = mount(t, one_held);
            let card = info(&rt, "seq-card");
            assert_eq!((card.role, card.inert), ("status", true));
            assert_eq!((card.radius, card.inset), (RADIUS.xl, [SPACE.md; 4]));
            assert_eq!((card.radius, card.inset[0]), (10.0, 12.0));
            assert_eq!(card.fill, t.p.bg_base);
            assert_eq!(card.rect[2], MIN_W, "short words: the least width");
            let wide = mount(t, long);
            let (card, name) = (info(&wide, "seq-card"), info(&wide, "seq-name-0"));
            assert!((MIN_W..=MAX_W).contains(&card.rect[2]), "{}", card.rect[2]);
            assert!(name.rect[0] + name.rect[2] <= card.rect[0] + card.rect[2] - PADDING + 0.5, "long words truncate inside the card");
        }
        assert_ne!(both()[0].p.bg_base, both()[1].p.bg_base, "the fill follows the theme");
    }

    #[test]
    fn navigation_key_hint_lists_the_keys_held_then_each_key_that_goes_on() {
        for t in both() {
            let rt = mount(t, one_held);
            let (held, keys, names) = (info(&rt, "seq-held"), info(&rt, "seq-keys"), info(&rt, "seq-names"));
            assert!(held.rect[1] < keys.rect[1], "the keys held lead");
            assert!(keys.rect[0] < names.rect[0], "keys, then what they run");
            assert_eq!(keys.rect[0], held.rect[0], "both start at the padding");
            for n in 0..3 {
                let (key, name) = (info(&rt, &format!("seq-key-{n}")), info(&rt, &format!("seq-name-{n}")));
                assert_eq!(key.rect[3], LINE_H);
                assert_eq!(key.rect[1], name.rect[1], "a key sits on the line of its words: {n}");
            }
            let (a, b) = (info(&rt, "seq-key-0"), info(&rt, "seq-key-1"));
            assert_eq!(b.rect[1] - (a.rect[1] + a.rect[3]), LINE_GAP);
            assert_eq!(info(&rt, "seq-held").rect[3], 14.0, "a keycap is 14 tall");
            assert_eq!(inside(&rt, "seq-held", "seq-held-0").rect[3], 14.0);
        }
    }

    #[test]
    fn navigation_key_hint_two_held_chords_sit_in_one_row() {
        let rt = mount(both()[0], two_held);
        let held = info(&rt, "seq-held");
        let chords = [info(&rt, "seq-held-0"), info(&rt, "seq-held-1")];
        assert!(chords.iter().all(|c| c.path.starts_with(&held.path)));
        assert!(chords[0].rect[0] + chords[0].rect[2] + LINE_GAP <= chords[1].rect[0] + 0.5, "one after the other, {LINE_GAP} apart");
        assert_eq!(chords[0].rect[1], chords[1].rect[1]);
    }

    #[test]
    fn navigation_key_hint_names_ink_in_text_and_the_more_dots_in_muted() {
        for t in both() {
            let rt = mount(t, one_held);
            for (n, (text, ink)) in [("Open settings", t.p.text), ("Choose theme", t.p.text), (MORE, t.p.muted)].into_iter().enumerate() {
                let name = info(&rt, &format!("seq-name-{n}"));
                assert_eq!((name.text.as_deref(), name.text_color), (Some(text), Some(ink)), "{n}");
            }
            assert_ne!(t.p.text, t.p.muted);
        }
    }

    #[test]
    fn navigation_key_hint_the_card_is_read_once_as_a_status() {
        let rt = mount(both()[0], one_held);
        assert!(a11y(&rt, "seq-card").is_some_and(|n| n["role"] == "status"));
    }

    #[test]
    fn navigation_key_hint_sizes_are_tokens() {
        assert_eq!((PADDING, CARD_RADIUS, COLUMN_GAP), (SPACE.md, RADIUS.xl, SPACE.lg));
        assert_eq!(LINE_H, UI.line_px(), "a continuation is one line of words");
    }
}
