//! A layout viewport changed the ways a selected one is in AutoCAD: Scale to fit, display on/off,
//! its place and size on the sheet (Properties), and its centre grip, which moves it.

use cadcraft_doc::{EntityKind, Handle, Viewport};
use cadcraft_engine::Session;
use cadcraft_geom::Vec2;
use serde_json::json;

fn setup() -> (Session, Handle) {
    let mut s = Session::new();
    s.execute("line", &json!({ "points": [[0, 0], [100, 50]] })).unwrap();
    s.execute("layout.set", &json!({ "name": "Layout1" })).unwrap();
    let r = s.execute("mview", &json!({ "p1": [20, 20], "p2": [220, 120] })).unwrap();
    let h = Handle::parse_hex(r["viewports"][0].as_str().unwrap()).unwrap();
    (s, h)
}

fn vp(s: &Session, h: Handle) -> Viewport {
    match &s.doc().unwrap().entity(h).unwrap().kind {
        EntityKind::Viewport(v) => v.clone(),
        _ => panic!("not a viewport"),
    }
}

fn scale(v: &Viewport) -> f64 {
    v.height / v.view_height
}

#[test]
fn scale_to_fit_after_a_scale_shows_the_whole_model_again() {
    let (mut s, h) = setup();
    let fitted = scale(&vp(&s, h));
    s.execute("viewport.set", &json!({ "handle": h.hex(), "scale": "1:1000" })).unwrap();
    assert!(scale(&vp(&s, h)) < fitted / 10.0);
    s.execute("viewport.set", &json!({ "handle": h.hex(), "fit": true })).unwrap();
    let v = vp(&s, h);
    assert!((scale(&v) - fitted).abs() < fitted * 1e-6, "fit gives the extents scale back");
    // The model's middle is the view's middle.
    assert!((v.view_center - Vec2::new(50.0, 25.0)).len() < 1e-6);
}

#[test]
fn a_locked_viewport_refuses_scale_to_fit() {
    let (mut s, h) = setup();
    s.execute("viewport.set", &json!({ "handle": h.hex(), "locked": true })).unwrap();
    let before = vp(&s, h);
    assert!(s.execute("viewport.set", &json!({ "handle": h.hex(), "fit": true })).is_err());
    assert_eq!(vp(&s, h).view_height, before.view_height);
}

#[test]
fn display_off_and_on_and_the_sheet_box_from_properties() {
    let (mut s, h) = setup();
    s.execute("viewport.set", &json!({ "handle": h.hex(), "on": false })).unwrap();
    assert!(!vp(&s, h).on);
    s.execute("viewport.set", &json!({ "handle": h.hex(), "on": true })).unwrap();
    assert!(vp(&s, h).on);
    let before = vp(&s, h);
    s.execute("viewport.set", &json!({ "handle": h.hex(), "paperCenter": [150, 90], "height": before.height * 2.0, "width": before.width + 10.0 }))
        .unwrap();
    let v = vp(&s, h);
    assert_eq!((v.center.x, v.center.y), (150.0, 90.0));
    assert!(v.height > before.height && v.width > before.width);
    // A taller window shows more of the model at the same scale.
    assert!((scale(&v) - scale(&before)).abs() < scale(&before) * 1e-9);
    assert!(v.view_height > before.view_height);
    // Undo puts it back in one step.
    s.undo().unwrap();
    assert_eq!(vp(&s, h).center, before.center);
}

#[test]
fn the_centre_grip_moves_the_viewport_with_its_view() {
    let (mut s, h) = setup();
    let before = vp(&s, h);
    let grips = s.grips_of(h).unwrap();
    assert_eq!(grips.len(), 5, "four corners and the centre");
    let c = grips[4];
    assert!((c - before.center.xy()).len() < 1e-9);
    s.grip_edit(h, 4, c + Vec2::new(30.0, -5.0), cadcraft_engine::grips::GripMode::Stretch).unwrap();
    let v = vp(&s, h);
    assert!((v.center.xy() - (before.center.xy() + Vec2::new(30.0, -5.0))).len() < 1e-9);
    assert_eq!((v.width, v.height, v.view_center, v.view_height), (before.width, before.height, before.view_center, before.view_height));
}
