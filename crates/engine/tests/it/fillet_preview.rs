//! FILLET shows the fillet a click would make while the cursor is over the second object, before
//! the click, as AutoCAD does; the drawing is not changed by the preview.

use cadcraft_engine::doc::EntityKind;
use cadcraft_engine::geom::Vec2;
use cadcraft_engine::{Input, Session};
use serde_json::json;

#[test]
fn the_second_object_under_the_cursor_shows_the_fillet() {
    for joined in [false, true] {
        let mut s = Session::new();
        s.settings.osmode = 0;
        s.execute("line", &json!({"points": [[0, 0], [0, 10]]})).unwrap();
        s.execute("line", &json!({"points": [[0, 10], [20, 10]]})).unwrap();
        if joined {
            let all: Vec<String> = s.doc().unwrap().model.iter().map(|e| e.handle.hex()).collect();
            s.execute("join", &json!({ "handles": all })).unwrap();
        }
        s.doc_mut().unwrap().header.set_f64("FILLETRAD", 3.0);
        s.start("fillet").unwrap();
        s.input(Input::Point(Vec2::new(0.0, 5.0))).unwrap();
        let before = s.doc().unwrap().model.iter().count();
        let shown = s.preview(Vec2::new(12.0, 10.0));
        let round = |k: &EntityKind| match k {
            EntityKind::Arc(_) => true,
            EntityKind::LwPolyline(p) => p.vertices.iter().any(|v| v.bulge.abs() > 1e-6),
            _ => false,
        };
        assert!(shown.iter().any(|e| round(&e.kind)), "joined {joined}: the rounded corner is shown");
        assert_eq!(s.doc().unwrap().model.iter().count(), before, "the preview changes nothing");
        assert!(!s.doc().unwrap().model.iter().any(|e| round(&e.kind)), "nothing rounded yet");
        assert!(s.preview(Vec2::new(40.0, 40.0)).is_empty(), "nothing under the cursor: no preview");
        s.input(Input::Point(Vec2::new(12.0, 10.0))).unwrap();
        assert!(s.doc().unwrap().model.iter().any(|e| round(&e.kind)), "the click makes it");
    }
}
