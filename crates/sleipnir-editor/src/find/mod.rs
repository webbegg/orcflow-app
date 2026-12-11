//! Find in a text, and the find bar (S18, D23).
//!
//! Three pieces, each used on its own:
//!
//! - [`Find`] (module `model`): what the app holds for a search: the query, its matches in a
//!   text as byte ranges (case-folded through rune-kit's `search::Fold`, capped at
//!   [`FIND_MAX`]) and the active one, which steps forward and back with wrap and stays near
//!   where it was when the query or the text changes. It is plain data: the code view takes
//!   `find.shared()` (the matches, not copied) and `find.active()` as they are.
//! - [`opens`] and [`route`] (module `keys`): the key that opens the bar (the primary modifier
//!   with F) and what a key means to the open bar (Enter, Shift+Enter, Escape, and which of
//!   them go on when held), both pure.
//! - [`FindBar`] (module `bar`): the 32 pt bar that floats at the top trailing corner of what
//!   it searches, ported from opencode-rune's `opencode-code-view` (MIT, see `NOTICE`) with its
//!   session model cut.
//!
//! The app wires them: its key handler opens the bar on [`opens`] (focusing the field, through
//! [`FindBar::focus`], when it is open already); a change of the field's text runs
//! `Find::set_query` and scrolls the view to `active_range`; the bar's `on_step` calls
//! `Find::step` and scrolls too; `on_close` drops the bar and gives focus back to the view. The
//! bar's direction follows the locale; the code it searches never mirrors.

mod bar;
mod keys;
mod model;

use rune::Direction;

pub use bar::{BAR_H, FIELD_W, FindBar, count_label};
pub use keys::{Route, opens, route};
pub use model::{FIND_MAX, Find};

/// The direction a bar lays out in for a locale that runs right to left (`rtl`): its magnifier
/// first, so the first part is on the right and its trailing corner is the left.
pub(crate) const fn flow(rtl: bool) -> Direction {
    if rtl { Direction::Rtl } else { Direction::Ltr }
}

/// Whether the locale in use runs right to left: the probe `FindBar::build` hands to
/// `build_in(t, rtl)`, which tests call with either value.
pub(crate) fn rtl() -> bool {
    sleipnir_i18n::direction() == sleipnir_i18n::Direction::Rtl
}

#[cfg(test)]
mod tests;
