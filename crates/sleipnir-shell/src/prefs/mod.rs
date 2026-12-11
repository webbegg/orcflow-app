//! Preferences in the app: the [`Settings`] the window runs with, every change through
//! [`App::change_settings`], a Persist-stage save after the debounce, and a flush on close.

use rune::Tx;
use sleipnir_kernel::{Feature, KernelBuilder};
use sleipnir_settings::Settings;

use crate::App;
use crate::shell::toast;
use crate::tick::stage;

pub struct Prefs;

impl Feature<App> for Prefs {
    fn id(&self) -> &'static str {
        "prefs"
    }

    fn register(&self, b: &mut KernelBuilder<App>) {
        b.schedule(stage::PERSIST, "settings.save", save);
        b.add_close("settings.flush", flush);
    }
}

impl App {
    /// The one way to change preferences: applies `f` and, if anything changed, schedules a save.
    pub fn change_settings(&mut self, f: impl FnOnce(&mut Settings)) {
        let mut next = (*self.settings).clone();
        f(&mut next);
        if next != *self.settings {
            *self.settings = next;
            self.store.touch(self.clock);
        }
    }
}

/// Persist-stage system: writes the file once the debounce is due, and wakes for it.
fn save(s: &mut App, now: f64, tx: &mut Tx) -> bool {
    let result = s.store.poll(&s.settings, now);
    if let Some(due) = s.store.due() {
        crate::tick::wake_in(tx, now, due);
    }
    match result {
        Ok(_) => false,
        Err(e) => {
            let notice = toast::Notice::new(sleipnir_i18n::t!("settings.save_failed")).body(e.to_string());
            toast::show(s, notice.kind(toast::Kind::Error));
            true
        }
    }
}

fn flush(s: &mut App) {
    if let Err(e) = s.store.flush(&s.settings) {
        crate::log::error(format_args!("{}: couldn't save settings: {e}", s.def.id()));
    }
}

/// `App::on_close` / `on_quit`: run the kernel's close hooks (the settings flush among them).
pub fn on_close(s: &mut App) {
    let scheduler = s.kernel.scheduler.clone();
    scheduler.run_close(s);
}

#[cfg(test)]
mod tests;
