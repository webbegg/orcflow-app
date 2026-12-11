//! Dialogs & confirms.

use rune::{Cx, El, Tx};
use sleipnir_shell::App;
use sleipnir_ui::elements::{Button, ButtonVariant};
use sleipnir_ui::foundations::{TextRole, Theme};
use sleipnir_ui::overlay::confirm::{CapsuleConfirm, ConfirmDialog, InlineConfirm};
use sleipnir_ui::overlay::dialog::DialogPanel;
use sleipnir_ui::palette::Pal;

use crate::elements::{specimen, specimens};
use crate::page::{page, section};

/// A press the gallery ignores: the specimens show how a piece looks, not what it does.
fn nop(_: &mut App, _: &mut Tx) {}

/// The width of a panel specimen: a dialog's Normal width, less a little.
const PANEL_W: f32 = 360.0;

/// A line of body copy.
fn body(t: Theme, s: &str) -> El {
    t.typeset(TextRole::Body, s).wrap().w_full()
}

/// A footer's Cancel and its one primary button.
fn footer(t: Theme, key: &str, primary: &str) -> Vec<El> {
    vec![
        Button::new("Cancel").variant(ButtonVariant::Neutral).build(t.k).key(format!("{key}-cancel")),
        Button::new(primary).variant(ButtonVariant::Submit).build(t.k).key(format!("{key}-primary")),
    ]
}

pub fn page_view(_: &App, p: &Pal, cx: &mut Cx<App>, _layer: &mut Vec<El>) -> El {
    let t = Theme::of(p, cx);
    let panels = specimens(
        "panel-rows",
        vec![
            specimen(
                t,
                "panel-plain",
                "Title and body",
                vec![DialogPanel::new("panel-plain-card", "Heads up").child(body(t, "Your changes are saved as you type.")).build(t).w(PANEL_W)],
            ),
            specimen(
                t,
                "panel-described",
                "With a description",
                vec![
                    DialogPanel::new("panel-described-card", "Rename capture")
                        .description("Names show in the list and in the files you export.")
                        .child(body(t, "Capture 14"))
                        .build(t)
                        .w(PANEL_W),
                ],
            ),
            specimen(
                t,
                "panel-footer",
                "With a footer",
                vec![
                    DialogPanel::new("panel-footer-card", "Rename capture")
                        .description("Names show in the list and in the files you export.")
                        .child(body(t, "Capture 14"))
                        .footer(footer(t, "panel-footer-card", "Save"))
                        .on_close(nop)
                        .build(t)
                        .w(PANEL_W),
                ],
            ),
        ],
    );
    let confirms = specimens(
        "confirm-rows",
        vec![
            specimen(
                t,
                "confirm-plain",
                "Confirm",
                vec![
                    ConfirmDialog::new("confirm-plain-card", "Replace the file?")
                        .detail("The old one moves to the bin.")
                        .confirm_label("Replace")
                        .on_confirm(nop)
                        .on_cancel(nop)
                        .panel(t)
                        .w(PANEL_W),
                ],
            ),
            specimen(
                t,
                "confirm-danger",
                "Danger",
                vec![
                    ConfirmDialog::new("confirm-danger-card", "Delete this capture?")
                        .detail("It can't be brought back.")
                        .danger("Delete")
                        .on_confirm(nop)
                        .on_cancel(nop)
                        .panel(t)
                        .w(PANEL_W),
                ],
            ),
        ],
    );
    let inline = specimens(
        "inline-rows",
        vec![
            specimen(
                t,
                "inline-rest",
                "At rest",
                vec![InlineConfirm::new("inline-rest-confirm", "Clear history…").on_arm(nop).on_confirm(nop).on_cancel(nop).build(t)],
            ),
            specimen(
                t,
                "inline-armed",
                "Armed",
                vec![InlineConfirm::new("inline-armed-confirm", "Clear history…").armed(true).on_arm(nop).on_confirm(nop).on_cancel(nop).build(t)],
            ),
        ],
    );
    let capsule = specimens(
        "capsule-rows",
        vec![specimen(
            t,
            "capsule-confirm",
            "Keep or act",
            vec![
                CapsuleConfirm::new("capsule-confirm-card", "Stop recording?")
                    .detail("Takes that aren't saved are lost.")
                    .keep_label("Keep recording")
                    .action_label("Stop")
                    .on_keep(nop)
                    .on_act(nop)
                    .build(t),
            ],
        )],
    );
    page(
        t,
        "dialogs",
        "Dialogs & confirms",
        "Dialogs in every size, and asking before something can't be undone.",
        vec![
            section(t, "panel-section", "DialogPanel", panels),
            section(t, "confirm-section", "ConfirmDialog", confirms),
            section(t, "inline-section", "InlineConfirm", inline),
            section(t, "capsule-section", "CapsuleConfirm", capsule),
        ],
    )
}
