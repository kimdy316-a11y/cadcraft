//! Authoring rotation and flip parameters with rotate and flip actions in the Block Editor
//! (BPARAMETER, BACTION): written as AutoCAD 2018 writes them, and references to the block turn and
//! mirror through them.

use cadcraft_engine::doc::EntityKind;
use cadcraft_engine::doc::dynblock::{ActionKind, ParameterKind, dynamic_block};
use cadcraft_engine::geom::Vec2;
use cadcraft_engine::{Input, Session};
use serde_json::{Value, json};

fn made(v: Value) -> Value {
    if v["handle"].is_null() { v["handles"][0].clone() } else { v["handle"].clone() }
}

/// Block "Arrow": a line from (0,0) to (10,0), base point (0,0), and a reference at (100,0).
/// Returns the reference's handle; the Block Editor is open on the block.
fn arrow(s: &mut Session) -> Value {
    let l = made(s.execute("line", &json!({ "points": [[0, 0], [10, 0]] })).unwrap());
    s.execute("block", &json!({ "name": "Arrow", "base": [0, 0], "handles": [l], "keep": "delete" })).unwrap();
    let i = s.execute("insert", &json!({ "name": "Arrow", "at": [100, 0] })).unwrap()["handle"].clone();
    s.execute("bedit", &json!({ "name": "Arrow" })).unwrap();
    i
}

fn editor_objects(s: &Session) -> Vec<String> {
    s.state().unwrap().doc.model.iter().map(|e| e.handle.hex()).collect()
}

/// The far end of the line in reference `i`'s block (block coordinates).
fn tip(s: &Session, i: &Value) -> Vec2 {
    let d = s.doc().unwrap();
    let h = cadcraft_engine::cmd::curves::handle_value(i).unwrap();
    let EntityKind::Insert(ins) = &d.entity(h).unwrap().kind else { panic!() };
    let b = d.block(&ins.block).unwrap();
    b.entities.iter().find_map(|e| if let EntityKind::Line(l) = &e.kind { Some(l.b.xy()) } else { None }).unwrap()
}

#[test]
fn a_rotation_parameter_and_rotate_action_turn_references() {
    let mut s = Session::new();
    let i = arrow(&mut s);
    let objs = editor_objects(&s);
    let p = s.execute("bparameter", &json!({ "type": "rotation", "base": [0, 0], "end": [5, 0] })).unwrap();
    assert_eq!(p["label"], "Angle1");
    s.execute("baction", &json!({ "parameter": "Angle1", "handles": objs, "at": [3, -3] })).unwrap();
    s.execute("bclose", &json!({})).unwrap();
    let m = dynamic_block(s.doc().unwrap(), "Arrow").unwrap();
    assert!(matches!(m.parameters[0].kind, ParameterKind::Rotation { .. }));
    assert!(m.actions.iter().any(|a| matches!(a.kind, ActionKind::Rotate { .. })), "{:?}", m.actions);
    s.execute("blocks.reference.set", &json!({ "handle": i, "name": "Angle1", "value": "90" })).unwrap();
    let t = tip(&s, &i);
    assert!(t.near(Vec2::new(0.0, 10.0), 1e-6), "turned a quarter: {t:?}");
}

#[test]
fn a_flip_parameter_and_flip_action_mirror_references() {
    let mut s = Session::new();
    let i = arrow(&mut s);
    let objs = editor_objects(&s);
    // Reflection line: the Y axis.
    s.execute("bparameter", &json!({ "type": "flip", "base": [0, -5], "end": [0, 5], "labelAt": [1, 6] })).unwrap();
    s.execute("baction", &json!({ "parameter": "Flip state1", "handles": objs, "at": [-3, -3] })).unwrap();
    s.execute("bclose", &json!({})).unwrap();
    s.execute("blocks.reference.set", &json!({ "handle": i, "name": "Flip state1", "value": "Flipped" })).unwrap();
    let t = tip(&s, &i);
    assert!(t.near(Vec2::new(-10.0, 0.0), 1e-6), "mirrored: {t:?}");
}

#[test]
fn rotation_and_flip_are_asked_as_autocad_asks() {
    let mut s = Session::new();
    arrow(&mut s);
    let pt = |s: &mut Session, x: f64, y: f64| s.input(Input::Point(Vec2::new(x, y))).unwrap();
    let prompt = |s: &Session| s.current_prompt().map(|p| p.message).unwrap_or_default();
    s.cmdline("bparameter rotation").unwrap();
    assert_eq!(prompt(&s), "Specify base point");
    pt(&mut s, 0.0, 0.0);
    assert_eq!(prompt(&s), "Specify radius of parameter");
    pt(&mut s, 5.0, 0.0);
    assert_eq!(prompt(&s), "Specify default rotation angle");
    s.cmdline("90").unwrap();
    assert_eq!(prompt(&s), "Enter number of grips");
    s.input(Input::Enter).unwrap();
    assert!(s.running.is_none());
    s.cmdline("bparameter flip").unwrap();
    assert_eq!(prompt(&s), "Specify base point of reflection line");
    pt(&mut s, 0.0, -5.0);
    pt(&mut s, 0.0, 5.0);
    assert_eq!(prompt(&s), "Specify label location");
    pt(&mut s, 1.0, 6.0);
    s.input(Input::Enter).unwrap();
    let m = dynamic_block(&s.state().unwrap().doc, "Arrow").unwrap();
    assert_eq!(m.parameters.len(), 2);
    let ParameterKind::Rotation { end, .. } = &m.parameters[0].kind else { panic!() };
    assert!(end.xy().near(Vec2::new(0.0, 5.0), 1e-9), "the radius at the default angle: {end:?}");
    // BACTION on the rotation parameter: its one action type, then objects.
    s.cmdline("baction").unwrap();
    pt(&mut s, 0.0, 5.0);
    assert_eq!(prompt(&s), "Select action type");
    s.input(Input::Enter).unwrap();
    assert_ne!(prompt(&s), "Select action type", "Enter takes Rotate");
}
