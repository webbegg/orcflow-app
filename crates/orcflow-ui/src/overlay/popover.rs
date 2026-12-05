//! PopoverPanel, HoverCard and tooltips on the library's surface.
//!
//! rune-kit already anchors, flips, clamps and dismisses these ([`popover::anchored`], the kit's
//! `Popover`, `HoverCard` and `Tooltip`); this file only gives them the library's look and
//! makes the popover's close request one callback.
//!
//! - [`surface`]: the floating surface every popup shares: `layer1` fill, [`RADIUS.lg`](RADIUS)
//!   corners, [`Elevation::Floating`] (its shadows hold the hairline ring) and a [`INSET`]
//!   padding. Menus, toasts and tooltips are the same stack.
//! - [`PopoverPanel`]: a keyed `dialog` on that surface, anchored to a trigger the caller keys,
//!   closing on Escape and on a press outside (Rune's modal, which also returns focus to the
//!   trigger). A popover opens at once and fades on closing, as every popup in the library does
//!   (`foundations::motion`), so under Reduce motion it needs nothing more.
//! - [`hover_card`]: the kit's `HoverCard` with the library's fill and gutter.
//! - [`tooltip_style`]: the kit's `Tooltip` look in the library's type (Meta, tabular figures),
//!   fill, corners and shadows: `Tooltip::new(key).trigger(b).label("Save").open(on).render(&style, layer)`.
//!   For a plain control's tooltip use `El::help("Save")` instead, and give Rune the same look
//!   once per run of the root view with `cx.help_look(tooltip_style(t).help_look())`: it waits
//!   600 ms, shows at once for the keyboard and needs no state.
//!
//! ```ignore
//! PopoverPanel::new("filters", "filters-button")
//!     .label("Filters")
//!     .placement(Placement::BottomStart)
//!     .child(body)
//!     .on_close(|s: &mut App, _| s.filters_open = false)
//!     .build(t, layer)
//! ```
//!
//! Parts are keyed `{key}` (the surface) and `{key}-scrim`.

use rune::{El, Shadow, Tx, col};
use rune_kit::{HoverCard, Placement, TooltipAppearance, TooltipStyle, popover, scrim_tx};

use crate::foundations::{Elevation, RADIUS, SPACE, TextRole, Theme};

/// The room between a surface's edge and what it holds.
pub const INSET: f32 = SPACE.md;
/// The gap between a trigger and its popup.
pub const GUTTER: f32 = SPACE.xs;
/// A popover without a width of its own takes what its content needs, between these.
pub const MIN_W: f32 = 200.0;
pub const MAX_W: f32 = 320.0;
/// A tooltip's padding: sides, then top and bottom.
pub const TIP_PX: f32 = SPACE.sm;
pub const TIP_PY: f32 = SPACE.xs;
/// The widest a tooltip grows before its words wrap.
pub const TIP_MAX_W: f32 = 240.0;

/// A floating surface keyed `key`: the popup fill, corners and shadows, padded by [`INSET`].
/// Add children, a width, a role.
pub fn surface(t: Theme, key: impl Into<String>) -> El {
    let panel = col().key(key.into()).fill(t.k.c.layer_01).radius(RADIUS.lg).padding(INSET);
    t.elevate(panel, Elevation::Floating)
}

/// How a callback closes an overlay: the scrim under it, a press on any element, and Rune's
/// modal that traps focus and closes on Escape or a press outside. Built once from the app's
/// callback, so the state type is erased here and each piece binds it again.
pub(crate) struct Dismiss {
    scrim: Box<dyn Fn(String) -> El>,
    press: Box<dyn Fn(El) -> El>,
    modal: Box<dyn Fn(El) -> El>,
}

impl Dismiss {
    pub(crate) fn new<S: 'static>(f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        let f = std::rc::Rc::new(f);
        let (a, b, c) = (f.clone(), f.clone(), f);
        Self {
            scrim: Box::new(move |key| {
                let f = a.clone();
                scrim_tx(key, move |s: &mut S, tx: &mut Tx| f(s, tx))
            }),
            press: Box::new(move |e| {
                let f = b.clone();
                e.on_press_tx(move |s: &mut S, tx: &mut Tx| f(s, tx))
            }),
            modal: Box::new(move |e| {
                let f = c.clone();
                e.modal_tx(true, move |s: &mut S, tx: &mut Tx| f(s, tx))
            }),
        }
    }

    /// The full-window transparent press target keyed `key`.
    pub(crate) fn scrim(&self, key: String) -> El {
        (self.scrim)(key)
    }

    /// `e` closing on a press.
    pub(crate) fn press(&self, e: El) -> El {
        (self.press)(e)
    }

    /// `e` as the modal: focus trapped, Escape and outside presses close, focus returns.
    pub(crate) fn modal(&self, e: El) -> El {
        (self.modal)(e)
    }
}

/// A popover: a surface of the library's look next to the element keyed `anchor`.
pub struct PopoverPanel {
    key: String,
    anchor: String,
    label: Option<String>,
    placement: Placement,
    gutter: f32,
    width: Option<f32>,
    padding: f32,
    body: Vec<El>,
    dismiss: Option<Dismiss>,
}

impl PopoverPanel {
    /// A popover keyed `key`, next to the element keyed `anchor_key` (the caller's trigger).
    pub fn new(key: impl Into<String>, anchor_key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            anchor: anchor_key.into(),
            label: None,
            placement: Placement::Bottom,
            gutter: GUTTER,
            width: None,
            padding: INSET,
            body: Vec::new(),
            dismiss: None,
        }
    }

    /// Its accessible name; "Dialog" without one.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Which side of the anchor it opens on, and how it aligns (it flips when it doesn't fit).
    pub fn placement(mut self, p: Placement) -> Self {
        self.placement = p;
        self
    }

    /// The gap to the anchor, [`GUTTER`] by default.
    pub fn gutter(mut self, g: f32) -> Self {
        self.gutter = g;
        self
    }

    /// A fixed width, in place of what its content needs between [`MIN_W`] and [`MAX_W`].
    pub fn width(mut self, w: f32) -> Self {
        self.width = Some(w);
        self
    }

    /// The room inside its edge, [`INSET`] by default; 0 lets a body (a list, a search field
    /// over a rule) run edge to edge.
    pub fn padding(mut self, p: f32) -> Self {
        self.padding = p;
        self
    }

    pub fn child(mut self, c: El) -> Self {
        self.body.push(c);
        self
    }

    /// Closing it: Escape, a press outside, or the app's own button. It also traps focus while
    /// open and returns it to the anchor; without it the popover is a plain, non-modal surface.
    pub fn on_close<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.dismiss = Some(Dismiss::new(f));
        self
    }

    /// The surface as drawn: named, padded, sized; not anchored and not modal. What a gallery
    /// draws in place, and what [`Self::build`] floats.
    pub fn draw(self, t: Theme) -> El {
        let name = self.label.unwrap_or_else(|| orcflow_i18n::t!("overlay.dialog").to_owned());
        let panel = surface(t, self.key).role("dialog").label(name).padding(self.padding);
        let panel = match self.width {
            Some(w) => panel.w(w),
            None => panel.min_w(MIN_W).max_w(MAX_W),
        };
        panel.children(self.body)
    }

    /// Pushes the popover onto the view's overlay `layer`, with the scrim under it when it has
    /// an `on_close`.
    pub fn build(mut self, t: Theme, layer: &mut Vec<El>) {
        let (key, anchor, placement, gutter) = (self.key.clone(), self.anchor.clone(), self.placement, self.gutter);
        let dismiss = self.dismiss.take();
        let mut panel = self.draw(t).focus_return(&anchor);
        if let Some(d) = dismiss {
            layer.push(d.scrim(format!("{key}-scrim")));
            panel = d.modal(panel);
        }
        layer.push(popover::anchored(t.k, panel, &anchor, placement, gutter));
    }
}

/// The kit's hover card on the library's fill: `hover_card(t, "peek").trigger(b).child(body)
/// .open(on).build(t.k, layer)`. Its anchoring, widths (200 to 320) and hover callbacks are the
/// kit's; give it a `label` and a `role` when it is more than decoration.
pub fn hover_card(t: Theme, key: impl Into<String>) -> HoverCard {
    HoverCard::new(key).surface_fill(t.k.c.layer_01).gutter(GUTTER)
}

/// The kit's compact tooltip in the library's look: Meta type with tabular figures, `layer1`,
/// [`RADIUS.sm`](RADIUS) corners and the floating shadows. Use it as `Tooltip::render(&style, layer)`
/// and as `cx.help_look(style.help_look())` for `El::help`.
pub fn tooltip_style(t: Theme) -> TooltipStyle {
    // `Elevation` paints its list back to front; a style paints in order.
    let shadows: Vec<Shadow> = t.p.floating.into_iter().rev().collect();
    TooltipStyle::from_kit(t.k, TooltipAppearance::Compact)
        .fill(t.k.c.layer_01)
        .ink(t.text())
        .font(t.tabular(t.font(TextRole::Meta)))
        .radius(RADIUS.sm)
        .padding(TIP_PX, TIP_PY)
        .max_width(TIP_MAX_W)
        .shadows(shadows)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::testing::{Layered, a11y, both, info, mount, mount_layered};
    use rune::{Key, KeyEvent, Mods, Runtime, el};

    const ANCHOR_AT: f32 = 120.0;

    fn page(s: &Layered, layer: &mut Vec<El>) -> El {
        let panel = PopoverPanel::new("pop", "anchor")
            .label("Filters")
            .placement(Placement::BottomStart)
            .child(s.t.typeset(TextRole::Row, "Body").key("pop-body"));
        if s.open {
            panel.on_close(|s: &mut Layered, _: &mut Tx| s.log.push("close")).build(s.t, layer);
        }
        // The anchor sits inside the page, clear of the window's edges.
        el().key("anchor").size(60.0, 28.0).ml(ANCHOR_AT).mt(SPACE.xl)
    }

    fn press_escape(rt: &mut Runtime<Layered>) {
        rt.key(KeyEvent { key: Key::Escape, mods: Mods::default() });
        rt.frame(0.0);
    }

    #[test]
    fn overlay_popover_surface_inks_in_both_themes() {
        fn view(t: Theme<'static>) -> El {
            surface(t, "surface").child(t.typeset(TextRole::Row, "Hello"))
        }
        for t in both() {
            let rt = mount(t, view);
            let s = info(&rt, "surface");
            assert_eq!((s.fill, s.radius), (t.k.c.layer_01, RADIUS.lg));
            assert_eq!(s.inset, [INSET; 4]);
        }
        assert_ne!(both()[0].k.c.layer_01, both()[1].k.c.layer_01, "the fill follows the theme");
    }

    #[test]
    fn overlay_popover_panel_is_a_named_dialog_placed_against_its_anchor() {
        for t in both() {
            let rt = mount_layered(t, page);
            let (pop, anchor) = (info(&rt, "pop"), info(&rt, "anchor"));
            assert_eq!((pop.role, pop.label.as_deref()), ("dialog", Some("Filters")));
            assert!(pop.rect[1] >= anchor.rect[1] + anchor.rect[3] + GUTTER - 0.5, "below the anchor: {:?} {:?}", pop.rect, anchor.rect);
            assert!((pop.rect[0] - anchor.rect[0]).abs() < 0.5, "start-aligned with it");
            assert!(pop.rect[2] >= MIN_W && pop.rect[2] <= MAX_W, "{}", pop.rect[2]);
            assert!(a11y(&rt, "pop").is_some_and(|n| n["name"] == "Filters"));
        }
    }

    #[test]
    fn overlay_popover_panel_without_a_label_is_named_dialog() {
        fn view(s: &Layered, layer: &mut Vec<El>) -> El {
            PopoverPanel::new("pop", "anchor").width(240.0).build(s.t, layer);
            el().key("anchor").size(60.0, 28.0).mt(SPACE.xl)
        }
        let rt = mount_layered(both()[0], view);
        let pop = info(&rt, "pop");
        assert_eq!(pop.label.as_deref(), Some("Dialog"));
        assert_eq!(pop.rect[2], 240.0, "a fixed width");
        assert!(rt.elements().iter().all(|e| e.key.as_deref() != Some("pop-scrim")), "no close, no scrim");
    }

    #[test]
    fn overlay_popover_panel_closes_on_escape_and_on_a_press_outside() {
        let mut rt = mount_layered(both()[1], page);
        press_escape(&mut rt);
        assert_eq!(rt.state.log, ["close"]);
        // A press far from the surface and its anchor.
        let (x, y) = (440.0, 330.0);
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert_eq!(rt.state.log, ["close", "close"], "one close per outside press");
    }

    #[test]
    fn overlay_popover_panel_traps_focus_and_returns_it() {
        fn view(s: &Layered, layer: &mut Vec<El>) -> El {
            if s.open {
                PopoverPanel::new("pop", "anchor")
                    .label("Pick")
                    .child(el().key("inside").size(40.0, 24.0).focusable(true).label("Inside"))
                    .on_close(|s: &mut Layered, _: &mut Tx| s.open = false)
                    .build(s.t, layer);
            }
            el().key("anchor").size(60.0, 28.0).mt(SPACE.xl).focusable(true).label("Anchor")
        }
        let mut rt = mount_layered(both()[0], view);
        rt.frame(0.0);
        assert!(info(&rt, "inside").focused, "focus enters the popover");
        press_escape(&mut rt);
        assert!(rt.elements().iter().all(|e| e.key.as_deref() != Some("pop") || e.exiting), "closed");
        assert!(info(&rt, "anchor").focused, "focus returns to the anchor");
    }

    #[test]
    fn overlay_popover_hover_card_takes_the_library_fill() {
        fn view(s: &Layered, layer: &mut Vec<El>) -> El {
            hover_card(s.t, "peek")
                .trigger(el().key("peek-button").size(60.0, 28.0))
                .child(s.t.typeset(TextRole::Row, "Preview"))
                .open(true)
                .build(s.t.k, layer)
        }
        for t in both() {
            let rt = mount_layered(t, view);
            let card = info(&rt, "peek-card");
            assert_eq!((card.fill, card.radius), (t.k.c.layer_01, RADIUS.lg));
        }
    }

    #[test]
    fn overlay_popover_tooltip_style_is_meta_type_with_tabular_figures() {
        for t in both() {
            let style = tooltip_style(t);
            let font = style.text_style();
            let meta = t.font(TextRole::Meta);
            assert_eq!((font.size, font.weight), (meta.size, meta.weight));
            assert_eq!(font.features, t.tabular(meta).features, "tabular figures");
            assert_eq!(style.text_color(), t.text());
        }
    }

    #[test]
    fn overlay_popover_tooltip_draws_on_the_library_surface() {
        fn view(s: &Layered, layer: &mut Vec<El>) -> El {
            rune_kit::Tooltip::new("tip")
                .trigger(el().key("tip-target").size(60.0, 28.0))
                .label("Save  12 items")
                .open(true)
                .render(&tooltip_style(s.t), layer)
        }
        for t in both() {
            let rt = mount_layered(t, view);
            let tip = info(&rt, "tip-tooltip");
            assert_eq!((tip.role, tip.fill, tip.radius), ("tooltip", t.k.c.layer_01, RADIUS.sm));
            assert_eq!((tip.inset[0], tip.inset[1]), (TIP_PX, TIP_PY));
        }
    }
}
