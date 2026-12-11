//! The elements pages: buttons, tags and status, keys, avatars and chips.

pub mod buttons;
pub mod identity;
pub mod keys;
pub mod status;

use rune::{El, col, row};
use sleipnir_ui::foundations::{SPACE, TextRole, Theme};

/// The label column of a [`specimen`] row.
const LABEL_W: f32 = 112.0;

/// One row of a section: what it shows, then the pieces, `SPACE.md` apart.
pub fn specimen(t: Theme, key: &str, label: &str, items: Vec<El>) -> El {
    row()
        .key(key.to_owned())
        .w_full()
        .gap(SPACE.lg)
        .center_y()
        .child(t.typeset(TextRole::Description, label).key("specimen-label").w(LABEL_W))
        .child(row().key("specimen-items").flex_wrap().gap(SPACE.md).center_y().grow(1.0).children(items))
}

/// Specimen rows stacked `SPACE.md` apart.
pub fn specimens(key: &str, rows: Vec<El>) -> El {
    col().key(key.to_owned()).w_full().gap(SPACE.md).children(rows)
}
