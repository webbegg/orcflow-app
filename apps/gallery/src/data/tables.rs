//! Tables & trees.
//!
//! A table with a sorted column and a selected row, a file tree with a folder open and a file
//! selected, and a sortable list, each in a card, at the compact density a list people scan
//! takes. The kit's pieces keep their state in the app's: the gallery keeps theirs in a kernel
//! slot ([`TABLES`]) its [`Tables`] feature registers, so the page is live: a header sorts, a row
//! selects, a folder opens and a task moves.

use rune::{Cx, El, col, el, row};
use sleipnir_kernel::{Feature, KernelBuilder, Slot};
use sleipnir_shell::App;
use sleipnir_ui::data::sortable::{SortableMove, sortable_items, sortable_list};
use sleipnir_ui::data::table::{Align, Cell, SortDir, table};
use sleipnir_ui::data::tree::{FileNode, file_tree};
use sleipnir_ui::data::{FileTree, SortableState, TableColumn, TableState, TreeModel};
use sleipnir_ui::foundations::{Density, RADIUS, SPACE, TextRole, Theme};
use sleipnir_ui::palette::Pal;
use std::borrow::Cow;

use crate::page::{page, section};

/// The table card's width.
const TABLE_W: f32 = 560.0;
/// An outline's or a list's card width.
const CARD_W: f32 = 272.0;
/// The room round a tree's or a list's rows inside their card.
const CARD_PAD: f32 = SPACE.xs;

/// What the table lists: a file's name, its kind, its size (in bytes, and as shown) and when it
/// changed, by name.
const FILES: [(&str, &str, u32, &str, &str); 5] = [
    ("Cargo.toml", "Manifest", 1_229, "1.2 KB", "Today"),
    ("README.md", "Markdown", 8_602, "8.4 KB", "Yesterday"),
    ("lib.rs", "Rust", 15_667, "15.3 KB", "Today"),
    ("main.rs", "Rust", 2_048, "2.0 KB", "Monday"),
    ("notes.md", "Markdown", 640, "640 B", "Nov 28"),
];
/// The row the table shows selected.
const SELECTED_ROW: &str = "main.rs";

/// The paths the tree is built from.
const PATHS: [&str; 6] = ["Cargo.toml", "README.md", "docs/guide.md", "src/lib.rs", "src/main.rs", "src/ui/mod.rs"];
/// The folder the tree shows open, and the file it shows selected.
const OPEN_FOLDER: &str = "src";
const SELECTED_FILE: &str = "src/lib.rs";

/// What the sortable list holds: an id, a title and a meta.
const TASKS: [(&str, &str, Option<&str>); 4] = [
    ("spec", "Write the spec", Some("Mon")),
    ("patch", "Review the patch", None),
    ("goldens", "Update the goldens", Some("Wed")),
    ("ship", "Ship it", Some("Fri")),
];

/// The page's kit state: the table's sort and selection and its rows in that sort, the tree's
/// open folders and selection, the sortable list's gesture and its tasks' order.
pub struct TablesState {
    table: TableState,
    /// The `i`th row shown is `FILES[rows[i]]`. Kept beside the table's state, not read from
    /// it: the kit takes that state out while a press works out which row it hit.
    rows: Vec<usize>,
    files: TreeModel<FileNode<()>>,
    sort: SortableState,
    tasks: Vec<usize>,
}

impl Default for TablesState {
    /// Sorted by name with `main.rs` selected; `src` open with `src/lib.rs` selected.
    fn default() -> Self {
        let mut table = TableState::new().key("tables-table");
        table.set_sort("name", SortDir::Ascending);
        table.select(SELECTED_ROW);
        let mut files = FileTree::new().key("tables-files").build(PATHS.iter().map(|p| (*p, ())));
        files.set_expanded(OPEN_FOLDER, true);
        files.select(SELECTED_FILE);
        let rows = order("name", SortDir::Ascending);
        Self { table, rows, files, sort: SortableState::default(), tasks: (0..TASKS.len()).collect() }
    }
}

pub static TABLES: Slot<TablesState> = Slot::new();

/// The page's feature: its state's slot.
pub struct Tables;

impl Feature<App> for Tables {
    fn id(&self) -> &'static str {
        "gallery.tables"
    }

    fn register(&self, b: &mut KernelBuilder<App>) {
        b.register_slot(&TABLES);
    }
}

fn state(s: &App) -> &TablesState {
    s.kernel.slots.get(&TABLES)
}

fn state_mut(s: &mut App) -> &mut TablesState {
    s.kernel.slots.get_mut(&TABLES)
}

/// The table's rows sorted by `column`: the `i`th row shown is `FILES[order[i]]`.
fn order(column: &str, dir: SortDir) -> Vec<usize> {
    let mut order: Vec<usize> = (0..FILES.len()).collect();
    match column {
        "kind" => order.sort_by_key(|&i| (FILES[i].1, FILES[i].0)),
        "size" => order.sort_by_key(|&i| FILES[i].2),
        _ => order.sort_by_key(|&i| FILES[i].0.to_lowercase()),
    }
    if dir == SortDir::Descending {
        order.reverse();
    }
    order
}

/// The row shown `i`th.
fn file(s: &App, i: usize) -> (&'static str, &'static str, u32, &'static str, &'static str) {
    FILES[state(s).rows.get(i).copied().unwrap_or(i)]
}

/// Moves a task where the list dropped it.
fn moved(s: &mut App, mv: SortableMove) {
    let tasks = &mut state_mut(s).tasks;
    if mv.from_index < tasks.len() {
        let task = tasks.remove(mv.from_index);
        tasks.insert(mv.to_index.min(tasks.len()), task);
    }
}

/// A mock panel the piece sits in: the page's surface with a hairline edge.
fn card(t: Theme, key: &str, w: f32, content: El) -> El {
    el().key(key.to_owned()).w(w).radius(RADIUS.lg).fill(t.k.c.bg_base).border(t.hair, t.border_muted()).clip_rounded(RADIUS.lg).child(content)
}

fn files_table(s: &App, t: Theme) -> El {
    let m = t.metrics();
    let rows = FILES.len() as f32 * m.row_h;
    let table =
        table(t, |s: &App| &state(s).table, |s: &mut App| &mut state_mut(s).table, |_: &App| FILES.len(), |s: &App, i| Cow::Borrowed(file(s, i).0))
            .column(TableColumn::new("name", "Name").flex(2.0).min(120.0).sortable())
            .column(TableColumn::new("kind", "Kind").width(96.0).sortable())
            .column(TableColumn::new("size", "Size").width(88.0).align(Align::End).sortable())
            .column(TableColumn::new("modified", "Modified").width(104.0))
            .on_sort(|s: &mut App, column, dir, _| state_mut(s).rows = order(column, dir))
            .cell(|s: &App, i, column| {
                let (name, kind, _, size, modified) = file(s, i);
                match column {
                    "name" => Cell::text(name),
                    "kind" => Cell::text(kind).muted(),
                    "size" => Cell::text(size).mono(),
                    _ => Cell::text(modified).muted(),
                }
            })
            .name("Files")
            .build(s, t.k)
            .h(m.control_h + rows);
    card(t, "tables-table-card", TABLE_W, table)
}

fn outline(s: &App, t: Theme) -> El {
    let tree = file_tree(t, |s: &App| &state(s).files, |s: &mut App| &mut state_mut(s).files).name("Project files");
    let rows = (PATHS.len() + 1) as f32 * t.metrics().row_h;
    card(t, "tables-tree-card", CARD_W, col().w_full().padding(CARD_PAD).child(tree.build(s, t.k).h(rows)))
}

fn tasks(s: &App, t: Theme) -> El {
    let st = state(s);
    let list = sortable_list::<App>("tables-tasks")
        .label("Tasks")
        .items(sortable_items(t, st.tasks.iter().filter_map(|&i| TASKS.get(i).copied())))
        .state(&st.sort, |s: &mut App| &mut state_mut(s).sort)
        .on_move(moved)
        .build(t.k);
    card(t, "tables-tasks-card", CARD_W, col().w_full().padding(CARD_PAD).child(list))
}

/// A card under its caption.
fn captioned(t: Theme, key: &str, caption: &str, card: El) -> El {
    col().key(key.to_owned()).gap(SPACE.sm).child(t.typeset(TextRole::Description, caption).key(format!("{key}-caption"))).child(card)
}

pub fn page_view(s: &App, p: &Pal, cx: &mut Cx<App>, _layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx).density(Density::Compact);
    let outline = row()
        .key("tables-outline")
        .w_full()
        .gap(SPACE.lg)
        .child(captioned(t, "tables-tree", "File tree: a folder open, a file selected", outline(s, t)))
        .child(captioned(t, "tables-sortable", "Sortable list: drag a row, or lift it with Space", tasks(s, t)));
    page(
        t,
        "tables",
        "Tables & trees",
        "rune-kit's table, tree and sortable list, on our tokens.",
        vec![section(t, "section-table", "Table", files_table(s, t)), section(t, "section-outline", "Trees and lists", outline)],
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::DEF;
    use rune::Runtime;
    use sleipnir_shell::testing::{click, runtime_for, shown};
    use sleipnir_shell::views;

    fn opened() -> Runtime<App> {
        let mut rt = runtime_for(App::new(&DEF), true);
        rt.update(|s, _| views::open(s, "tables"));
        rt.frame(0.0);
        rt
    }

    fn states_of(rt: &Runtime<App>, key: &str) -> String {
        rt.accessibility_json()
            .to_string()
            .split(&format!("\"key\":\"{key}\""))
            .nth(1)
            .map(|rest| rest.chars().take(160).collect())
            .unwrap_or_default()
    }

    #[test]
    fn gallery_tables_page_shows_a_table_a_tree_and_a_list() {
        let rt = opened();
        for key in ["tables-table", "tables-files", "tables-tasks", "main.rs", "src", "src/lib.rs", "tables-tasks-item-spec"] {
            assert!(shown(&rt, key), "{key} on the page");
        }
        assert!(states_of(&rt, "main.rs").contains("selected"), "{}", states_of(&rt, "main.rs"));
        assert!(states_of(&rt, "src").contains("expanded"), "{}", states_of(&rt, "src"));
        assert!(states_of(&rt, "src/lib.rs").contains("selected"), "{}", states_of(&rt, "src/lib.rs"));
    }

    #[test]
    fn gallery_tables_page_is_live_a_row_selects_a_header_sorts_a_folder_closes() {
        let mut rt = opened();
        click(&mut rt, "lib.rs");
        assert!(states_of(&rt, "lib.rs").contains("selected"), "{}", states_of(&rt, "lib.rs"));
        assert!(!states_of(&rt, "main.rs").contains("selected"));
        let top = |rt: &Runtime<App>| file(&rt.state, 0).0;
        click(&mut rt, "size");
        let first = top(&rt);
        click(&mut rt, "size");
        assert_eq!((first, top(&rt)), ("notes.md", "lib.rs"), "smallest first, then biggest");
        assert!(states_of(&rt, "lib.rs").contains("selected"), "the selection follows its row");
        click(&mut rt, "src");
        assert!(!shown(&rt, "src/lib.rs"), "the open folder closed");
    }

    #[test]
    fn gallery_tables_page_a_task_moves_where_it_is_dropped() {
        let mut rt = opened();
        rt.update(|s, _| moved(s, SortableMove { item_id: "spec".into(), from_group: None, from_index: 0, to_group: None, to_index: 2 }));
        rt.frame(0.0);
        assert_eq!(rt.state.kernel.slots.get(&TABLES).tasks, [1, 2, 0, 3]);
        let y = |key: &str| rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key)).map(|e| e.rect[1]).unwrap_or_default();
        assert!(y("tables-tasks-item-spec") > y("tables-tasks-item-goldens"), "drawn in the new order");
    }
}
