//! Tones: what a badge, a status dot, a banner or a toast says by its colour. Status tones are
//! the kit's state colours; neutral and accent come from its text and surface tokens.
//!
//! Colour never carries meaning alone: a tone always comes with a word or an icon.

use rune::Color;

use super::Theme;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Tone {
    /// Nothing to report: a count, a kind, an idle state.
    #[default]
    Neutral,
    /// New, selected, the screen's one accent.
    Accent,
    /// Done, ready, live.
    Success,
    /// Needs a look: degraded, waiting on the person.
    Warning,
    /// Failed, destructive, armed.
    Danger,
    /// Worth knowing, nothing to do.
    Info,
}

impl Tone {
    pub const ALL: [Tone; 6] = [Tone::Neutral, Tone::Accent, Tone::Success, Tone::Warning, Tone::Danger, Tone::Info];

    pub const fn name(self) -> &'static str {
        match self {
            Tone::Neutral => "Neutral",
            Tone::Accent => "Accent",
            Tone::Success => "Success",
            Tone::Warning => "Warning",
            Tone::Danger => "Danger",
            Tone::Info => "Info",
        }
    }
}

/// A tone's inks: a soft fill, the text and icon on it, and its edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToneInk {
    pub bg: Color,
    pub fg: Color,
    pub border: Color,
    pub icon: Color,
}

/// How strongly the accent tone's fill and edge show its ink: the kit has no soft accent
/// surface, so it is the accent at these strengths.
const ACCENT_FILL: f32 = 0.12;
const ACCENT_EDGE: f32 = 0.32;

impl Theme<'_> {
    pub fn tone(self, tone: Tone) -> ToneInk {
        let c = &self.k.c;
        let state = |s: rune_kit::StateColors| ToneInk { bg: s.bg, fg: s.fg, border: s.border, icon: s.icon };
        match tone {
            Tone::Neutral => ToneInk { bg: c.layer_02, fg: c.text_muted, border: c.border_base, icon: c.icon_muted },
            Tone::Accent => {
                let a = c.text_accent;
                ToneInk { bg: a.alpha(a.a * ACCENT_FILL), fg: a, border: a.alpha(a.a * ACCENT_EDGE), icon: c.icon_accent }
            }
            Tone::Success => state(c.success),
            Tone::Warning => ToneInk { fg: self.p.warning_text, ..state(c.warning) },
            Tone::Danger => state(c.danger),
            Tone::Info => state(c.info),
        }
    }
}
