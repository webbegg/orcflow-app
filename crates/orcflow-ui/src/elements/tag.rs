//! Tag: a small tinted label that names a kind or a state ("Beta", "Failed"), never pressable
//! (hex's `tone_tag`). For a live state, with a dot, use a [`StatusPill`](super::StatusPill);
//! for a count, rune-kit's [`Badge`](rune_kit::Badge).

use rune::{El, Icon, icon, row, text};

use crate::foundations::{RADIUS, SPACE, TextRole, Theme, Tone};

/// A tag's height.
pub const TAG_H: f32 = 18.0;
/// A tag's sides: its label sits closer to the edge than a button's.
const TAG_PX: f32 = 6.0;
/// The line of a tag's label, centred in its height.
const TAG_LINE: f32 = 12.0;
/// A tag's leading icon.
const TAG_ICON: f32 = 12.0;

/// `Tag::new("Beta").tone(Tone::Accent).build(t)`: the tone's soft fill, hairline edge and
/// ink, 11 pt medium on 2 pt corners. Read as a status: its label is its name.
pub struct Tag {
    label: String,
    tone: Tone,
    icon: Option<&'static Icon>,
}

impl Tag {
    pub fn new(label: impl Into<String>) -> Self {
        Self { label: label.into(), tone: Tone::Neutral, icon: None }
    }

    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// A 12 pt icon before the label, in the tone's icon ink.
    pub fn icon(mut self, i: &'static Icon) -> Self {
        self.icon = Some(i);
        self
    }

    pub fn build(self, t: Theme) -> El {
        let ink = t.tone(self.tone);
        let mut e = row()
            .role("status")
            .label(self.label.clone())
            .h(TAG_H)
            .px(TAG_PX)
            .gap(SPACE.xs)
            .center()
            .radius(RADIUS.xs)
            .fill(ink.bg)
            .border(t.hair, ink.border);
        if let Some(i) = self.icon {
            e = e.child(icon(i, TAG_ICON).key("icon").color(ink.icon).a11y_hidden());
        }
        e.child(text(self.label).key("label").font(t.font(TextRole::Group).lh(TAG_LINE)).color(ink.fg).a11y_hidden())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::testing::{both, info, inside, mount};

    #[test]
    fn elements_tag_wears_its_tone_and_reads_as_a_status() {
        fn view(t: Theme<'static>) -> El {
            rune::col().children(Tone::ALL.map(|x| Tag::new(x.name()).tone(x).build(t).key(x.name())))
        }
        for t in both() {
            let rt = mount(t, view);
            for x in Tone::ALL {
                let (tag, ink) = (info(&rt, x.name()), t.tone(x));
                assert_eq!((tag.role, tag.label.as_deref()), ("status", Some(x.name())));
                assert_eq!((tag.rect[3], tag.fill, tag.border_color), (TAG_H, ink.bg, Some(ink.border)), "{}", x.name());
                assert_eq!(inside(&rt, x.name(), "label").text_color, Some(ink.fg));
            }
        }
    }
}
