//! Keys: [`Kbd`], the flat chips of a menu row, a hint or a palette (opencode's `Keybind`
//! chips), and [`Keycap`] and [`KeyTray`], hex's physical low-profile keys for a shortcut
//! recorder or an onboarding page.
//!
//! A chord always reads left to right, in any window: Ctrl Shift P, never P Shift Ctrl. Each
//! reads as one thing aloud ("Command Shift P"); the chips and caps inside are decoration.
//! rune-kit's own [`Keybind`](rune_kit::Keybind) is re-exported beside these.

use rune::{Color, Direction, Edge, El, Shadow, Shortcut, Spring, TextStyle, Transition, col, el, row, text};

use crate::foundations::radius::inner;
use crate::foundations::{RADIUS, SPACE, Theme};

// ---------------------------------------------------------------- Kbd

/// A chip's height.
pub const KBD_H: f32 = 14.0;
/// A chip's width at least: a one-glyph key is square.
pub const KBD_MIN_W: f32 = 14.0;
/// A chip's sides.
const KBD_PX: f32 = 4.0;
/// Between a chord's chips (the 2 of the spacing scale).
const KBD_GAP: f32 = SPACE.xxs;
/// A chip's label (opencode's `keybind-v2-label`): 11 on its own height, medium-plus, a
/// little tracking, figures at one width so `1` and `0` chips match.
const KBD_LABEL: TextStyle = TextStyle::new(11.0, 530.0).lh(11.0).tracking(0.05).features("\"tnum\", \"lnum\"");

/// `Kbd::new(&["Ctrl", "Shift", "P"]).build(t)`: a chord as flat chips, 2 pt apart, each 14 tall
/// and at least 14 wide on `layer_03` with 2 pt corners, its label uppercase in the muted ink.
///
/// ```ignore
/// Kbd::accelerator("cmd+shift+p").build(t).key("palette-hint")
/// Kbd::new(&["Esc"]).outlined().build(t)
/// ```
pub struct Kbd {
    keys: Vec<String>,
    outlined: bool,
}

impl Kbd {
    /// A chord of these keys, as drawn ("⌘", "Shift", "P").
    pub fn new<S: AsRef<str>>(keys: &[S]) -> Self {
        Self { keys: keys.iter().map(|k| k.as_ref().to_owned()).collect(), outlined: false }
    }

    /// An accelerator string such as `"cmd+shift+p"`, shown as a menu shows it (⇧⌘P on macOS,
    /// Shift, then P elsewhere). Text that is not an accelerator is one chip, as given.
    pub fn accelerator(s: &str) -> Self {
        Self { keys: accelerator_keys(s), outlined: false }
    }

    /// Transparent with a hairline edge, for a key that is picked, or beside a filled surface.
    pub fn outlined(mut self) -> Self {
        self.outlined = true;
        self
    }

    /// An empty chord draws nothing and is hidden from assistive technology.
    pub fn build(self, t: Theme) -> El {
        if self.keys.is_empty() {
            return el().a11y_hidden();
        }
        let (fill, border) = if self.outlined { (Color::TRANSPARENT, Some(t.border())) } else { (t.k.c.layer_03, None) };
        let label = spoken(&self.keys);
        let chips = self.keys.into_iter().enumerate().map(|(i, key)| {
            let mut chip = row().key(format!("key{i}")).h(KBD_H).min_w(KBD_MIN_W).px(KBD_PX).center().radius(RADIUS.xs).fill(fill);
            if let Some(c) = border {
                chip = chip.border(t.hair, c);
            }
            chip.child(text(key.to_uppercase()).key("label").font(KBD_LABEL).color(t.muted())).a11y_hidden()
        });
        row().role("group").label(label).dir(Direction::Ltr).gap(KBD_GAP).center_y().children(chips)
    }
}

/// The keys an accelerator string names, or the string itself as one key.
fn accelerator_keys(s: &str) -> Vec<String> {
    let s = s.trim();
    match s.parse::<Shortcut>() {
        Ok(sc) => sc.menu_keycaps(),
        Err(_) if s.is_empty() => Vec::new(),
        Err(_) => vec![s.to_owned()],
    }
}

/// A chord read aloud: glyphs named ("⌘" is Command), a letter in capitals, in order.
fn spoken(keys: &[String]) -> String {
    keys.iter().map(|k| spoken_key(k)).collect::<Vec<_>>().join(" ")
}

fn spoken_key(key: &str) -> String {
    let name = match key {
        "⌘" => "Command",
        "⇧" => "Shift",
        "⌥" => "Option",
        "⌃" => "Control",
        "↩" | "⏎" => "Return",
        "⇥" => "Tab",
        "⎋" => "Escape",
        "⌫" => "Delete",
        "⌦" => "Forward Delete",
        "␣" => "Space",
        "←" => "Left Arrow",
        "→" => "Right Arrow",
        "↑" => "Up Arrow",
        "↓" => "Down Arrow",
        "⇞" => "Page Up",
        "⇟" => "Page Down",
        "↖" => "Home",
        "↘" => "End",
        other => return if other.chars().count() == 1 { other.to_uppercase() } else { other.to_owned() },
    };
    name.to_owned()
}

// ------------------------------------------------------- Keycap, KeyTray

/// How big a keycap is: `Small` in a row's tray, `Large` in an explainer.
///
/// Every key is a low-profile scissor key, after Apple's Magic Keyboard: a flat face on a cap
/// whose skirt shows below it. A press sinks the face into the skirt; the key's bounds never
/// change.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum KeySize {
    #[default]
    Small,
    Large,
}

impl KeySize {
    /// Height, skirt included.
    pub const fn height(self) -> f32 {
        match self {
            Self::Small => 22.0,
            Self::Large => 28.0,
        }
    }

    /// A one-glyph key is square.
    pub const fn min_width(self) -> f32 {
        self.height()
    }

    /// The skirt showing below a key at rest.
    const fn skirt(self) -> f32 {
        match self {
            Self::Small => 1.5,
            Self::Large => 2.0,
        }
    }

    /// A press sinks the face most of the way, leaving a hairline of skirt.
    const fn travel(self) -> f32 {
        self.skirt() - KEY_RIM
    }

    /// The face's corners.
    pub const fn face_radius(self) -> f32 {
        match self {
            Self::Small => RADIUS.sm,
            Self::Large => 5.0,
        }
    }

    /// The cap's corners: the face's, grown by the rim.
    pub const fn cap_radius(self) -> f32 {
        self.face_radius() + KEY_RIM
    }

    /// A tray's corners around keys of this size: the cap's, grown by the tray's padding.
    pub const fn tray_radius(self) -> f32 {
        self.cap_radius() + TRAY_PADDING
    }

    /// The legend on the face. 11 and 13 are two of the six sizes.
    fn legend(self) -> TextStyle {
        match self {
            Self::Small => TextStyle::new(11.0, 400.0).lh(14.0),
            Self::Large => TextStyle::new(13.0, 400.0).lh(16.0),
        }
    }

    /// Beside the legend on the face.
    const fn face_padding(self) -> f32 {
        match self {
            Self::Small => 6.0,
            Self::Large => 8.0,
        }
    }
}

/// The cap's rim beside and above the face.
const KEY_RIM: f32 = 0.5;
/// Between a tray's edge and its keys: a `Small` tray is as tall as a button.
const TRAY_PADDING: f32 = 3.0;
/// Between the keycaps of a chord.
const KEY_GAP: f32 = 3.0;

// A tray, its caps and their faces nest on one centre: each radius is the one outside it less
// the inset between them, for both sizes.
const _: () = {
    assert!(inner(KeySize::Small.tray_radius(), TRAY_PADDING) == KeySize::Small.cap_radius());
    assert!(inner(KeySize::Large.tray_radius(), TRAY_PADDING) == KeySize::Large.cap_radius());
    assert!(inner(KeySize::Small.cap_radius(), KEY_RIM) == KeySize::Small.face_radius());
    assert!(inner(KeySize::Large.cap_radius(), KEY_RIM) == KeySize::Large.face_radius());
};

/// A face sinks fast and comes back up a little slower, both without bounce. (No token in
/// `foundations::motion` matches: its nearest are `CONTROL` at 0.2 and `SWAP_OUT` at 0.14.)
pub const KEY_DOWN: Spring = Spring::new(0.08, 0.0);
pub const KEY_UP: Spring = Spring::new(0.18, 0.0);

/// How the keys are shaded. Hex's material constants: a key is a physical object, so its
/// shadows and highlights are a fixed strength per mode, not a tone of the theme. Every colour
/// derives from the kit's.
struct KeyMaterial {
    cap_top: Color,
    cap_bottom: Color,
    face: Color,
    ink: Color,
    /// The strength of the tight shadow under the cap and of the soft one it casts at rest.
    contact: f32,
    cast: f32,
}

impl KeyMaterial {
    /// In light a warm off-white face (the warning cream warms the neutral layers) on a cap
    /// that shades to warm grey; in dark a space-black face on a cap that falls to the deepest
    /// background.
    fn new(t: Theme) -> Self {
        let c = &t.k.c;
        if t.dark() {
            Self {
                cap_top: c.layer_03.mix(c.layer_04, 0.35),
                cap_bottom: c.bg_deep,
                face: c.bg_base.mix(c.layer_01, 0.6),
                ink: c.text_base.mix(c.text_faint, 0.15),
                contact: 0.8,
                cast: 0.5,
            }
        } else {
            Self {
                cap_top: c.white,
                cap_bottom: c.layer_04.mix(c.text_faint, 0.28).mix(c.warning.fg, 0.05),
                face: c.layer_02.mix(c.warning.bg, 0.35),
                ink: c.text_base.mix(c.text_muted, 0.15),
                contact: 0.2,
                cast: 0.12,
            }
        }
    }
}

/// One key: a face on a cap whose skirt shows below it. A press sinks the face into the
/// skirt, tightens the cap's shadow and shades the face toward its bottom edge.
fn key(t: Theme, label: &str, size: KeySize, down: bool) -> El {
    let k = t.k;
    let m = KeyMaterial::new(t);
    let pressed = if down { 1.0 } else { 0.0 };
    let travel = size.travel() * pressed;
    let face_height = size.height() - KEY_RIM - size.skirt();
    // Shadow offsets never spring, so the resting and pressed casts are two layers that
    // trade strength.
    let cast = |y: f32, blur: f32, strength: f32| Shadow { y, blur, color: k.dark_a(m.cast * strength), ..Shadow::default() };
    let cap = col()
        .key("cap")
        .px(KEY_RIM)
        .pt(KEY_RIM)
        .pb(size.skirt() - travel)
        .radius(size.cap_radius())
        .continuous_corners()
        .fill(m.cap_bottom)
        .gradient(m.cap_top, m.cap_bottom)
        .shadow(0.5, 0.5, k.dark_a(m.contact))
        .box_shadow(cast(size.skirt(), 2.0 * size.skirt(), 1.0 - pressed))
        .box_shadow(cast(KEY_RIM, 2.0, pressed))
        .child(
            row()
                .key("face")
                .min_w(size.min_width() - 2.0 * KEY_RIM)
                .h(face_height)
                .px(size.face_padding())
                .center()
                .radius(size.face_radius())
                .continuous_corners()
                .fill(m.face)
                .gradient(k.light(0.03 - 0.03 * pressed), k.dark_a(0.02 + 0.06 * pressed))
                .child(text(label.to_owned()).key("label").font(size.legend()).color(m.ink)),
        );
    col().h(size.height()).pt(travel).motion(if down { KEY_DOWN } else { KEY_UP }).child(cap)
}

/// `Keycap::new("⌘").size(KeySize::Large).down(true).build(t)`: one physical key, a gradient
/// cap with its skirt, a flat face, contact and cast shadows; warm cream in light mode. `down`
/// sinks the face (a press springs in over 0.08 s, a release back over 0.18 s). Read as an
/// image named by its key.
pub struct Keycap {
    label: String,
    size: KeySize,
    down: bool,
}

impl Keycap {
    pub fn new(label: impl Into<String>) -> Self {
        Self { label: label.into(), size: KeySize::Small, down: false }
    }

    pub fn size(mut self, size: KeySize) -> Self {
        self.size = size;
        self
    }

    /// The key is held down: its face sinks into the skirt.
    pub fn down(mut self, down: bool) -> Self {
        self.down = down;
        self
    }

    pub fn build(self, t: Theme) -> El {
        key(t, &self.label, self.size, self.down).role("img").label(spoken_key(&self.label))
    }
}

/// `KeyTray::new(&["⌘", "K"]).build(t)`: a chord as keycaps in a recessed well, lit from above
/// so its top edge falls into shadow. The well's corners are concentric with its caps'
/// (`tray = face + rim + padding`) and it clips them, so while it springs to a new chord's
/// width they never poke out over what is beside it. Read as a group named by the chord.
pub struct KeyTray {
    keys: Vec<String>,
    size: KeySize,
    down: Vec<usize>,
    rolling: bool,
}

impl KeyTray {
    pub fn new<S: AsRef<str>>(keys: &[S]) -> Self {
        Self { keys: keys.iter().map(|k| k.as_ref().to_owned()).collect(), size: KeySize::Small, down: Vec::new(), rolling: false }
    }

    /// An accelerator string such as `"cmd+k"`, as [`Kbd::accelerator`] reads it.
    pub fn accelerator(s: &str) -> Self {
        Self::new(&accelerator_keys(s))
    }

    pub fn size(mut self, size: KeySize) -> Self {
        self.size = size;
        self
    }

    /// The keys, by position, that are held down (a recorder shows the modifiers held so far).
    pub fn down(mut self, indices: impl IntoIterator<Item = usize>) -> Self {
        self.down = indices.into_iter().collect();
        self
    }

    /// Keys a new chord adds rise into the well, and keys it drops leave through its top.
    pub fn rolling(mut self, on: bool) -> Self {
        self.rolling = on;
        self
    }

    /// An empty tray draws nothing and is hidden from assistive technology.
    pub fn build(self, t: Theme) -> El {
        if self.keys.is_empty() {
            return el().a11y_hidden();
        }
        let k = t.k;
        let c = &k.c;
        let (top, bottom, rim, well) = if t.dark() {
            (c.bg_deep, c.bg_base.mix(c.layer_01, 0.7), k.light(0.07), 0.6)
        } else {
            (c.layer_04.mix(c.layer_03, 0.35), c.layer_03.mix(c.layer_02, 0.6), k.dark_a(0.07), 0.14)
        };
        let radius = self.size.tray_radius();
        let (size, rolling, down) = (self.size, self.rolling, self.down);
        let label = spoken(&self.keys);
        let caps = self.keys.iter().enumerate().map(|(i, label)| {
            let cap = key(t, label, size, down.contains(&i)).key(format!("keycap{i}")).a11y_hidden();
            if rolling { cap.transition(tray_roll()) } else { cap }
        });
        row()
            .role("group")
            .label(label)
            .dir(Direction::Ltr)
            .padding(TRAY_PADDING)
            .gap(KEY_GAP)
            .center_y()
            .radius(radius)
            .continuous_corners()
            .clip_rounded(radius)
            .fill(bottom)
            .gradient(top, bottom)
            .border(t.hair, rim)
            .box_shadow(Shadow { y: 1.0, blur: 2.5, color: k.dark_a(well), inset: true, ..Shadow::default() })
            .children(caps)
    }
}

/// In from the well's bottom, out through its top, inside its clip.
pub fn tray_roll() -> Transition {
    Transition::push(Edge::Bottom)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::testing::{both, info, inside, mount};

    #[test]
    fn elements_kbd_chips_are_flat_uppercase_and_at_least_square() {
        fn view(t: Theme<'static>) -> El {
            Kbd::new(&["k", "Shift"]).build(t).key("kbd")
        }
        for t in both() {
            let rt = mount(t, view);
            let (k, shift) = (inside(&rt, "kbd", "key0"), inside(&rt, "kbd", "key1"));
            assert_eq!((k.rect[3], shift.rect[3]), (KBD_H, KBD_H));
            assert!(k.rect[2] >= KBD_MIN_W && shift.rect[2] > k.rect[2]);
            assert_eq!((k.fill, k.radius, k.border_color), (t.k.c.layer_03, RADIUS.xs, None));
            let label = rt.elements().into_iter().find(|e| e.text.as_deref() == Some("K")).map(|e| e.text_color);
            assert_eq!(label, Some(Some(t.muted())), "an uppercase label in the muted ink");
            assert!(rt.elements().iter().any(|e| e.text.as_deref() == Some("SHIFT")));
        }
    }

    #[test]
    fn elements_kbd_chord_reads_left_to_right_and_aloud() {
        fn view(t: Theme<'static>) -> El {
            Kbd::new(&["⌘", "Shift", "P"]).build(t).key("kbd")
        }
        for t in both() {
            let rt = mount(t, view);
            let root = info(&rt, "kbd");
            assert_eq!((root.role, root.label.as_deref()), ("group", Some("Command Shift P")));
            let chips: Vec<_> = (0..3).map(|i| inside(&rt, "kbd", &format!("key{i}")).rect).collect();
            for w in chips.windows(2) {
                assert_eq!(w[1][0], w[0][0] + w[0][2] + KBD_GAP, "chips in order, 2 apart");
            }
        }
    }

    #[test]
    fn elements_kbd_accelerator_parses_or_shows_as_given() {
        let keys = accelerator_keys("cmd+shift+p");
        assert_eq!(keys.len(), 3, "{keys:?}");
        assert_eq!(keys.last().map(String::as_str), Some("P"));
        assert_eq!(accelerator_keys("Hold to talk"), ["Hold to talk"]);
        assert!(accelerator_keys("  ").is_empty());
        fn view(t: Theme<'static>) -> El {
            Kbd::accelerator("cmd+shift+p").build(t).key("kbd")
        }
        let rt = mount(both()[0], view);
        let label = info(&rt, "kbd").label.unwrap_or_default();
        assert!(label.ends_with(" P") && label.contains("Shift"), "{label}");
    }

    #[test]
    fn elements_kbd_an_empty_chord_is_nothing_to_read() {
        fn view(t: Theme<'static>) -> El {
            rune::row()
                .child(Kbd::new(&[] as &[&str]).build(t).key("empty"))
                .child(Kbd::accelerator("  ").build(t).key("blank"))
                .child(KeyTray::new(&[] as &[&str]).build(t).key("tray"))
        }
        let rt = mount(both()[0], view);
        for key in ["empty", "blank", "tray"] {
            assert_eq!(info(&rt, key).rect[2], 0.0, "{key} draws nothing");
            assert!(crate::elements::testing::a11y(&rt, key).is_none(), "{key} is not read");
        }
    }

    #[test]
    fn elements_kbd_outlined_is_transparent_with_a_hairline() {
        fn view(t: Theme<'static>) -> El {
            rune::row().child(Kbd::new(&["Esc"]).outlined().build(t).key("out")).child(Kbd::new(&["Esc"]).build(t).key("fill"))
        }
        for t in both() {
            let rt = mount(t, view);
            let (out, fill) = (inside(&rt, "out", "key0"), inside(&rt, "fill", "key0"));
            assert_eq!((out.fill, out.border_color), (Color::TRANSPARENT, Some(t.border())));
            assert_eq!((fill.fill, fill.border_color), (t.k.c.layer_03, None));
            assert_eq!(out.rect[3], fill.rect[3], "the border takes no height");
        }
    }

    #[test]
    fn elements_keycap_sizes_and_a_down_key_sits_lower() {
        fn view(t: Theme<'static>) -> El {
            rune::row()
                .items_start()
                .child(Keycap::new("⌘").build(t).key("up"))
                .child(Keycap::new("⌘").down(true).build(t).key("down"))
                .child(Keycap::new("Shift").size(KeySize::Large).build(t).key("large"))
        }
        for t in both() {
            let rt = mount(t, view);
            let (up, down, large) = (info(&rt, "up"), info(&rt, "down"), info(&rt, "large"));
            assert_eq!((up.role, up.label.as_deref()), ("img", Some("Command")));
            assert_eq!((up.rect[3], down.rect[3], large.rect[3]), (22.0, 22.0, 28.0), "the bounds never change");
            assert!(up.rect[2] >= KeySize::Small.min_width() && large.rect[2] > up.rect[2]);
            let (f_up, f_down) = (inside(&rt, "up", "face"), inside(&rt, "down", "face"));
            assert!(f_down.target[1] > f_up.target[1], "{} vs {}", f_down.target[1], f_up.target[1]);
            assert_eq!(f_up.radius, KeySize::Small.face_radius());
            assert_eq!(inside(&rt, "large", "face").radius, KeySize::Large.face_radius());
        }
    }

    #[test]
    fn elements_keycap_tray_is_concentric_with_its_caps() {
        fn view(t: Theme<'static>) -> El {
            rune::row()
                .items_start()
                .child(KeyTray::new(&["⌘", "K"]).build(t).key("tray"))
                .child(KeyTray::new(&["⇧", "P"]).size(KeySize::Large).build(t).key("big"))
        }
        for t in both() {
            let rt = mount(t, view);
            for (key, size) in [("tray", KeySize::Small), ("big", KeySize::Large)] {
                let tray = info(&rt, key);
                assert_eq!((tray.role, tray.radius), ("group", size.face_radius() + KEY_RIM + TRAY_PADDING));
                let cap = inside(&rt, key, "cap");
                assert_eq!(inner(tray.radius, TRAY_PADDING), cap.radius);
                assert_eq!(inner(cap.radius, KEY_RIM), inside(&rt, key, "face").radius);
                assert_eq!(tray.rect[3], size.height() + 2.0 * TRAY_PADDING, "the border sits inside");
            }
            assert_eq!(info(&rt, "tray").label.as_deref(), Some("Command K"));
            assert!(info(&rt, "tray").rect[0] < inside(&rt, "tray", "cap").rect[0]);
        }
    }
}
