//! Authoring polar, XY, alignment and base point parameters and scale, array and polar stretch
//! actions in the Block Editor: written as AutoCAD 2018 writes them, read back, and references
//! change through them.

use cadcraft_engine::Session;
use cadcraft_engine::doc::EntityKind;
use cadcraft_engine::doc::dynblock::{ActionKind, ParameterKind, dynamic_block};
use cadcraft_engine::geom::Vec2;
use serde_json::{Value, json};

fn made(v: Value) -> Value {
    if v["handle"].is_null() { v["handles"][0].clone() } else { v["handle"].clone() }
}

/// Block "B": a 10 × 4 rectangle from the origin, and a reference at (100, 0). The Block Editor
/// is open on it. Returns (the reference, the editor's objects).
fn boxed(s: &mut Session) -> (Value, Vec<String>) {
    let r = made(s.execute("rectang", &json!({ "p1": [0, 0], "p2": [10, 4] })).unwrap());
    s.execute("block", &json!({ "name": "B", "base": [0, 0], "handles": [r], "keep": "delete" })).unwrap();
    let i = s.execute("insert", &json!({ "name": "B", "at": [100, 0] })).unwrap()["handle"].clone();
    s.execute("bedit", &json!({ "name": "B" })).unwrap();
    let objs = s.state().unwrap().doc.model.iter().map(|e| e.handle.hex()).collect();
    (i, objs)
}

/// The rectangle's corners in reference `i`'s block, and how many polylines it has.
fn shape(s: &Session, i: &Value) -> (Vec<(f64, f64)>, usize) {
    let d = s.doc().unwrap();
    let h = cadcraft_engine::cmd::curves::handle_value(i).unwrap();
    let EntityKind::Insert(ins) = &d.entity(h).unwrap().kind else { panic!() };
    let b = d.block(&ins.block).unwrap();
    let polys: Vec<_> = b.entities.iter().filter_map(|e| if let EntityKind::LwPolyline(p) = &e.kind { Some(p.clone()) } else { None }).collect();
    let first = polys.first().map(|p| p.vertices.iter().map(|v| (v.p.x, v.p.y)).collect()).unwrap_or_default();
    (first, polys.len())
}

fn kinds(s: &Session) -> (Vec<String>, Vec<String>) {
    let m = dynamic_block(s.doc().unwrap(), "B").unwrap();
    (m.parameters.iter().map(|p| p.element.clone()).collect(), m.actions.iter().map(|a| a.name.clone()).collect())
}

#[test]
fn a_linear_scale_scales_references() {
    let mut s = Session::new();
    let (i, objs) = boxed(&mut s);
    s.execute("bparameter", &json!({ "type": "linear", "start": [0, 0], "end": [10, 0] })).unwrap();
    s.execute("baction", &json!({ "parameter": "Distance1", "type": "scale", "handles": objs, "at": [5, -3] })).unwrap();
    s.execute("bclose", &json!({})).unwrap();
    assert!(dynamic_block(s.doc().unwrap(), "B").unwrap().actions.iter().any(|a| matches!(a.kind, ActionKind::Scale { .. })));
    s.execute("blocks.reference.set", &json!({ "handle": i, "name": "Distance1", "value": "20" })).unwrap();
    let (c, _) = shape(&s, &i);
    assert!(c.iter().any(|(x, y)| (x - 20.0).abs() < 1e-6 && (y - 8.0).abs() < 1e-6), "doubled: {c:?}");
}

#[test]
fn a_linear_array_repeats_the_objects() {
    let mut s = Session::new();
    let (i, objs) = boxed(&mut s);
    s.execute("bparameter", &json!({ "type": "linear", "start": [0, 0], "end": [10, 0] })).unwrap();
    s.execute("baction", &json!({ "parameter": "Distance1", "type": "array", "handles": objs, "column": 10, "at": [5, -3] })).unwrap();
    s.execute("bclose", &json!({})).unwrap();
    s.execute("blocks.reference.set", &json!({ "handle": i, "name": "Distance1", "value": "30" })).unwrap();
    let (_, n) = shape(&s, &i);
    assert!(n >= 3, "three columns: {n}");
}

#[test]
fn a_polar_parameter_with_polar_stretch_reads_back() {
    let mut s = Session::new();
    let (_, objs) = boxed(&mut s);
    s.execute("bparameter", &json!({ "type": "polar", "start": [0, 2], "end": [10, 2], "labelAt": [5, 5] })).unwrap();
    s.execute("baction", &json!({ "parameter": "Distance1", "type": "polarstretch", "frame": [[8, -1], [12, 5]], "handles": objs, "at": [12, -2] })).unwrap();
    s.execute("bclose", &json!({})).unwrap();
    let m = dynamic_block(s.doc().unwrap(), "B").unwrap();
    assert!(matches!(m.parameters[0].kind, ParameterKind::Polar { .. }));
    assert!(m.actions.iter().any(|a| matches!(a.kind, ActionKind::PolarStretch { .. })), "{:?}", m.actions);
}

#[test]
fn an_xy_parameter_with_four_grips_stretches_from_a_corner() {
    let mut s = Session::new();
    let (i, objs) = boxed(&mut s);
    let p = s.execute("bparameter", &json!({ "type": "xy", "start": [0, 0], "end": [10, 4], "grips": 4 })).unwrap();
    assert_eq!(p["element"], "XY");
    let m = dynamic_block(&s.state().unwrap().doc, "B").unwrap();
    assert_eq!(m.parameters[0].grips.iter().filter(|g| **g != 0).count(), 4, "{:?}", m.parameters[0].grips);
    s.execute("baction", &json!({ "parameter": 1, "type": "stretch", "point": "second", "frame": [[8, 2], [12, 6]], "handles": objs, "at": [12, 6] })).unwrap();
    s.execute("bclose", &json!({})).unwrap();
    let label = match &dynamic_block(s.doc().unwrap(), "B").unwrap().parameters[0].kind {
        ParameterKind::Xy { x_label, .. } => x_label.clone(),
        _ => panic!(),
    };
    s.execute("blocks.reference.set", &json!({ "handle": i, "name": label, "value": "15" })).unwrap();
    let (c, _) = shape(&s, &i);
    assert!(c.iter().any(|(x, y)| (x - 15.0).abs() < 1e-6 && (y - 4.0).abs() < 1e-6), "the right side moved out: {c:?}");
}

#[test]
fn alignment_and_base_point_parameters_read_back() {
    let mut s = Session::new();
    boxed(&mut s);
    s.execute("bparameter", &json!({ "type": "alignment", "base": [0, 0], "end": [10, 0] })).unwrap();
    s.execute("bparameter", &json!({ "type": "base", "at": [5, 2] })).unwrap();
    assert!(s.execute("bparameter", &json!({ "type": "base", "at": [1, 1] })).is_err(), "one base point");
    s.execute("bclose", &json!({})).unwrap();
    let (p, _) = kinds(&s);
    assert_eq!(p, ["Alignment", "Base Point"]);
}

#[test]
fn a_parameter_is_picked_by_its_drawn_dimension_line_and_label() {
    let mut s = Session::new();
    let (_, _) = boxed(&mut s);
    s.execute("bparameter", &json!({ "type": "linear", "start": [0, 0], "end": [10, 0], "labelAt": [5, -3] })).unwrap();
    // The dimension line is drawn 3 below the measured points; pick on it, away from both.
    s.cmdline("baction").unwrap();
    s.input(cadcraft_engine::Input::Point(Vec2::new(5.0, -3.0))).unwrap();
    assert_eq!(s.current_prompt().map(|p| p.message).as_deref(), Some("Enter action type"));
}
