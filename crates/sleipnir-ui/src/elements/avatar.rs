//! Avatar and AvatarGroup: the face of a person, a project or an app, and a stack of them.
//!
//! An avatar shows an image when it has one, an icon when it is given one, and otherwise the
//! name's initials on a tint picked from the name, so the same name always wears the same
//! colour (opencode's nine avatar tints, `Pal::avatars`). Round by default; `.square()` for a
//! project or an app, rounded by [`RADIUS`].

use rune::{Color, El, Icon, Pixels, SurfaceFit, el, icon, row, text};

use crate::foundations::{RADIUS, TextRole, Theme, Tone};

/// The face sizes, in points.
pub const AVATAR_XS: f32 = 16.0;
pub const AVATAR_SM: f32 = 20.0;
pub const AVATAR_MD: f32 = 24.0;
pub const AVATAR_LG: f32 = 32.0;
pub const AVATAR_XL: f32 = 40.0;
/// A glyph's side as a share of the face it sits on, rounded to a whole point.
const ICON_SHARE: f32 = 0.6;
/// What an empty name shows in place of initials.
const NO_INITIALS: &str = "?";

/// How many faces a group shows before it counts the rest.
pub const GROUP_MAX: usize = 4;
/// How far a face of a group slides under the one before it, as a share of the face's side:
/// 6 pt on a 24 pt face.
pub const GROUP_OVERLAP: f32 = 0.25;
/// The ring in the ground's colour round each face of a group, so neighbours read as separate.
pub const GROUP_RING: f32 = 2.0;

/// An avatar's size.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum AvatarSize {
    /// 16: a sidebar row's leading face (one initial).
    Xs,
    /// 20
    Sm,
    /// 24
    #[default]
    Md,
    /// 32
    Lg,
    /// 40
    Xl,
}

impl AvatarSize {
    pub const ALL: [AvatarSize; 5] = [AvatarSize::Xs, AvatarSize::Sm, AvatarSize::Md, AvatarSize::Lg, AvatarSize::Xl];

    /// Its side, in points.
    pub const fn px(self) -> f32 {
        match self {
            AvatarSize::Xs => AVATAR_XS,
            AvatarSize::Sm => AVATAR_SM,
            AvatarSize::Md => AVATAR_MD,
            AvatarSize::Lg => AVATAR_LG,
            AvatarSize::Xl => AVATAR_XL,
        }
    }

    /// The type of its initials: the role nearest the face's size.
    pub const fn role(self) -> TextRole {
        match self {
            AvatarSize::Xs | AvatarSize::Sm | AvatarSize::Md => TextRole::Group,
            AvatarSize::Lg => TextRole::Label,
            AvatarSize::Xl => TextRole::Title,
        }
    }

    /// A square face's corners.
    pub const fn square_radius(self) -> f32 {
        match self {
            AvatarSize::Xs | AvatarSize::Sm => RADIUS.sm,
            AvatarSize::Md | AvatarSize::Lg => RADIUS.md,
            AvatarSize::Xl => RADIUS.lg,
        }
    }
}

/// The initials of `name`: the first letters of its first and last words, upper-cased
/// ("Ada Lovelace" is "AL", "Ada" is "A"); `?` for no name.
pub fn initials(name: &str) -> String {
    let mut words = name.split_whitespace().filter_map(|w| w.chars().next());
    let (first, last) = (words.next(), words.next_back());
    let letters: String = first.into_iter().chain(last).flat_map(char::to_uppercase).collect();
    if letters.is_empty() { NO_INITIALS.to_owned() } else { letters }
}

/// Which of the palette's tints `name` wears: a hash of its lower-cased, trimmed text (FNV-1a),
/// so it is the same on every run and every machine.
pub fn tint_index(name: &str, tints: usize) -> usize {
    const BASIS: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0000_0100_0000_01b3;
    let hash = name.trim().to_lowercase().bytes().fold(BASIS, |h, b| (h ^ u64::from(b)).wrapping_mul(PRIME));
    (hash % tints.max(1) as u64) as usize
}

/// `Avatar::new("Ada Lovelace").size(AvatarSize::Lg).build(t)`: a face with the name's
/// initials on its tint, or `.image(pixels)`, or `.icon(&icons::FOLDER)`. Read as an image whose
/// label is the name.
pub struct Avatar {
    name: String,
    size: AvatarSize,
    square: bool,
    image: Option<Pixels>,
    icon: Option<&'static Icon>,
}

impl Avatar {
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into(), size: AvatarSize::default(), square: false, image: None, icon: None }
    }

    pub fn size(mut self, size: AvatarSize) -> Self {
        self.size = size;
        self
    }

    /// Rounded corners ([`AvatarSize::square_radius`]) instead of a circle: for a project or an app.
    pub fn square(mut self) -> Self {
        self.square = true;
        self
    }

    /// A picture, scaled to cover the face and clipped to its corners. Wins over an icon.
    pub fn image(mut self, pixels: Pixels) -> Self {
        self.image = Some(pixels);
        self
    }

    /// A glyph on the tint, in place of initials: a project, an app.
    pub fn icon(mut self, i: &'static Icon) -> Self {
        self.icon = Some(i);
        self
    }

    pub fn build(self, t: Theme) -> El {
        let side = self.size.px();
        let (bg, edge) = t.p.avatars[tint_index(&self.name, t.p.avatars.len())];
        let ink = t.p.avatar_fg;
        let radius = if self.square { self.size.square_radius() } else { side / 2.0 };
        let face = el().role("img").label(self.name.clone()).size(side, side).center().radius(radius).fill(bg).border(t.hair, edge);
        if let Some(px) = &self.image {
            return face.pixels_fit(px, SurfaceFit::Fill);
        }
        if let Some(i) = self.icon {
            return face.child(icon(i, (side * ICON_SHARE).round()).key("icon").color(ink).a11y_hidden());
        }
        let mut letters = initials(&self.name);
        if self.size == AvatarSize::Xs {
            letters.truncate(letters.chars().next().map_or(0, char::len_utf8));
        }
        face.child(text(letters).key("initials").font(t.font(self.size.role())).color(ink).a11y_hidden())
    }
}

/// `AvatarGroup::new(faces).max(4).build(t)`: faces stacked [`GROUP_OVERLAP`] over one another,
/// each ringed in the ground's colour, then a "+N" face for the rest. Read as one image,
/// "Ada, Grace and 3 more".
pub struct AvatarGroup {
    faces: Vec<Avatar>,
    size: AvatarSize,
    max: usize,
    ground: Option<Color>,
}

impl AvatarGroup {
    pub fn new(faces: Vec<Avatar>) -> Self {
        Self { faces, size: AvatarSize::default(), max: GROUP_MAX, ground: None }
    }

    /// The faces' size: it replaces each face's own.
    pub fn size(mut self, size: AvatarSize) -> Self {
        self.size = size;
        self
    }

    /// How many faces show before "+N" counts the rest (default [`GROUP_MAX`]).
    pub fn max(mut self, n: usize) -> Self {
        self.max = n.max(1);
        self
    }

    /// The colour the rings take, for a group on a card or a panel (default: the window's ground).
    pub fn ground(mut self, c: Color) -> Self {
        self.ground = Some(c);
        self
    }

    /// What the group says to assistive technology: "Ada, Grace and 3 more", "Ada and Grace".
    fn label(names: &[String], shown: usize) -> String {
        let (head, rest) = (&names[..shown], names.len() - shown);
        match (head, rest) {
            ([], _) => String::new(),
            (_, 0) => match head.split_last() {
                Some((last, init)) if !init.is_empty() => format!("{} and {last}", init.join(", ")),
                _ => head.join(", "),
            },
            _ => format!("{} and {rest} more", head.join(", ")),
        }
    }

    pub fn build(self, t: Theme) -> El {
        let side = self.size.px();
        let ring = side + 2.0 * GROUP_RING;
        let overlap = (side * GROUP_OVERLAP).round();
        let ground = self.ground.unwrap_or(t.k.c.bg_base);
        let names: Vec<String> = self.faces.iter().map(|f| f.name.clone()).collect();
        let shown = names.len().min(self.max);
        let rest = names.len() - shown;
        let ringed = |key: String, i: usize, face: El| {
            el().key(key).size(ring, ring).ml(if i == 0 { 0.0 } else { -overlap }).radius(ring / 2.0).fill(ground).center().a11y_hidden().child(face)
        };
        let mut group = row().role("img").label(Self::label(&names, shown)).center_y();
        for (i, face) in self.faces.into_iter().take(shown).enumerate() {
            group = group.child(ringed(format!("face{i}"), i, face.size(self.size).build(t).key("avatar")));
        }
        if rest > 0 {
            let ink = t.tone(Tone::Neutral);
            let more = el()
                .key("count-face")
                .size(side, side)
                .center()
                .radius(side / 2.0)
                .fill(ink.bg)
                .border(t.hair, ink.border)
                .child(text(format!("+{rest}")).key("count").font(t.font(self.size.role())).color(ink.fg));
            group = group.child(ringed("more".to_owned(), shown, more));
        }
        group
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::testing::{both, info, inside, mount};
    use crate::icons;

    #[test]
    fn elements_avatar_initials_come_from_the_first_and_last_words() {
        assert_eq!(initials("Ada Lovelace"), "AL");
        assert_eq!(initials("  grace   brewster  hopper "), "GH");
        assert_eq!(initials("Ada"), "A");
        assert_eq!(initials("élan vital"), "ÉV");
        assert_eq!(initials(""), NO_INITIALS);
        assert_eq!(initials("   "), NO_INITIALS);
    }

    #[test]
    fn elements_avatar_the_same_name_always_wears_the_same_tint() {
        assert_eq!(tint_index("Ada Lovelace", 9), tint_index("  ada lovelace ", 9));
        // Pinned: a change of hash would recolour every avatar in every user's window.
        assert_eq!(tint_index("Ada Lovelace", 9), 6);
        let names = ["Ada", "Grace", "Linus", "Margaret", "Alan", "Edsger", "Barbara", "Ken", "Dennis", "Radia"];
        let used: std::collections::HashSet<_> = names.iter().map(|n| tint_index(n, 9)).collect();
        assert!(used.len() > 3, "names spread over the palette: {used:?}");
        assert!(names.iter().all(|n| tint_index(n, 9) < 9));
        assert_eq!(tint_index("anyone", 0), 0, "an empty palette never indexes out of range");
    }

    #[test]
    fn elements_avatar_wears_its_tint_and_names_itself() {
        fn view(t: Theme<'static>) -> El {
            rune::col()
                .child(Avatar::new("Ada Lovelace").size(AvatarSize::Lg).build(t).key("round"))
                .child(Avatar::new("Sleipnir").size(AvatarSize::Xl).square().icon(&icons::FOLDER).build(t).key("square"))
                .child(Avatar::new("Grace Hopper").size(AvatarSize::Xs).build(t).key("tiny"))
        }
        for t in both() {
            let rt = mount(t, view);
            let (round, square, tiny) = (info(&rt, "round"), info(&rt, "square"), info(&rt, "tiny"));
            let (bg, edge) = t.p.avatars[tint_index("Ada Lovelace", t.p.avatars.len())];
            assert_eq!((round.role, round.label.as_deref()), ("img", Some("Ada Lovelace")));
            assert_eq!((round.rect[2], round.rect[3], round.radius), (AVATAR_LG, AVATAR_LG, AVATAR_LG / 2.0));
            assert_eq!((round.fill, round.border_color), (bg, Some(edge)));
            let letters = inside(&rt, "round", "initials");
            assert_eq!((letters.text.as_deref(), letters.text_color), (Some("AL"), Some(t.p.avatar_fg)));
            assert_eq!((square.rect[2], square.radius), (AVATAR_XL, RADIUS.lg));
            assert_eq!(inside(&rt, "square", "icon").rect[2], (AVATAR_XL * ICON_SHARE).round());
            assert_eq!(inside(&rt, "tiny", "initials").text.as_deref(), Some("G"), "16 pt has room for one letter");
            assert_eq!(tiny.rect[2], AVATAR_XS);
        }
    }

    #[test]
    fn elements_avatar_group_overlaps_its_faces_and_counts_the_rest() {
        fn faces(n: usize) -> Vec<Avatar> {
            ["Ada", "Grace", "Linus", "Margaret", "Alan", "Edsger", "Barbara"].into_iter().take(n).map(Avatar::new).collect()
        }
        fn seven(t: Theme<'static>) -> El {
            AvatarGroup::new(faces(7)).build(t).key("group")
        }
        fn three(t: Theme<'static>) -> El {
            AvatarGroup::new(faces(3)).build(t).key("group")
        }
        fn two_shown(t: Theme<'static>) -> El {
            AvatarGroup::new(faces(5)).max(2).build(t).key("group")
        }
        for t in both() {
            let rt = mount(t, seven);
            let group = info(&rt, "group");
            assert_eq!((group.role, group.label.as_deref()), ("img", Some("Ada, Grace, Linus, Margaret and 3 more")));
            let (a, b) = (info(&rt, "face0"), info(&rt, "face1"));
            let side = AVATAR_MD;
            assert_eq!(a.rect[2], side + 2.0 * GROUP_RING);
            assert_eq!(b.rect[0] - (a.rect[0] + a.rect[2]), -(side * GROUP_OVERLAP).round(), "6 pt on a 24 pt face");
            assert_eq!(b.fill, t.k.c.bg_base, "the ring is the ground");
            assert!(rt.elements().iter().all(|e| e.key.as_deref() != Some("face4")), "four faces, then the count");
            assert_eq!(inside(&rt, "more", "count").text.as_deref(), Some("+3"));

            let rt = mount(t, three);
            assert_eq!(info(&rt, "group").label.as_deref(), Some("Ada, Grace and Linus"));
            assert!(rt.elements().iter().all(|e| e.key.as_deref() != Some("more")), "no count when all show");

            let rt = mount(t, two_shown);
            assert_eq!(info(&rt, "group").label.as_deref(), Some("Ada, Grace and 3 more"));
            assert_eq!(inside(&rt, "more", "count").text.as_deref(), Some("+3"));
        }
    }

    #[test]
    fn elements_avatar_group_label_for_one_and_two() {
        let names = |n: &[&str]| n.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        assert_eq!(AvatarGroup::label(&names(&["Ada"]), 1), "Ada");
        assert_eq!(AvatarGroup::label(&names(&["Ada", "Grace"]), 2), "Ada and Grace");
        assert_eq!(AvatarGroup::label(&[], 0), "");
    }
}
