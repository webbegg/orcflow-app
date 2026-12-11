use std::sync::Mutex;

use rune::Tx;
use sleipnir_kernel::{Feature, KernelBuilder};

use crate::testing::*;
use crate::{App, AppDef};

/// What the hook below heard, in order.
static HEARD: Mutex<Vec<bool>> = Mutex::new(Vec::new());

struct Watcher;

impl Feature<App> for Watcher {
    fn id(&self) -> &'static str {
        "watcher"
    }

    fn register(&self, b: &mut KernelBuilder<App>) {
        b.add_visibility("watcher.visibility", |_: &mut App, shown: bool, _: &mut Tx| {
            HEARD.lock().unwrap_or_else(|e| e.into_inner()).push(shown);
        });
    }
}

static WATCHED: AppDef = AppDef { features: &[&Watcher], ..BASE };

#[test]
fn visibility_hooks_run() {
    let mut rt = runtime_for(App::new(&WATCHED), true);
    rt.update(|s, tx| crate::tick::on_visibility(s, false, tx));
    rt.update(|s, tx| crate::tick::on_visibility(s, true, tx));
    assert_eq!(*HEARD.lock().unwrap_or_else(|e| e.into_inner()), [false, true]);
}
