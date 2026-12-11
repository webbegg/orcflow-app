//! Tree presets: rune-kit's [`Tree`] and [`FileTree`](super::FileTree) on the library's tokens.
//!
//! The kit's tree already is the behaviour (a virtualised outline over a [`TreeModel`] the app
//! keeps: open folders, selection, a keyboard cursor, type-ahead, one focus stop) and the look's
//! structure, so this is thin. [`tree_style`] is the kit's `TreeStyle::from_kit` taken from the
//! [`Theme`] instead of the kit:
//!
//! - **Rows** are the theme's density row height ([`Metrics::row_h`](crate::foundations::Metrics)),
//!   28 compact and 48 comfortable, [`INDENT`] in per level, [`PAD`] from the ends and [`GAP`]
//!   between chevron, icon and label.
//! - **Fills**: the selected row takes `layer3`, as a selected sidebar row does, and a row under
//!   the pointer `layer1`; rows round at the small radius.
//! - **Type**: labels in the row role, in body ink; chevrons in the muted icon ink.
//! - **Guides**: the lines down each level are the quiet border.
//!
//! [`tree`] returns the kit's builder with that style set; [`file_tree`] is the same over a
//! [`FileNode`] model that [`FileTree`](super::FileTree) builds from paths, its rows the node's name and its
//! folder or file icon. The caller adds what is its own (`.on_select(..)`, `.on_open(..)`,
//! `.on_toggle(..)`, `.name(..)`) and builds with the theme's kit.
//!
//! The kit's [`FileNode`], [`TreeStyle`] and [`file_icon`] are re-exported here so a view needs
//! no `rune_kit` of its own.
//!
//! ```ignore
//! // The model: s.files = FileTree::new().key("files").build(paths.iter().map(|p| (p.as_str(), ())));
//! file_tree(t, |s: &App| &s.files, |s: &mut App| &mut s.files)
//!     .on_open(|s: &mut App, path, _| s.open(path))
//!     .name("Files")
//!     .build(s, t.k)
//!     .h(240.0)
//! ```
//!
//! The tree is keyed by its model (`.key("files")`), its rows by their ids (a file tree's are
//! paths) and a row's guides `guide0`, `guide1`…

use rune_kit::TreeItem;
pub use rune_kit::{FileNode, TreeStyle, file_icon};

use crate::foundations::{RADIUS, SPACE, TextRole, Theme};

use super::{Tree, TreeModel, TreeRow};

/// Points each level steps in: a chevron's width, so a child's chevron stands under its
/// parent's label.
pub const INDENT: f32 = SPACE.lg;
/// Space at a row's ends.
pub const PAD: f32 = SPACE.sm;
/// Space between a row's chevron, icon and label.
pub const GAP: f32 = SPACE.xs;

/// The kit's tree style on the library's tokens (see the module).
pub fn tree_style(t: Theme) -> TreeStyle {
    let mut style = TreeStyle::from_kit(t.k)
        .hover(t.p.layer1)
        .gap(GAP)
        .radius(RADIUS.sm)
        .label(t.font(TextRole::Row), t.text(), t.text())
        .chevron_colors(t.p.icon_muted, t.p.icon_muted);
    style.row_height = t.metrics().row_h;
    style.indent = INDENT;
    style.padding = PAD;
    style.guides = true;
    style.guide = t.border_muted();
    style.selected = t.p.layer3;
    style
}

/// The kit's [`Tree`] over the caller's [`TreeModel`], in the library's style (see the module).
/// `get` and `get_mut` find the model and `label` gives a node's name, for typing to jump.
pub fn tree<S: 'static, T: 'static>(
    t: Theme,
    get: impl for<'a> Fn(&'a S) -> &'a TreeModel<T> + 'static,
    get_mut: impl for<'a> Fn(&'a mut S) -> &'a mut TreeModel<T> + 'static,
    label: impl for<'a> Fn(&'a T) -> &'a str + 'static,
) -> Tree<S, T> {
    Tree::new(get, get_mut, label).style(tree_style(t))
}

/// A file tree: [`tree`] over the [`FileNode`]s [`FileTree`](super::FileTree) builds, each row its node's name
/// with its folder or file icon.
pub fn file_tree<S: 'static, D: 'static>(
    t: Theme,
    get: impl for<'a> Fn(&'a S) -> &'a TreeModel<FileNode<D>> + 'static,
    get_mut: impl for<'a> Fn(&'a mut S) -> &'a mut TreeModel<FileNode<D>> + 'static,
) -> Tree<S, FileNode<D>> {
    tree(t, get, get_mut, FileNode::label).row(|node: &FileNode<D>, row: &TreeRow<'_>| TreeItem::file(node, row))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::testing::{a11y, both, click, info, inside};
    use crate::foundations::Density;
    use rune::{Cx, El, Env, Key, KeyEvent, Runtime, col};

    use super::super::FileTree;

    /// The room the tree has in the tests.
    const ROOM: (f32, f32) = (320.0, 240.0);
    /// The files the demo's tree is built from.
    const PATHS: [&str; 4] = ["Cargo.toml", "README.md", "src/lib.rs", "src/main.rs"];

    struct Demo {
        t: Theme<'static>,
        files: TreeModel<FileNode<()>>,
        log: Vec<String>,
    }

    fn view(s: &Demo, _: &mut Cx<Demo>) -> El {
        let tree = file_tree(s.t, |s: &Demo| &s.files, |s: &mut Demo| &mut s.files)
            .on_select(|s: &mut Demo, id, _| s.log.push(format!("select {id}")))
            .on_toggle(|s: &mut Demo, id, open, _| s.log.push(format!("toggle {id} {open}")))
            .name("Files");
        col().size(ROOM.0, ROOM.1).child(tree.build(s, s.t.k).h(ROOM.1))
    }

    fn mounted(t: Theme<'static>) -> Runtime<Demo> {
        let mut files = FileTree::new().key("files").build(PATHS.iter().map(|p| (*p, ())));
        files.set_expanded("src", true);
        files.select("src/lib.rs");
        let mut rt = Runtime::new(Demo { t, files, log: Vec::new() }, view, ROOM, Env::new(t.dark(), 2.0));
        rt.frame(0.0);
        rt.frame(1.0 / 60.0);
        rt
    }

    #[test]
    fn data_tree_style_rows_are_the_density_row_height() {
        for t in both() {
            let (comfortable, compact) = (tree_style(t), tree_style(t.density(Density::Compact)));
            assert_eq!((comfortable.row_height, compact.row_height), (48.0, 28.0));
            assert_eq!(comfortable.row_height, t.metrics().row_h);
            assert_eq!((comfortable.indent, comfortable.padding), (16.0, 8.0));
            assert_eq!((INDENT, PAD, GAP), (SPACE.lg, SPACE.sm, SPACE.xs));
        }
    }

    #[test]
    fn data_tree_style_guides_and_fills_are_the_themes() {
        for t in both() {
            let s = tree_style(t);
            assert!(s.guides);
            assert_eq!(s.guide, t.border_muted());
            assert_eq!(s.selected, t.p.layer3);
            assert_ne!(s.selected, TreeStyle::from_kit(t.k).selected, "not the kit's accent wash");
        }
    }

    #[test]
    fn data_tree_a_mounted_tree_is_a_named_tree_of_treeitems() {
        for t in both() {
            let rt = mounted(t);
            let root = info(&rt, "files");
            assert_eq!((root.role, root.label.as_deref()), ("tree", Some("Files")));
            // Closed top level first: src (open), its two files, then Cargo.toml and README.md.
            let shown = ["src", "src/lib.rs", "src/main.rs", "Cargo.toml", "README.md"];
            let rows: Vec<_> = shown.iter().map(|id| info(&rt, id)).collect();
            for (row, id) in rows.iter().zip(shown) {
                assert_eq!(row.role, "treeitem", "{id}");
                assert_eq!(row.rect[3], t.metrics().row_h, "{id}");
            }
            for w in rows.windows(2) {
                assert_eq!(w[1].rect[1] - w[0].rect[1], t.metrics().row_h, "rows stack at the row height");
            }
        }
    }

    #[test]
    fn data_tree_a_folder_says_whether_it_is_expanded_and_a_file_does_not() {
        let rt = mounted(both()[0]);
        let folder = a11y(&rt, "src").unwrap_or_default().to_string();
        assert!(folder.contains("\"expanded\""), "{folder}");
        let file = a11y(&rt, "src/lib.rs").unwrap_or_default().to_string();
        assert!(!file.contains("expanded"), "{file}");
        assert!(file.contains("\"selected\""), "{file}");
        let other = a11y(&rt, "src/main.rs").unwrap_or_default().to_string();
        assert!(!other.contains("\"selected\""), "{other}");
    }

    #[test]
    fn data_tree_a_press_on_a_folder_closes_it_and_selects_it() {
        let mut rt = mounted(both()[1]);
        click(&mut rt, "src");
        assert_eq!(rt.state.log, ["select src", "toggle src false"]);
        assert!(!rt.state.files.is_expanded("src"));
        assert!(rt.state.files.is_selected("src"));
        assert!(!rt.elements().iter().any(|e| e.key.as_deref() == Some("src/lib.rs") && !e.exiting), "its files are gone");
    }

    #[test]
    fn data_tree_the_arrow_keys_move_the_selection() {
        let mut rt = mounted(both()[0]);
        rt.key(KeyEvent::from(Key::Tab));
        rt.frame(1.0 / 60.0);
        rt.key(KeyEvent::from(Key::Down));
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.files.cursor(), Some("src/main.rs"));
        assert_eq!(rt.state.log, ["select src/main.rs"]);
    }

    #[test]
    fn data_tree_a_row_is_indented_a_level_and_ruled_by_a_guide_per_level() {
        let rt = mounted(both()[0]);
        let file = info(&rt, "src/lib.rs");
        let chevron = |id: &str| inside(&rt, id, "chevron").rect[0];
        assert_eq!(chevron("src/lib.rs") - chevron("src"), INDENT, "one level in");
        assert_eq!(inside(&rt, "src/lib.rs", "guide0").rect[3], file.rect[3], "a guide spans its row");
        let top_guides = rt.elements().into_iter().filter(|e| e.key.as_deref() == Some("guide0")).count();
        assert_eq!(top_guides, 2, "only the two files in src are a level in");
    }

    #[test]
    fn data_tree_returns_the_kits_builder_for_the_caller_to_go_on_with() {
        // A caller's own rows replace the file rows, as on the kit's builder.
        fn plain(s: &Demo, _: &mut Cx<Demo>) -> El {
            let t = tree(s.t, |s: &Demo| &s.files, |s: &mut Demo| &mut s.files, FileNode::label)
                .row(|n: &FileNode<()>, _: &TreeRow<'_>| TreeItem::new(n.name.to_uppercase()))
                .name("Shouting");
            col().size(ROOM.0, ROOM.1).child(t.build(s, s.t.k).h(ROOM.1))
        }
        let t = both()[0];
        let mut files = FileTree::new().key("files").build(PATHS.iter().map(|p| (*p, ())));
        files.expand_all();
        let mut rt = Runtime::new(Demo { t, files, log: Vec::new() }, plain, ROOM, Env::new(false, 2.0));
        rt.frame(0.0);
        rt.frame(1.0 / 60.0);
        assert_eq!(info(&rt, "files").label.as_deref(), Some("Shouting"));
        assert_eq!(info(&rt, "README.md").label.as_deref(), Some("README.MD"));
        assert_eq!(info(&rt, "README.md").rect[3], t.metrics().row_h, "the style stays");
    }
}
