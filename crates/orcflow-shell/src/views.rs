//! An app's main views ([`AppDef::views`](crate::AppDef::views)): the one open fills the panel
//! while settings are closed, and the sidebar lists them all, under their groups' headings.

use crate::App;
use crate::def::View;

/// The open view, if the app has any.
pub fn current(s: &App) -> Option<&'static View> {
    let id = (*s.view)?;
    s.def.views.iter().find(|v| v.id == id)
}

/// Opens view `id` of the app, closing settings over it and unfolding its group in the
/// sidebar, so its row shows. An id the app has no view for changes nothing.
pub fn open(s: &mut App, id: &str) {
    let Some(view) = s.def.views.iter().find(|v| v.id == id) else { return };
    *s.view = Some(view.id);
    if let Some(group) = view.group
        && s.sidebar_folded.contains(&group.id)
    {
        s.sidebar_folded.retain(|g| *g != group.id);
    }
    if crate::settings::is_open(s) {
        crate::settings::close(s);
    }
}

/// Folds view group `id` in the sidebar, or unfolds it.
pub fn toggle_group(s: &mut App, id: &'static str) {
    if s.sidebar_folded.contains(&id) {
        s.sidebar_folded.retain(|g| *g != id);
    } else {
        s.sidebar_folded.push(id);
    }
}
