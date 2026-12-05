//! Spacing: a 4 pt scale, two rails per page side, and the row heights of each [`Density`].
//!
//! Every gap, padding and margin is a step of [`SPACE`]. A page has two rails per side: the
//! card edge (`gutter - row_px`) and the text rail (`gutter`), where titles, section labels,
//! row text and modal footers all start. Cards hang `row_px` past the text rail so the text of
//! their rows lands on it.

/// The spacing scale, in points: 4 pt base, plus 2 for a title over its own description.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Space {
    /// 2: a title to its description, a row to the next in a tight list.
    pub xxs: f32,
    /// 4: an icon to its badge, chips in a row.
    pub xs: f32,
    /// 8: an icon to its label, a section label to its card, controls in a row.
    pub sm: f32,
    /// 12: a list column to its detail, a dock to the window edge.
    pub md: f32,
    /// 16: a row's text inside its card, a modal's blocks.
    pub lg: f32,
    /// 24: sections on a page, a detail card's padding.
    pub xl: f32,
    /// 32: the text rail.
    pub xxl: f32,
    /// 48: a page's top room, an empty state off the top.
    pub xxxl: f32,
}

pub const SPACE: Space = Space { xxs: 2.0, xs: 4.0, sm: 8.0, md: 12.0, lg: 16.0, xl: 24.0, xxl: 32.0, xxxl: 48.0 };

impl Space {
    /// Every step, smallest first.
    pub const fn steps(self) -> [f32; 8] {
        [self.xxs, self.xs, self.sm, self.md, self.lg, self.xl, self.xxl, self.xxxl]
    }
}

/// How tall rows stand. Settings and forms are comfortable; lists, menus and sidebars that
/// people scan are compact.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Density {
    /// 28 pt rows: menus, sidebars, dense lists, palettes.
    Compact,
    /// 48 pt rows: settings, forms, cards of choices.
    #[default]
    Comfortable,
}

impl Density {
    pub const fn metrics(self) -> Metrics {
        match self {
            Density::Compact => COMPACT,
            Density::Comfortable => METRICS,
        }
    }
}

/// A page's measurements at one density. Rails and widths are the same at both; only the row
/// heights change.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Metrics {
    /// The text rail: a page's titles, section labels and row text start here.
    pub gutter: f32,
    /// A row's text inset inside its card, and how far cards hang past the rail.
    pub row_px: f32,
    /// Between sections on a page.
    pub section_gap: f32,
    /// A section label to its card.
    pub label_gap: f32,
    /// A page or pane header.
    pub header_h: f32,
    /// A one-line row.
    pub row_h: f32,
    /// A row with a title and a description under it.
    pub row_h_described: f32,
    /// A two-line list item.
    pub item_h: f32,
    /// A push button, a field, a select.
    pub control_h: f32,
    /// A leading icon, and its column (icon + gap) in rows.
    pub icon: f32,
    pub icon_lead: f32,
    /// A list column beside its detail, and the gap between them.
    pub list_w: f32,
    pub split_gap: f32,
    /// A detail card's padding on every side.
    pub detail_pad: f32,
    /// The measure of centred copy: empty states, option cards.
    pub copy_w: f32,
}

/// Comfortable metrics: the default.
pub const METRICS: Metrics = Metrics {
    gutter: SPACE.xxl,
    row_px: SPACE.lg,
    section_gap: SPACE.xl,
    label_gap: SPACE.sm,
    header_h: 52.0,
    row_h: 48.0,
    row_h_described: 60.0,
    item_h: 52.0,
    control_h: 28.0,
    icon: 16.0,
    icon_lead: 28.0,
    list_w: 320.0,
    split_gap: SPACE.md,
    detail_pad: SPACE.xl,
    copy_w: 280.0,
};

/// Compact metrics: comfortable's rails with shorter rows.
pub const COMPACT: Metrics = Metrics { header_h: 48.0, row_h: 28.0, row_h_described: 40.0, item_h: 40.0, ..METRICS };

// The card edge sits on the scale, and the text rail is the card edge plus a row's inset.
const _: () = assert!(METRICS.gutter - METRICS.row_px == SPACE.lg);
const _: () = assert!(COMPACT.gutter == METRICS.gutter && COMPACT.row_px == METRICS.row_px);
