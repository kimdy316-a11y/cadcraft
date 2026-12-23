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
    s.execute("baction", &json!({ "parameter": "Distance1", "type": "polarstretch", "frame": [[8, -1], [12, 5]], "handles": objs, "at": [12, -2] }))
        .unwrap();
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
    s.execute(
        "baction",
        &json!({ "parameter": 1, "type": "stretch", "point": "second", "frame": [[8, 2], [12, 6]], "handles": objs, "at": [12, 6] }),
    )
    .unwrap();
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
    assert_eq!(s.current_prompt().map(|p| p.message).as_deref(), Some("Select action type"));
}

fn prompt(s: &Session) -> Option<String> {
    s.current_prompt().map(|p| p.message)
}

/// A linear stretch set up at the command line: (the session's objects in the editor).
fn stretch_to_frame(s: &mut Session) -> Vec<String> {
    let (_, objs) = boxed(s);
    s.execute("bparameter", &json!({ "type": "linear", "start": [0, 0], "end": [10, 0], "labelAt": [5, -3] })).unwrap();
    s.cmdline("baction").unwrap();
    s.input(cadcraft_engine::Input::Point(Vec2::new(5.0, -3.0))).unwrap();
    s.input(cadcraft_engine::Input::Keyword("Stretch".into())).unwrap();
    objs
}

#[test]
fn stretch_setup_marks_the_point_with_a_red_x_and_the_frame_dashed_blue() {
    use cadcraft_engine::doc::color::{Color, Rgb};
    let mut s = Session::new();
    stretch_to_frame(&mut s);
    assert_eq!(prompt(&s).as_deref(), Some("Specify parameter point to associate with action or enter"));
    // Near the end: the X is drawn there, in red.
    let red: Vec<_> = s.preview(Vec2::new(9.0, 0.5)).into_iter().filter(|e| e.common.color == Color::True(Rgb(0xff, 0x3b, 0x3b))).collect();
    assert_eq!(red.len(), 2, "two strokes of an X");
    let EntityKind::Line(l) = &red[0].kind else { panic!() };
    assert!(((l.a.x + l.b.x) / 2.0 - 10.0).abs() < 1e-9, "at the end point: {l:?}");
    s.input(cadcraft_engine::Input::Point(Vec2::new(9.0, 0.5))).unwrap();
    s.input(cadcraft_engine::Input::Point(Vec2::new(8.0, -1.0))).unwrap();
    // The frame to the cursor: blue dashes, and still the X on the chosen point.
    let shown = s.preview(Vec2::new(12.0, 5.0));
    assert!(shown.iter().filter(|e| e.common.color == Color::True(Rgb(0x4d, 0xa3, 0xff))).count() > 8, "dashed frame");
    assert_eq!(shown.iter().filter(|e| e.common.color == Color::True(Rgb(0xff, 0x3b, 0x3b))).count(), 2);
    // Once picked, the frame stays drawn all round while its objects are chosen.
    s.input(cadcraft_engine::Input::Point(Vec2::new(12.0, 5.0))).unwrap();
    let dashes: Vec<_> = s.preview(Vec2::new(30.0, 30.0)).into_iter().filter(|e| e.common.color == Color::True(Rgb(0x4d, 0xa3, 0xff))).collect();
    let on_left = dashes.iter().any(|e| matches!(&e.kind, EntityKind::Line(l) if (l.a.x - 8.0).abs() < 1e-9 && (l.b.x - 8.0).abs() < 1e-9));
    assert!(on_left, "its left side is drawn too");
}

#[test]
fn enter_at_action_location_places_it_beside_its_point() {
    let mut s = Session::new();
    let objs = stretch_to_frame(&mut s);
    s.input(cadcraft_engine::Input::Enter).unwrap();
    s.input(cadcraft_engine::Input::Point(Vec2::new(8.0, -1.0))).unwrap();
    s.input(cadcraft_engine::Input::Point(Vec2::new(12.0, 5.0))).unwrap();
    assert!(!objs.is_empty());
    // A window round the rectangle at "Select objects", then Enter.
    s.input(cadcraft_engine::Input::Point(Vec2::new(-1.0, -1.0))).unwrap();
    s.input(cadcraft_engine::Input::Point(Vec2::new(11.0, 5.0))).unwrap();
    s.input(cadcraft_engine::Input::Enter).unwrap();
    assert_eq!(prompt(&s).as_deref(), Some("Specify action location"));
    s.input(cadcraft_engine::Input::Enter).unwrap();
    assert!(prompt(&s).is_none(), "done");
    let m = dynamic_block(s.doc().unwrap(), "B").unwrap();
    let a = m.actions.iter().find(|a| matches!(a.kind, ActionKind::Stretch { .. })).expect("a stretch");
    assert!((a.at.x - 10.0).abs() < 1e-6 && a.at.y < 0.0, "just below the end point: {:?}", a.at);
}

#[test]
fn a_selection_box_in_the_block_editor_takes_parameters() {
    let mut s = Session::new();
    boxed(&mut s);
    s.execute("bparameter", &json!({ "type": "linear", "start": [0, 0], "end": [10, 0], "labelAt": [5, -3] })).unwrap();
    let node = dynamic_block(s.doc().unwrap(), "B").unwrap().parameters[0].node;
    // A window round the whole dimension takes it; one round only part of it doesn't, a crossing does.
    assert_eq!(s.elements_in_box(Vec2::new(-1.0, -5.0), Vec2::new(11.0, 1.0), false), [node]);
    assert!(s.elements_in_box(Vec2::new(-1.0, -5.0), Vec2::new(5.0, 1.0), false).is_empty());
    assert_eq!(s.elements_in_box(Vec2::new(-1.0, -5.0), Vec2::new(5.0, 1.0), true), [node]);
    // Dragging the window at the Command prompt picks it.
    s.idle_click(Vec2::new(-1.0, 1.0), false).unwrap();
    s.idle_click(Vec2::new(11.0, -5.0), false).unwrap();
    assert_eq!(s.picked_elements(), [node]);
}

fn block_objects(s: &Session) -> usize {
    let d = s.doc().unwrap();
    d.block("B").unwrap().entities.iter().count()
}

/// U right after BCLOSE saved goes back into the Block Editor as it was, unsaved again; U there
/// takes back what was done in it. Anything done after the close and U works as before.
#[test]
fn undo_after_saving_close_goes_back_into_the_block_editor() {
    let mut s = Session::new();
    boxed(&mut s);
    s.execute("circle", &json!({ "center": [5, 2], "radius": 1 })).unwrap();
    s.execute("bclose", &json!({ "save": true })).unwrap();
    assert_eq!(block_objects(&s), 2, "saved: rectangle and circle");
    assert!(s.state().unwrap().block_editor().is_none());
    s.undo().unwrap();
    let st = s.state().unwrap();
    assert_eq!(st.block_editor(), Some("B"), "back in the editor");
    assert_eq!(st.doc.model.iter().count(), 2, "with the circle drawn in it");
    assert!(st.block_unsaved(), "the circle isn't in the block any more");
    // U in the editor takes the circle back; closing without saving leaves the block as before.
    s.undo().unwrap();
    assert_eq!(s.state().unwrap().doc.model.iter().count(), 1);
    s.execute("bclose", &json!({ "save": false })).unwrap();
    assert_eq!(block_objects(&s), 1);
}

#[test]
fn undo_after_something_else_is_ordinary() {
    let mut s = Session::new();
    boxed(&mut s);
    s.execute("circle", &json!({ "center": [5, 2], "radius": 1 })).unwrap();
    s.execute("bclose", &json!({ "save": true })).unwrap();
    s.execute("line", &json!({ "points": [[0, 50], [10, 50]] })).unwrap();
    s.undo().unwrap();
    assert!(s.state().unwrap().block_editor().is_none(), "the line was taken back, nothing more");
    assert_eq!(block_objects(&s), 2);
    // Closing without saving anything leaves U alone too.
    let mut s = Session::new();
    boxed(&mut s);
    s.execute("bclose", &json!({ "save": false })).unwrap();
    s.undo().unwrap();
    assert!(s.state().unwrap().block_editor().is_none());
}

/// The editor draws rotation, XY, polar, alignment and base point parameters as AutoCAD does:
/// their own marks with the geometry they need, their labels by name, and each action by kind.
#[test]
fn marks_carry_what_autocad_draws() {
    use cadcraft_engine::doc::dynblock::Mark;
    let mut s = Session::new();
    let (_, objs) = boxed(&mut s);
    s.execute("bparameter", &json!({ "type": "rotation", "base": [0, 0], "end": [0, 5], "label": "Swing" })).unwrap();
    s.execute("bparameter", &json!({ "type": "xy", "start": [0, 0], "end": [10, 4], "grips": 4 })).unwrap();
    s.execute("bparameter", &json!({ "type": "polar", "start": [0, 2], "end": [10, 2], "labelAt": [5, 5] })).unwrap();
    s.execute("bparameter", &json!({ "type": "alignment", "base": [0, 0], "end": [10, 0] })).unwrap();
    s.execute("baction", &json!({ "parameter": "Swing", "type": "rotate", "handles": objs, "at": [2, -2] })).unwrap();
    let st = s.state().unwrap();
    let marks = st.block_edit.as_ref().unwrap().marks(&st.doc);
    let rotation = marks.iter().find_map(|m| match m {
        Mark::Rotation { base_angle, label, .. } => Some((*base_angle, label.clone())),
        _ => None,
    });
    let (base_angle, label) = rotation.expect("a rotation mark");
    assert_eq!(label, "Swing");
    assert!(base_angle.y.abs() < 1e-9 && base_angle.x > 0.0, "measured from the X axis: {base_angle:?}");
    assert!(
        marks.iter().any(|m| matches!(m, Mark::Xy { x_label, y_label, .. } if x_label.starts_with('X') && y_label.starts_with('Y'))),
        "{marks:?}"
    );
    assert!(
        marks
            .iter()
            .any(|m| matches!(m, Mark::Polar { label, angle_label, .. } if label.starts_with("Distance") && angle_label.starts_with("Angle"))),
        "{marks:?}"
    );
    assert!(marks.iter().any(|m| matches!(m, Mark::Alignment { .. })), "{marks:?}");
    assert!(marks.iter().any(|m| matches!(m, Mark::Action { kind: "rotate", .. })), "{marks:?}");
    // A window round the box alone misses the XY parameter's dimensions outside it; a bigger one takes it.
    let xy = marks.iter().find_map(|m| match m {
        Mark::Xy { node, .. } => Some(*node),
        _ => None,
    });
    let xy = xy.unwrap();
    assert!(!s.elements_in_box(Vec2::new(-0.1, -0.1), Vec2::new(10.1, 4.1), false).contains(&xy));
    assert!(s.elements_in_box(Vec2::new(-50.0, -50.0), Vec2::new(60.0, 60.0), false).contains(&xy));
}

fn action(s: &Session, name: &str) -> cadcraft_engine::doc::dynblock::Action {
    dynamic_block(s.doc().unwrap(), "B").unwrap().actions.into_iter().find(|a| a.name == name).expect(name)
}

/// BACTIONSET makes a stretch again with a new frame and objects, under its name and where it
/// was; Modify adds to its objects or takes some away; BACTIONRENAME renames it.
#[test]
fn action_selection_set_and_rename() {
    let mut s = Session::new();
    let (_, objs) = boxed(&mut s);
    let c = made(s.execute("circle", &json!({ "center": [5, 2], "radius": 1 })).unwrap());
    s.execute("bparameter", &json!({ "type": "linear", "start": [0, 0], "end": [10, 0], "labelAt": [5, -3] })).unwrap();
    s.execute("baction", &json!({ "parameter": "Distance1", "type": "stretch", "frame": [[8, -1], [11, 5]], "handles": objs, "at": [12, -2] }))
        .unwrap();
    let was = action(&s, "Stretch");
    // New: another frame, the circle with the box.
    let mut both: Vec<Value> = objs.iter().map(|h| json!(h)).collect();
    both.push(c.clone());
    s.execute("bactionset", &json!({ "action": "Stretch", "mode": "new", "frame": [[3, -1], [11, 5]], "handles": both })).unwrap();
    let now = action(&s, "Stretch");
    assert_ne!(now.node, was.node, "made again");
    assert_eq!(now.at, was.at, "where it was");
    assert_eq!(now.selection.len(), 2);
    let ActionKind::Stretch { frame, .. } = &now.kind else { panic!() };
    assert!((frame[0].x - 3.0).abs() < 1e-9, "{frame:?}");
    // Modify: take the circle away, the frame kept.
    s.execute("bactionset", &json!({ "action": "Stretch", "mode": "modify", "remove": [c] })).unwrap();
    let now = action(&s, "Stretch");
    assert_eq!(now.selection.len(), 1);
    let ActionKind::Stretch { frame, .. } = &now.kind else { panic!() };
    assert!((frame[0].x - 3.0).abs() < 1e-9, "the frame kept: {frame:?}");
    // Rename; a name another element has is refused.
    s.execute("bactionrename", &json!({ "action": "Stretch", "name": "Widen" })).unwrap();
    action(&s, "Widen");
    assert!(s.execute("bactionrename", &json!({ "action": "Widen", "name": "Linear" })).is_err());
    // Typed: the action picked, New, the frame, the objects.
    let node = action(&s, "Widen").node;
    s.pick_elements(&[node], false).unwrap();
    s.cmdline("bactionset").unwrap();
    s.input(cadcraft_engine::Input::Keyword("New".into())).unwrap();
    s.input(cadcraft_engine::Input::Point(Vec2::new(8.0, -1.0))).unwrap();
    s.input(cadcraft_engine::Input::Point(Vec2::new(11.0, 5.0))).unwrap();
    s.input(cadcraft_engine::Input::Point(Vec2::new(-1.0, -1.0))).unwrap();
    s.input(cadcraft_engine::Input::Point(Vec2::new(11.0, 5.0))).unwrap();
    s.input(cadcraft_engine::Input::Enter).unwrap();
    assert!(s.current_prompt().is_none(), "done");
    let now = action(&s, "Widen");
    let ActionKind::Stretch { frame, .. } = &now.kind else { panic!() };
    assert!((frame[0].x - 8.0).abs() < 1e-9, "{frame:?}");
}

/// An XY parameter placed at the command line asks where each dimension goes, as a linear one
/// is placed, and keeps those offsets.
#[test]
fn xy_dimensions_are_placed_like_linear_ones() {
    use cadcraft_engine::doc::dynblock::Mark;
    let mut s = Session::new();
    boxed(&mut s);
    s.cmdline("bparameter").unwrap();
    s.input(cadcraft_engine::Input::Keyword("Xy".into())).unwrap();
    for p in [Vec2::new(0.0, 0.0), Vec2::new(10.0, 4.0), Vec2::new(5.0, -2.0), Vec2::new(13.0, 2.0)] {
        s.input(cadcraft_engine::Input::Point(p)).unwrap();
    }
    s.input(cadcraft_engine::Input::Enter).unwrap();
    assert!(s.current_prompt().is_none(), "done: {:?}", s.current_prompt().map(|p| p.message));
    let st = s.state().unwrap();
    let marks = st.block_edit.as_ref().unwrap().marks(&st.doc);
    let found = marks.iter().find_map(|m| match m {
        Mark::Xy { x_offset, y_offset, .. } => Some((*x_offset, *y_offset)),
        _ => None,
    });
    let (x, y) = found.expect("an XY mark");
    assert!((x - 2.0).abs() < 1e-9 && (y - 3.0).abs() < 1e-9, "{x} {y}");
}

/// A picked stretch action has grips at its frame's corners; moving one makes the action again
/// with that frame, under its name, and keeps it picked. BPARAMETERRENAME renames a label.
#[test]
fn stretch_frame_corner_grips_and_label_rename() {
    use cadcraft_engine::doc::dynblock::ElementPoint;
    let mut s = Session::new();
    let (_, objs) = boxed(&mut s);
    let p =
        s.execute("bparameter", &json!({ "type": "linear", "start": [0, 0], "end": [10, 0], "labelAt": [5, -3] })).unwrap()["node"].as_i64().unwrap();
    s.execute("baction", &json!({ "parameter": "Distance1", "type": "stretch", "frame": [[8, -1], [11, 5]], "handles": objs, "at": [12, -2] }))
        .unwrap();
    let node = action(&s, "Stretch").node;
    s.pick_elements(&[node], false).unwrap();
    let grips = s.element_grips();
    assert!(grips.contains(&(node, ElementPoint::Corner(0), Vec2::new(8.0, -1.0))), "{grips:?}");
    assert!(grips.contains(&(node, ElementPoint::Corner(1), Vec2::new(11.0, 5.0))), "{grips:?}");
    s.start_element_grip(node, ElementPoint::Corner(0)).unwrap();
    s.input(cadcraft_engine::Input::Point(Vec2::new(6.0, -2.0))).unwrap();
    let now = action(&s, "Stretch");
    let ActionKind::Stretch { frame, .. } = &now.kind else { panic!() };
    assert!((frame[0].x - 6.0).abs() < 1e-9 && (frame[0].y + 2.0).abs() < 1e-9, "{frame:?}");
    assert_eq!(s.picked_elements(), [now.node], "still picked");
    // Rename Label.
    s.execute("bparameterrename", &json!({ "parameter": p, "name": "Width" })).unwrap();
    let m = dynamic_block(s.doc().unwrap(), "B").unwrap();
    assert_eq!(m.parameters.iter().find(|q| i64::from(q.node) == p).unwrap().kind.label(), Some("Width"));
}

/// BTESTBLOCK opens the block as the editor has it (unsaved too) in a Test Block window: a
/// drawing of its own with one reference, never asking to be saved; the editor stays as it was.
#[test]
fn test_block_window() {
    let mut s = Session::new();
    boxed(&mut s);
    s.execute("circle", &json!({ "center": [5, 2], "radius": 1 })).unwrap();
    let editor = s.active;
    let r = s.execute("btestblock", &json!({})).unwrap();
    assert_eq!(r["block"], "B");
    assert_ne!(s.active, editor, "a window of its own");
    let st = s.state().unwrap();
    assert_eq!(st.test_block.as_deref(), Some("B"));
    let refs: Vec<_> = st.doc.model.iter().collect();
    assert_eq!(refs.len(), 1, "one reference");
    let EntityKind::Insert(i) = &refs[0].kind else { panic!() };
    assert_eq!(st.doc.block(&i.block).map(|b| b.entities.iter().count()), Some(2), "with the unsaved circle");
    s.execute("move", &json!({ "handles": [refs[0].handle.hex()], "from": [0, 0], "to": [5, 0] })).ok();
    assert!(!s.state().unwrap().is_dirty(), "never asks to be saved");
    assert_eq!(s.docs[editor].block_editor(), Some("B"), "the editor stays open");
    assert!(s.docs[editor].block_unsaved());
}

/// BPARAMETERVALUES sets a linear parameter's value set as AutoCAD's Properties does: an
/// increment between limits, or a list; the parameter reads it back.
#[test]
fn value_sets() {
    let mut s = Session::new();
    boxed(&mut s);
    let p =
        s.execute("bparameter", &json!({ "type": "linear", "start": [0, 0], "end": [10, 0], "labelAt": [5, -3] })).unwrap()["node"].as_i64().unwrap();
    s.execute("bparametervalues", &json!({ "parameter": p, "type": "increment", "increment": 5, "minimum": 10, "maximum": 50 })).unwrap();
    let values = |s: &Session| match &dynamic_block(s.doc().unwrap(), "B").unwrap().parameters.iter().find(|q| i64::from(q.node) == p).unwrap().kind {
        ParameterKind::Linear { values, .. } => values.clone(),
        _ => panic!(),
    };
    let v = values(&s);
    assert!(v.has_increment() && v.has_minimum() && v.has_maximum() && !v.is_list(), "{v:?}");
    assert_eq!((v.increment, v.minimum, v.maximum), (5.0, 10.0, 50.0));
    s.execute("bparametervalues", &json!({ "parameter": p, "type": "list", "list": [30, 10, 20, 20] })).unwrap();
    let v = values(&s);
    assert!(v.is_list());
    assert_eq!(v.list, [10.0, 20.0, 30.0]);
    s.execute("bparametervalues", &json!({ "parameter": p, "type": "none" })).unwrap();
    let v = values(&s);
    assert!(!v.is_list() && !v.has_increment());
    assert!(s.execute("bparametervalues", &json!({ "parameter": p, "type": "increment", "increment": 0 })).is_err());
}
