//! The flying lightbox past opening: stepping while open, and closing with Escape.

use rune::{Key, KeyEvent, Mods, Runtime};

use super::*;

/// The rect of the live element keyed `key`, if there is one.
fn rect_of(rt: &Runtime<Fx>, key: &str) -> Option<[f32; 4]> {
    rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key) && !e.exiting).map(|e| e.rect)
}

/// A bare key on the flight fixture, then a frame.
fn press(rt: &mut Runtime<Fx>, key: Key) {
    rt.key(KeyEvent { key, mods: Mods::default() });
    rt.frame(0.0);
}

/// Opens "b" with the flight wired and lets it land.
fn opened(t: Theme<'static>) -> Runtime<Fx> {
    let mut rt = mount_fx(t, true, false);
    click(&mut rt, "g-b");
    image_frames(&mut rt);
    rt
}

#[test]
fn content_lightbox_stepping_swaps_in_place_without_a_flight() {
    for t in both() {
        let mut rt = opened(t);
        let rest = rect_of(&rt, "lb-image");
        let beside = rect_of(&rt, "g-a-image");
        let was_b = info(&rt, "g-b-image-held").rect;
        assert!(rest.is_some() && beside.is_some());
        press(&mut rt, Key::Right);
        assert_eq!(rt.state.viewing, Some(2), "stepped to c");
        for frame in 0..FRAMES {
            rt.frame(FRAME);
            assert_eq!(rect_of(&rt, "lb-image"), rest, "frame {frame}: the lightbox image stays put");
            assert_eq!(rect_of(&rt, "g-b-image"), Some(was_b), "frame {frame}: the thumbnail you left appears in place in the gallery");
            assert_eq!(rect_of(&rt, "g-a-image"), beside, "frame {frame}: the others do not move");
            assert!(rect_of(&rt, "g-c-image").is_none(), "frame {frame}: the one now shown is held, out of the tree");
            assert!(
                rt.elements().into_iter().filter(|e| e.exiting).all(|e| e.key.as_deref() != Some("lb-image")),
                "frame {frame}: the lightbox image does not leave"
            );
        }
        press(&mut rt, Key::Left);
        press(&mut rt, Key::Left);
        assert_eq!(rt.state.viewing, Some(0), "and back, past b");
        for frame in 0..FRAMES {
            rt.frame(FRAME);
            assert_eq!(rect_of(&rt, "lb-image"), rest, "back, frame {frame}: the lightbox image stays put");
            assert_eq!(rect_of(&rt, "g-b-image"), Some(was_b), "back, frame {frame}: b is in place");
        }
    }
}

#[test]
fn content_lightbox_stepping_with_the_next_button_does_not_fly_either() {
    let mut rt = opened(both()[0]);
    let rest = rect_of(&rt, "lb-image");
    let was_b = info(&rt, "g-b-image-held").rect;
    click(&mut rt, "lb-next");
    for frame in 0..FRAMES {
        rt.frame(FRAME);
        assert_eq!(rect_of(&rt, "lb-image"), rest, "frame {frame}");
        assert_eq!(rect_of(&rt, "g-b-image"), Some(was_b), "frame {frame}");
    }
}

#[test]
fn content_lightbox_closing_with_escape_flies_back_and_focus_returns_to_its_thumbnail() {
    for t in both() {
        let mut rt = mount_fx(t, true, false);
        click(&mut rt, "g-b");
        image_frames(&mut rt);
        let thumb = info(&rt, "g-b-image-held").rect;
        press(&mut rt, Key::Escape);
        assert_eq!(rt.state.viewing, None, "Escape closes it");
        let mut widths = Vec::new();
        for _ in 0..FRAMES {
            rt.frame(FRAME);
            if let Some(r) = rect_of(&rt, "g-b-image") {
                widths.push(r[2]);
            }
        }
        assert!(widths.first().is_some_and(|&w| w > thumb[2] * 1.5), "it starts at the lightbox's size: {widths:?}");
        assert!(widths.iter().any(|&w| w > thumb[2] + 1.0 && w < thumb[2] * 1.5), "flies through the sizes between: {widths:?}");
        assert!(widths.windows(2).all(|w| w[1] <= w[0] + 1e-3), "it only shrinks: {widths:?}");
        assert_eq!(rect_of(&rt, "g-b-image"), Some(thumb), "to where its thumbnail rests");
        let focused = rt.elements().into_iter().find(|e| e.focused).and_then(|e| e.key);
        assert_eq!(focused.as_deref(), Some("g-b"), "focus returns to the thumbnail that opened it");
    }
}

#[test]
fn content_lightbox_closing_after_stepping_flies_back_to_the_one_then_shown() {
    let mut rt = opened(both()[0]);
    press(&mut rt, Key::Right);
    settle_fx(&mut rt);
    let thumb = info(&rt, "g-c-image-held").rect;
    press(&mut rt, Key::Escape);
    assert_eq!(rt.state.viewing, None);
    let mut widths = Vec::new();
    for _ in 0..FRAMES {
        rt.frame(FRAME);
        if let Some(r) = rect_of(&rt, "g-c-image") {
            widths.push(r[2]);
        }
    }
    assert!(widths.first().is_some_and(|&w| w > thumb[2] * 1.5), "it starts at the lightbox's size: {widths:?}");
    assert_eq!(rect_of(&rt, "g-c-image"), Some(thumb), "to c's thumbnail");
}

#[test]
fn content_lightbox_keys_its_own_image_so_a_step_never_remounts_it() {
    // The caller keys the image by the picture it shows, as a careless app would.
    let mut rt = mount_fx(both()[0], true, false);
    rt.update(|s, _| s.keyed = true);
    rt.frame(0.0);
    click(&mut rt, "g-b");
    image_frames(&mut rt);
    let rest = rect_of(&rt, "lb-image");
    assert!(rest.is_some(), "the image is `<key>-image` whatever key the caller gave it");
    assert!(rect_of(&rt, "pic-1").is_none(), "the caller's key is not used");
    let was_b = info(&rt, "g-b-image-held").rect;
    press(&mut rt, Key::Right);
    assert_eq!(rt.state.viewing, Some(2));
    for frame in 0..FRAMES {
        rt.frame(FRAME);
        assert_eq!(rect_of(&rt, "lb-image"), rest, "frame {frame}: the lightbox image stays put");
        assert_eq!(rect_of(&rt, "g-b-image"), Some(was_b), "frame {frame}: b appears in place");
    }
}

/// The frames the flight and the scrim take, at rest.
fn settle_fx(rt: &mut Runtime<Fx>) {
    for _ in 0..FRAMES {
        rt.frame(FRAME);
    }
}
