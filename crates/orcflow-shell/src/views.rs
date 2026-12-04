//! An app's main views ([`AppDef::views`](crate::AppDef::views)): the one open fills the panel
//! while settings are closed, and the sidebar lists them all.

use crate::App;
use crate::def::View;

/// The open view, if the app has any.
pub fn current(s: &App) -> Option<&'static View> {
    let id = (*s.view)?;
    s.def.views.iter().find(|v| v.id == id)
}

/// Opens view `id` of the app, closing settings over it. An id the app has no view for
/// changes nothing.
pub fn open(s: &mut App, id: &str) {
    let Some(view) = s.def.views.iter().find(|v| v.id == id) else { return };
    *s.view = Some(view.id);
    if crate::settings::is_open(s) {
        crate::settings::close(s);
    }
}
