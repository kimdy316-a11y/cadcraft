//! HATCH's Select objects takes open objects that meet end to end round an area as one boundary,
//! as AutoCAD does: a rectangle drawn as four lines, or two lines and an arc.

use cadcraft_engine::Session;
use cadcraft_engine::doc::EntityKind;
use serde_json::json;

fn hatch_loops(s: &Session) -> Vec<usize> {
    s.doc().unwrap().model.iter().filter_map(|e| if let EntityKind::Hatch(h) = &e.kind { Some(h.loops.len()) } else { None }).collect()
}

#[test]
fn four_lines_round_a_rectangle_are_one_boundary() {
    let mut s = Session::new();
    let mut hs = Vec::new();
    // Drawn in no particular order or direction.
    for pts in [[[0, 0], [10, 0]], [[10, 6], [10, 0]], [[0, 6], [10, 6]], [[0, 0], [0, 6]]] {
        hs.push(s.execute("line", &json!({ "points": pts })).unwrap()["handles"][0].clone());
    }
    s.execute("hatch", &json!({ "handles": hs, "pattern": "SOLID" })).unwrap();
    assert_eq!(hatch_loops(&s), vec![1], "one hatch with one loop");
}

#[test]
fn lines_that_do_not_close_are_still_refused() {
    let mut s = Session::new();
    let a = s.execute("line", &json!({ "points": [[0, 0], [10, 0]] })).unwrap()["handles"][0].clone();
    let b = s.execute("line", &json!({ "points": [[10, 0], [10, 6]] })).unwrap()["handles"][0].clone();
    let e = s.execute("hatch", &json!({ "handles": [a, b], "pattern": "SOLID" })).unwrap_err();
    assert!(e.to_string().contains("No closed boundary"), "{e}");
}

#[test]
fn an_arc_and_two_lines_round_an_area() {
    let mut s = Session::new();
    let a = s.execute("line", &json!({ "points": [[0, 0], [10, 0]] })).unwrap()["handles"][0].clone();
    let b = s.execute("line", &json!({ "points": [[0, 0], [0, 10]] })).unwrap()["handles"][0].clone();
    let c = s.execute("arc", &json!({ "center": [0, 0], "start": [10, 0], "end": [0, 10] })).unwrap()["handle"].clone();
    s.execute("hatch", &json!({ "handles": [a, b, c], "pattern": "SOLID" })).unwrap();
    let d = s.doc().unwrap();
    let h = d.model.iter().find_map(|e| if let EntityKind::Hatch(h) = &e.kind { Some(h.clone()) } else { None }).unwrap();
    assert_eq!(h.loops.len(), 1);
    assert!(h.loops[0].vertices.iter().any(|v| v.bulge.abs() > 0.1), "the arc stays an arc");
}
