//! What the page's terminal holds: a `cargo test` run scrolled up into the history, then a
//! showcase of what a terminal draws (the base colours, the 256-colour cube, true colour, the
//! text attributes, wide and emoji cells), then a prompt with the cursor after it. Made of fixed
//! bytes, so the page is the same every time it is drawn.

/// The test names of the run in the history.
const TESTS: [&str; 24] = [
    "input::terminal_keys_encode_editing",
    "input::terminal_keys_arrows_follow_mode",
    "input::terminal_paste_is_bracketed",
    "input::terminal_mouse_sgr_reports",
    "input::terminal_mouse_x10_reports",
    "rows::terminal_cells_colour_and_weight",
    "rows::terminal_cells_wide_and_emoji",
    "scrollbar::terminal_scrollback_thumb",
    "select::terminal_selection_spans",
    "select::terminal_selection_words",
    "tests::terminal_canned_ansi_gives_cells",
    "tests::terminal_cursor_and_emoji_cells",
    "tests::terminal_modes_follow_program",
    "tests::terminal_resize_reflows",
    "tests::terminal_title_and_bell_events",
    "tests::terminal_hidden_builds_no_snapshot",
    "widget::terminal_keys_f6_is_the_apps",
    "widget::terminal_mouse_sgr_report",
    "widget::terminal_paste_the_chord",
    "widget::terminal_scrollback_drag_bar",
    "widget::terminal_selection_copy",
    "widget::terminal_view_the_cursor",
    "widget::terminal_view_is_named",
    "widget::terminal_view_fits_the_size",
];

/// The line of the run that says how it went: the page selects "68 passed" in it.
pub const RESULT: &str = "test result: ok. 68 passed; 0 failed; 0 ignored";
pub const SELECTED: &str = "68 passed";

/// A row of `n` blocks, each two cells of one background colour from `colour(k)`.
fn blocks(n: u32, colour: impl Fn(u32) -> String) -> String {
    (0..n).map(|k| format!("\x1b[{}m  ", colour(k))).collect::<String>() + "\x1b[0m\r\n"
}

/// The terminal's bytes.
pub fn bytes() -> Vec<u8> {
    let mut out = String::new();
    out.push_str("\x1b[1;32m$\x1b[0m cargo test -p sleipnir-terminal\r\n");
    out.push_str("\x1b[1;32m   Compiling\x1b[0m sleipnir-terminal v0.1.0 (crates/sleipnir-terminal)\r\n");
    out.push_str("\x1b[1;32m    Finished\x1b[0m `test` profile [unoptimized + debuginfo] in 3.21s\r\n");
    out.push_str("\x1b[1;32m     Running\x1b[0m unittests src/lib.rs\r\n");
    for name in TESTS {
        out.push_str(&format!("test {name} ... \x1b[32mok\x1b[0m\r\n"));
    }
    out.push_str("\r\ntest result: \x1b[32mok\x1b[0m. 68 passed; 0 failed; 0 ignored\r\n\r\n");

    out.push_str("\x1b[1;32m$\x1b[0m ./showcase\r\n");
    out.push_str("normal \x1b[31mred \x1b[32mgreen \x1b[33myellow \x1b[34mblue \x1b[35mmagenta \x1b[36mcyan \x1b[37mwhite\x1b[0m\r\n");
    out.push_str("bright \x1b[91mred \x1b[92mgreen \x1b[93myellow \x1b[94mblue \x1b[95mmagenta \x1b[96mcyan \x1b[97mwhite\x1b[0m\r\n");
    // The sixteen as backgrounds, the 256-colour cube (every seventh entry) and a true-colour ramp.
    let base = |k: u32| if k < 8 { format!("{}", 40 + k) } else { format!("{}", 92 + k) };
    out.push_str(&blocks(16, base));
    out.push_str(&blocks(30, |k| format!("48;5;{}", 16 + k * 7)));
    out.push_str(&blocks(30, |k| format!("48;2;{};{};{}", k * 8, 255 - k * 8, 128 + k * 3)));
    out.push_str("\x1b[1mbold\x1b[0m \x1b[2mdim\x1b[0m \x1b[3mitalic\x1b[0m \x1b[4munderline\x1b[0m \x1b[7minverse\x1b[0m \x1b[9mstrike\x1b[0m \x1b[1;3;4;35mall of it\x1b[0m\r\n");
    out.push_str("wide \x1b[36m日本語のテスト\x1b[0m \x1b[33m한국어\x1b[0m  emoji 🚀 ✅ 🎉  accents e\u{301} ñ ü\r\n");
    out.push_str("\x1b[1;32m$\x1b[0m ");
    out.into_bytes()
}
