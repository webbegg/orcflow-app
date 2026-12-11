//! Toasts & states.

use rune::{Cx, El, Tx, col, row};
use sleipnir_shell::App;
use sleipnir_ui::feedback::copied::CopiedTick;
use sleipnir_ui::feedback::permission::{Permission, PermissionControl};
use sleipnir_ui::feedback::tip::Tip;
use sleipnir_ui::feedback::toast::ToastCard;
use sleipnir_ui::foundations::{SPACE, TextRole, Theme, Tone};
use sleipnir_ui::palette::Pal;

use crate::elements::{specimen, specimens};
use crate::page::{page, section};

/// A press the gallery ignores: the specimens show how a piece looks, not what it does.
fn nop(_: &mut App, _: &mut Tx) {}

/// The width of a tip specimen.
const TIP_W: f32 = 420.0;

/// A permission's state, named under its control.
fn permission(t: Theme, state: Permission) -> El {
    let name = format!("{state:?}");
    let key = format!("permission-{}", name.to_lowercase());
    col()
        .key(key.clone())
        .gap(SPACE.sm)
        .items_center()
        .child(PermissionControl::new(format!("{key}-control"), state).on_press(nop).build(t))
        .child(t.typeset(TextRole::Meta, name).key("state-name"))
}

pub fn page_view(_: &App, p: &Pal, cx: &mut Cx<App>, _layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    let toasts = specimens(
        "toast-rows",
        vec![
            specimen(t, "toast-plain", "Plain", vec![ToastCard::new("toast-plain-card", "Link copied").on_dismiss(nop).build(t)]),
            specimen(
                t,
                "toast-info",
                "Info",
                vec![ToastCard::new("toast-info-card", "A new version is ready").tone(Tone::Info).on_dismiss(nop).build(t)],
            ),
            specimen(
                t,
                "toast-success",
                "With an action",
                vec![
                    ToastCard::new("toast-success-card", "Export finished")
                        .tone(Tone::Success)
                        .on_action("Show in Finder", nop)
                        .on_dismiss(nop)
                        .build(t),
                ],
            ),
            specimen(
                t,
                "toast-warning",
                "Warning",
                vec![ToastCard::new("toast-warning-card", "Battery is low").tone(Tone::Warning).on_dismiss(nop).build(t)],
            ),
            specimen(
                t,
                "toast-danger",
                "With a body",
                vec![
                    ToastCard::new("toast-danger-card", "Couldn't save the file")
                        .tone(Tone::Danger)
                        .body("The disk is full. Free some space and try again.")
                        .on_dismiss(nop)
                        .build(t),
                ],
            ),
        ],
    );
    let permissions = specimens(
        "permission-rows",
        vec![specimen(t, "permission-states", "Every state", Permission::ALL.iter().map(|&s| permission(t, s)).collect())],
    );
    let copied = specimens(
        "copied-rows",
        vec![
            specimen(t, "copied-rest", "At rest", vec![CopiedTick::new("copied-rest-button", false).on_copy(nop).build(t)]),
            specimen(t, "copied-done", "Copied", vec![CopiedTick::new("copied-done-button", true).on_copy(nop).build(t)]),
        ],
    );
    let tips = specimens(
        "tip-rows",
        vec![
            specimen(
                t,
                "tip-plain",
                "Without next",
                vec![
                    row().w(TIP_W).child(Tip::new("tip-plain-card", "Press ⌘K to open the command palette from anywhere.").on_dismiss(nop).build(t)),
                ],
            ),
            specimen(
                t,
                "tip-next",
                "With next",
                vec![
                    row().w(TIP_W).child(
                        Tip::new("tip-next-card", "Drag a tab out of the window to open it on its own.")
                            .count(2, 5)
                            .on_next(nop)
                            .on_dismiss(nop)
                            .build(t),
                    ),
                ],
            ),
        ],
    );
    page(
        t,
        "toasts",
        "Toasts & states",
        "Toasts, a permission being granted, a copy that copied, and tips.",
        vec![
            section(t, "toasts-section", "ToastCard", toasts),
            section(t, "permission-section", "PermissionControl", permissions),
            section(t, "copied-section", "CopiedTick", copied),
            section(t, "tips-section", "Tip", tips),
        ],
    )
}
