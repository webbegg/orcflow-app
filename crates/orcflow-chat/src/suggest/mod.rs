//! Suggestions while writing: the `@` mention and `/` command lists over the composer (P7c).
//!
//! The pieces are small and pure, the list is rune-kit's `PopupList`, and the app holds the
//! state (D22): which list is open, the highlight and the results. Ported from opencode-rune's
//! composer input (`slash.rs`, the keys and shape of `suggestions/`) and mention search
//! (`mentions/src/search.rs`; MIT, see `NOTICE`) without its suggestion machine, its ranking
//! (`opencode-search`), its pills or its server command lists.
//!
//! - [`trigger`] finds the `@word` or `/word` at the caret and [`Trigger::of`] reads it from the
//!   app's `TextEdit`; [`parse_slash`] splits a command line; [`apply`] and [`apply_edit`] write
//!   a pick into the text as plain `@label ` or `/name `.
//! - [`Item`] is a row's data and [`filter`] ranks the app's items by the query.
//! - [`Debounce`] times the app's own search ([`MENTION_DEBOUNCE`] after the last keystroke) and
//!   drops a stale answer; [`searchable`], [`word`] and [`stale`] are its query rules.
//! - [`route`] turns a key into what the open list does with it, [`step`] moves the highlight;
//!   [`Menu`] is the state an app keeps for its list (the highlight, closed by Escape) and
//!   steers it from the field's keys with them.
//! - [`Suggestions`] draws the list, anchored above the composer's box.
//!
//! ```ignore
//! Composer::new("chat", &s.draft)
//!     .on_edit(|s: &mut App| &mut s.draft)
//!     .on_key(|s: &mut App, ev, tx| s.suggest_key(ev, tx))   // route(ev, s.draft.is_composing())
//!     .build(t)
//! ```
//!
//! Strings under `chat.suggest.*`.

mod debounce;
mod filter;
mod menu;
mod route;
mod trigger;
mod view;

pub use debounce::{Debounce, MENTION_DEBOUNCE, searchable, stale, word};
pub use filter::{Item, filter};
pub use menu::Menu;
pub use route::{Nav, route, step};
pub use trigger::{Kind, Trigger, apply, apply_edit, parse_slash, trigger};
pub use view::{SUGGEST_GAP, SUGGEST_MAX_H, SUGGEST_ROW_H, SUGGEST_ROWS, SUGGEST_W, Suggestions, list_width, row_label};
