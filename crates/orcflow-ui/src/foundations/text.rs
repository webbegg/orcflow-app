//! Type by role. Six sizes (22, 18, 14, 13, 12, 11); hierarchy comes from a step in size or in
//! colour, never from two styles of one size side by side. Numbers that change in place or
//! stack in a column take [`Theme::tabular`]; mono is for code, paths and commands only.

use rune::{Color, El, TextStyle, text};

use super::Theme;

/// A document's title leading its own full-width column.
pub const HEADLINE: TextStyle = TextStyle::new(22.0, 600.0).lh(28.0).tracking(-0.3);
/// A user-content title (a record's name) and a headline number.
pub const DISPLAY: TextStyle = TextStyle::new(18.0, 600.0).lh(24.0);
/// A row's description and secondary copy.
pub const DESCRIPTION: TextStyle = TextStyle::new(12.0, 440.0).lh(16.0);
/// A section label's line: tighter than a control's, so the label sits close to its card.
const LABEL_LINE: f32 = 16.0;

/// The sizes the type scale allows.
pub const SIZES: [f32; 6] = [22.0, 18.0, 14.0, 13.0, 12.0, 11.0];

/// What a piece of text is, which picks its style and its usual ink.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TextRole {
    /// A document's title leading its column (22/600).
    Headline,
    /// A user-content title, a stat (18/600).
    Display,
    /// A page, pane or modal title (14/500).
    Title,
    /// Reading text: a document, a transcript, a reply (14/400).
    Body,
    /// A heading inside a detail, a list item's title, a button (13, medium).
    Strong,
    /// A row's title, a sidebar item (13).
    Row,
    /// A section label over its card, a row's value (13, medium, 16 line).
    Label,
    /// A row's description, a note, an empty state's hint (12).
    Description,
    /// A list item's meta, a footer, a compact hint (11).
    Meta,
    /// A group's label, a tag (11, medium).
    Group,
    /// A timer, a count that ticks (13, medium, tabular).
    Clock,
    /// Code, paths, commands (mono 12).
    Code,
}

impl TextRole {
    pub const ALL: [TextRole; 12] = [
        TextRole::Headline,
        TextRole::Display,
        TextRole::Title,
        TextRole::Body,
        TextRole::Strong,
        TextRole::Row,
        TextRole::Label,
        TextRole::Description,
        TextRole::Meta,
        TextRole::Group,
        TextRole::Clock,
        TextRole::Code,
    ];

    /// Its name, as the gallery and docs show it.
    pub const fn name(self) -> &'static str {
        match self {
            TextRole::Headline => "Headline",
            TextRole::Display => "Display",
            TextRole::Title => "Title",
            TextRole::Body => "Body",
            TextRole::Strong => "Strong",
            TextRole::Row => "Row",
            TextRole::Label => "Label",
            TextRole::Description => "Description",
            TextRole::Meta => "Meta",
            TextRole::Group => "Group",
            TextRole::Clock => "Clock",
            TextRole::Code => "Code",
        }
    }
}

impl Theme<'_> {
    /// The style of `role`, from the kit's type where it has one.
    pub fn font(self, role: TextRole) -> TextStyle {
        let ty = &self.k.ty;
        match role {
            TextRole::Headline => HEADLINE,
            TextRole::Display => DISPLAY,
            TextRole::Title => ty.body_medium,
            TextRole::Body => ty.body,
            TextRole::Strong => ty.ui_medium,
            TextRole::Row => ty.ui,
            TextRole::Label => ty.ui_medium.lh(LABEL_LINE),
            TextRole::Description => DESCRIPTION,
            TextRole::Meta => ty.small,
            TextRole::Group => ty.small_medium,
            TextRole::Clock => self.tabular(ty.ui_medium),
            TextRole::Code => ty.mono,
        }
    }

    /// The ink `role` usually takes; a view may step it (a row's title muted when disabled).
    pub fn ink(self, role: TextRole) -> Color {
        match role {
            TextRole::Headline | TextRole::Display | TextRole::Title | TextRole::Body | TextRole::Strong | TextRole::Row => self.text(),
            TextRole::Label | TextRole::Description | TextRole::Clock | TextRole::Code => self.muted(),
            TextRole::Meta | TextRole::Group => self.faint(),
        }
    }

    /// `style` with tabular numerals, so digits that change in place or stack stay aligned.
    pub fn tabular(self, style: TextStyle) -> TextStyle {
        style.features("'tnum' 1")
    }

    /// `s` as `role`: its style and its usual ink.
    pub fn typeset(self, role: TextRole, s: impl Into<String>) -> El {
        text(s.into()).font(self.font(role)).color(self.ink(role))
    }
}
