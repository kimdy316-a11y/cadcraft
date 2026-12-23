//! Sample drawings with dynamic blocks authored the way a user would (BEDIT, BPARAMETER, BACTION,
//! BVSTATE, BSAVE), saved as DXF for checking in another CAD program. Written only when
//! CADCRAFT_SAMPLES names a folder; otherwise the authoring still runs and must succeed.

use cadcraft_engine::Session;
use serde_json::{Value, json};

fn made(v: Value) -> Value {
    if v["handle"].is_null() { v["handles"][0].clone() } else { v["handle"].clone() }
}

fn save(s: &Session, name: &str) {
    let text = cadcraft_io::write_dxf(s.doc().unwrap());
    assert!(cadcraft_io::read_dxf(text.as_bytes()).is_ok(), "{name} reads back");
    if let Some(dir) = std::env::var_os("CADCRAFT_SAMPLES") {
        let dir = std::path::PathBuf::from(dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(name), text).unwrap();
    }
}

/// A door leaf 900 wide, 40 thick, whose width stretches (Linear parameter + Stretch action).
#[test]
fn sample_linear_stretch() {
    let mut s = Session::new();
    let leaf = made(s.execute("rectang", &json!({ "p1": [0, 0], "p2": [900, 40] })).unwrap());
    s.execute("block", &json!({ "name": "DOOR_STRETCH", "base": [0, 0], "handles": [leaf], "keep": "delete" })).unwrap();
    s.execute("insert", &json!({ "name": "DOOR_STRETCH", "at": [0, 0] })).unwrap();
    s.execute("insert", &json!({ "name": "DOOR_STRETCH", "at": [0, 300] })).unwrap();
    s.execute("bedit", &json!({ "name": "DOOR_STRETCH" })).unwrap();
    let leaf = s.doc().unwrap().block("DOOR_STRETCH").map(|_| ()).and(Some(()));
    let _ = leaf;
    let objs: Vec<String> = {
        let st = s.state().unwrap();
        st.doc.model.iter().map(|e| e.handle.hex()).collect()
    };
    s.execute("bparameter", &json!({ "type": "linear", "start": [0, 0], "end": [900, 0], "labelAt": [450, -80], "label": "Width" })).unwrap();
    s.execute("baction", &json!({ "parameter": "Width", "type": "stretch", "frame": [[850, -20], [950, 60]], "handles": objs, "at": [950, -80] }))
        .unwrap();
    s.execute("bclose", &json!({})).unwrap();
    s.execute("blocks.reference.set", &json!({ "handle": made(json!({"handle": find_insert(&s, 1)})), "name": "Width", "value": "1200" })).unwrap();
    save(&s, "sample1_linear_stretch.dxf");
}

/// A table with a chair (circle) that moves anywhere (Point parameter + Move action).
#[test]
fn sample_point_move() {
    let mut s = Session::new();
    let table = made(s.execute("rectang", &json!({ "p1": [0, 0], "p2": [800, 500] })).unwrap());
    let chair = made(s.execute("circle", &json!({ "center": [400, -200], "radius": 150 })).unwrap());
    s.execute("block", &json!({ "name": "TABLE_CHAIR", "base": [0, 0], "handles": [table, chair], "keep": "delete" })).unwrap();
    s.execute("insert", &json!({ "name": "TABLE_CHAIR", "at": [0, 0] })).unwrap();
    s.execute("bedit", &json!({ "name": "TABLE_CHAIR" })).unwrap();
    let chair = {
        let st = s.state().unwrap();
        st.doc.model.iter().find(|e| matches!(e.kind, cadcraft_engine::doc::EntityKind::Circle(_))).unwrap().handle.hex()
    };
    s.execute("bparameter", &json!({ "type": "point", "at": [400, -200], "labelAt": [600, -250], "label": "Chair" })).unwrap();
    s.execute("baction", &json!({ "parameter": "Chair", "type": "move", "handles": [chair], "at": [600, -350] })).unwrap();
    s.execute("bclose", &json!({})).unwrap();
    save(&s, "sample2_point_move.dxf");
}

/// A window drawn open or closed (Visibility parameter with two states).
#[test]
fn sample_visibility() {
    let mut s = Session::new();
    let frame = made(s.execute("rectang", &json!({ "p1": [0, 0], "p2": [1000, 100] })).unwrap());
    let closed = made(s.execute("line", &json!({ "points": [[0, 50], [1000, 50]] })).unwrap());
    let open = made(s.execute("arc", &json!({ "center": [0, 100], "radius": 500, "start": 0, "end": 90 })).unwrap());
    s.execute("block", &json!({ "name": "WINDOW_VIS", "base": [0, 0], "handles": [frame, closed, open], "keep": "delete" })).unwrap();
    s.execute("insert", &json!({ "name": "WINDOW_VIS", "at": [0, 0] })).unwrap();
    s.execute("bedit", &json!({ "name": "WINDOW_VIS" })).unwrap();
    let (line, arc) = {
        let st = s.state().unwrap();
        let find = |arc: bool| {
            st.doc
                .model
                .iter()
                .find(|e| {
                    if arc {
                        matches!(e.kind, cadcraft_engine::doc::EntityKind::Arc(_))
                    } else {
                        matches!(e.kind, cadcraft_engine::doc::EntityKind::Line(_))
                    }
                })
                .unwrap()
                .handle
                .hex()
        };
        (find(false), find(true))
    };
    s.execute("bparameter", &json!({ "type": "visibility", "at": [1100, 150], "label": "State" })).unwrap();
    s.execute("bvstate", &json!({ "rename": "VisibilityState0", "to": "Closed" })).unwrap();
    s.execute("bvhide", &json!({ "handles": [arc.clone()] })).unwrap();
    s.execute("bvstate", &json!({ "new": "Open", "visibility": "show" })).unwrap();
    s.execute("bvhide", &json!({ "handles": [line] })).unwrap();
    s.execute("bclose", &json!({})).unwrap();
    save(&s, "sample3_visibility.dxf");
}

/// The `n`th block reference in model space (0-based).
fn find_insert(s: &Session, n: usize) -> String {
    s.doc().unwrap().model.iter().filter(|e| matches!(e.kind, cadcraft_engine::doc::EntityKind::Insert(_))).nth(n).unwrap().handle.hex()
}

/// A door swing (a leaf and an arc) that turns about its hinge (Rotation parameter + Rotate action).
#[test]
fn sample_rotation() {
    let mut s = Session::new();
    let leaf = made(s.execute("rectang", &json!({ "p1": [0, 0], "p2": [40, 900] })).unwrap());
    let swing = made(s.execute("arc", &json!({ "center": [0, 0], "radius": 900, "start": 0, "end": 90 })).unwrap());
    s.execute("block", &json!({ "name": "DOOR_ROTATE", "base": [0, 0], "handles": [leaf, swing], "keep": "delete" })).unwrap();
    s.execute("insert", &json!({ "name": "DOOR_ROTATE", "at": [0, 0] })).unwrap();
    s.execute("insert", &json!({ "name": "DOOR_ROTATE", "at": [2000, 0] })).unwrap();
    s.execute("bedit", &json!({ "name": "DOOR_ROTATE" })).unwrap();
    let objs: Vec<String> = s.state().unwrap().doc.model.iter().map(|e| e.handle.hex()).collect();
    s.execute("bparameter", &json!({ "type": "rotation", "base": [0, 0], "end": [0, 900], "label": "Swing" })).unwrap();
    s.execute("baction", &json!({ "parameter": "Swing", "handles": objs, "at": [300, -200] })).unwrap();
    s.execute("bclose", &json!({})).unwrap();
    s.execute("blocks.reference.set", &json!({ "handle": find_insert(&s, 1), "name": "Swing", "value": "45" })).unwrap();
    save(&s, "sample4_rotation.dxf");
}

/// A door that opens left or right (Flip parameter + Flip action on the hinge line).
#[test]
fn sample_flip() {
    let mut s = Session::new();
    let leaf = made(s.execute("rectang", &json!({ "p1": [0, 0], "p2": [40, 900] })).unwrap());
    let swing = made(s.execute("arc", &json!({ "center": [0, 0], "radius": 900, "start": 0, "end": 90 })).unwrap());
    s.execute("block", &json!({ "name": "DOOR_FLIP", "base": [0, 0], "handles": [leaf, swing], "keep": "delete" })).unwrap();
    s.execute("insert", &json!({ "name": "DOOR_FLIP", "at": [0, 0] })).unwrap();
    s.execute("insert", &json!({ "name": "DOOR_FLIP", "at": [3000, 0] })).unwrap();
    s.execute("bedit", &json!({ "name": "DOOR_FLIP" })).unwrap();
    let objs: Vec<String> = s.state().unwrap().doc.model.iter().map(|e| e.handle.hex()).collect();
    s.execute("bparameter", &json!({ "type": "flip", "base": [0, -100], "end": [0, 1000], "labelAt": [100, 1050], "label": "Hand" })).unwrap();
    s.execute("baction", &json!({ "parameter": "Hand", "handles": objs, "at": [-300, -200] })).unwrap();
    s.execute("bclose", &json!({})).unwrap();
    s.execute("blocks.reference.set", &json!({ "handle": find_insert(&s, 1), "name": "Hand", "value": "Flipped" })).unwrap();
    save(&s, "sample5_flip.dxf");
}

/// A block with every newer item, one block each: XY stretch, polar stretch, scale, array,
/// alignment, base point with a point move.
#[test]
fn sample_more() {
    let mut s = Session::new();
    let make = |s: &mut Session, name: &str, at: f64| -> Vec<String> {
        let r = made(s.execute("rectang", &json!({ "p1": [0, 0], "p2": [400, 300] })).unwrap());
        s.execute("block", &json!({ "name": name, "base": [0, 0], "handles": [r], "keep": "delete" })).unwrap();
        s.execute("insert", &json!({ "name": name, "at": [at, 0] })).unwrap();
        s.execute("bedit", &json!({ "name": name })).unwrap();
        s.state().unwrap().doc.model.iter().map(|e| e.handle.hex()).collect()
    };
    let o = make(&mut s, "S_XY", 0.0);
    s.execute("bparameter", &json!({ "type": "xy", "start": [0, 0], "end": [400, 300], "grips": 4 })).unwrap();
    s.execute(
        "baction",
        &json!({ "parameter": 1, "type": "stretch", "point": "second", "frame": [[350, 250], [450, 350]], "handles": o, "at": [450, 350] }),
    )
    .unwrap();
    s.execute("bclose", &json!({})).unwrap();
    let o = make(&mut s, "S_POLAR", 800.0);
    s.execute("bparameter", &json!({ "type": "polar", "start": [0, 150], "end": [400, 150], "labelAt": [200, 200] })).unwrap();
    s.execute(
        "baction",
        &json!({ "parameter": "Distance1", "type": "polarstretch", "frame": [[350, -50], [450, 350]], "handles": o, "at": [450, -50] }),
    )
    .unwrap();
    s.execute("bclose", &json!({})).unwrap();
    let o = make(&mut s, "S_SCALE", 1600.0);
    s.execute("bparameter", &json!({ "type": "linear", "start": [0, 0], "end": [400, 0], "labelAt": [200, -60] })).unwrap();
    s.execute("baction", &json!({ "parameter": "Distance1", "type": "scale", "handles": o, "at": [200, -120] })).unwrap();
    s.execute("bclose", &json!({})).unwrap();
    let o = make(&mut s, "S_ARRAY", 2400.0);
    s.execute("bparameter", &json!({ "type": "linear", "start": [0, 0], "end": [400, 0], "labelAt": [200, -60] })).unwrap();
    s.execute("baction", &json!({ "parameter": "Distance1", "type": "array", "handles": o, "column": 400, "at": [200, -120] })).unwrap();
    s.execute("bclose", &json!({})).unwrap();
    make(&mut s, "S_ALIGN", 3200.0);
    s.execute("bparameter", &json!({ "type": "alignment", "base": [0, 0], "end": [400, 0] })).unwrap();
    s.execute("bclose", &json!({})).unwrap();
    let o = make(&mut s, "S_BASE", 4000.0);
    s.execute("bparameter", &json!({ "type": "base", "at": [200, 150] })).unwrap();
    s.execute("bparameter", &json!({ "type": "point", "at": [400, 0], "labelAt": [450, -50] })).unwrap();
    s.execute("baction", &json!({ "parameter": "Position1", "type": "move", "handles": o, "at": [450, -100] })).unwrap();
    s.execute("bclose", &json!({})).unwrap();
    save(&s, "sample6_more.dxf");
}
