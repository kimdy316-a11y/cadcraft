//! Shift held at "Select objects" takes what a pick or window finds out of the selection, as in
//! AutoCAD, in commands that share the selection prompt (COPY) and in STRETCH, which has its own.

use cadcraft_engine::{Input, Session};
use cadcraft_geom::Vec2;
use serde_json::json;

/// Two lines side by side, far apart, and the session zoomed to show them.
fn session() -> Session {
    let mut s = Session::new();
    s.execute("line", &json!({ "points": [[0, 0], [0, 10]] })).unwrap();
    s.execute("line", &json!({ "points": [[20, 0], [20, 10]] })).unwrap();
    s.viewport_px = (1000.0, 800.0);
    s.execute("zoom", &json!({ "extents": true })).unwrap();
    s
}

fn window(s: &mut Session, a: (f64, f64), b: (f64, f64)) {
    s.input(Input::Point(Vec2::new(a.0, a.1))).unwrap();
    s.input(Input::Point(Vec2::new(b.0, b.1))).unwrap();
}

#[test]
fn shift_takes_objects_out_of_a_copy_selection() {
    let mut s = session();
    s.start("copy").unwrap();
    window(&mut s, (-5.0, -5.0), (25.0, 15.0));
    assert_eq!(s.selection().len(), 2, "the window found both lines");
    // Shift and a window round the right line takes it out.
    s.shift_select = true;
    window(&mut s, (15.0, -5.0), (25.0, 15.0));
    s.shift_select = false;
    assert_eq!(s.selection().len(), 1, "one left");
    assert!(s.log.iter().any(|l| l.contains("1 removed")), "{:?}", s.log);
    assert!(s.current_prompt().is_some_and(|p| p.message == "Select objects"), "still adding afterwards");
}

#[test]
fn shift_takes_objects_out_of_a_stretch_selection() {
    let mut s = session();
    s.start("stretch").unwrap();
    // A crossing window, right to left, over both lines' top ends.
    window(&mut s, (25.0, 12.0), (-5.0, 8.0));
    assert_eq!(s.selection().len(), 2);
    s.shift_select = true;
    s.input(Input::Point(Vec2::new(20.0, 5.0))).unwrap();
    s.shift_select = false;
    assert_eq!(s.selection().len(), 1, "the picked line came out");
    assert!(s.log.iter().any(|l| l.contains("1 removed")), "{:?}", s.log);
    // The rest stretches as usual: only the left line's top end moves.
    s.input(Input::Enter).unwrap();
    s.input(Input::Point(Vec2::new(0.0, 0.0))).unwrap();
    s.input(Input::Point(Vec2::new(0.0, 5.0))).unwrap();
    let tops: Vec<f64> = s
        .doc()
        .unwrap()
        .model
        .iter()
        .filter_map(|e| match &e.kind {
            cadcraft_engine::doc::EntityKind::Line(l) => Some(l.a.y.max(l.b.y)),
            _ => None,
        })
        .collect();
    assert!(tops.iter().any(|t| *t > 12.0) && tops.iter().any(|t| (*t - 10.0).abs() < 1e-9), "{tops:?}");
}
