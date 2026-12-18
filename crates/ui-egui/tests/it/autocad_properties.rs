//! One selected object's Properties as AutoCAD lists them, in its grid of name and value cells
//! under group titles: a polyline, a block reference, a hatch and a layout viewport each show
//! AutoCAD's groups and rows in AutoCAD's order, and edits there change the object.

use cadcraft_engine::Session;
use cadcraft_engine::doc::{EntityKind, Handle};
use cadcraft_ui_egui::{CadApp, Services};
use egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::{Value, json};

/// The palette with the objects `setup` returns selected; pictures go to CADCRAFT_PROPS_SHOTS.
fn harness(name: &str, setup: impl FnOnce(&mut CadApp) -> Vec<String>) -> Harness<'static, CadApp> {
    let mut app = CadApp::new(Session::default(), Services::default());
    let handles = setup(&mut app);
    app.run("select", json!({ "handles": handles })).unwrap();
    let shots = std::env::var_os("CADCRAFT_PROPS_SHOTS").map(std::path::PathBuf::from);
    let builder = Harness::builder().with_size(vec2(420.0, 1300.0));
    let builder = if shots.is_some() { builder.wgpu() } else { builder };
    let mut h = builder.build_ui_state(
        move |ui, app: &mut CadApp| {
            cadcraft_ui_egui::theme::apply(ui.ctx(), egui::Theme::Dark, false);
            app.logic(&ui.ctx().clone());
            cadcraft_ui_egui::palettes::right_palettes(app, ui);
        },
        app,
    );
    h.run_steps(4);
    if let Some(d) = shots {
        std::fs::create_dir_all(&d).unwrap();
        h.render().unwrap().save(d.join(format!("{name}.png"))).unwrap();
    }
    h
}

/// The rows' names top to bottom, as the palette shows them (group titles included).
fn shown_in_order(h: &Harness<'static, CadApp>, names: &[&str]) {
    let mut last = f32::MIN;
    for n in names {
        let node = h.query_all_by_label(n).last().unwrap_or_else(|| panic!("no row {n}"));
        let y = node.rect().top();
        assert!(y > last, "{n} comes after the row before it");
        last = y;
    }
}

fn handle_of(v: &Value) -> String {
    v["handle"].as_str().or_else(|| v["handles"][0].as_str()).unwrap().to_string()
}

#[test]
fn a_polyline_shows_autocads_rows_and_steps_through_its_vertices() {
    let mut h = harness("polyline", |app| vec![handle_of(&app.run("rectang", json!({ "p1": [0, 0], "p2": [40, 60] })).unwrap())]);
    shown_in_order(
        &h,
        &[
            "General", "Color", "Layer", "Linetype", "Linetype scale", "Plot style", "Lineweight", "Transparency", "Hyperlink", "Thickness",
            "Geometry", "Current Vertex", "Vertex X", "Vertex Y", "Start segment width", "End segment width", "Global width", "Elevation",
            "Area", "Length", "Misc", "Closed", "Linetype generation",
        ],
    );
    // The up arrow goes to the next vertex: its point shows.
    h.get_by_label("Next vertex").click();
    h.run_steps(3);
    let p = match &h.state().session.doc().unwrap().model.iter().next().unwrap().kind {
        EntityKind::LwPolyline(p) => p.clone(),
        _ => unreachable!(),
    };
    let x = format!("{:.4}", p.vertices[1].p.x);
    assert!(h.query_all_by_label(&x).next().is_some() || h.query_all_by_value(&x).next().is_some(), "vertex 2's X ({x}) shows");
}

#[test]
fn a_block_reference_shows_3d_visualization_geometry_and_misc() {
    let h = harness("block", |app| {
        let line = handle_of(&app.run("line", json!({ "points": [[0, 0], [10, 0]] })).unwrap());
        app.run("block", json!({ "name": "Door", "base": [0, 0], "handles": [line], "keep": "delete" })).unwrap();
        vec![handle_of(&app.run("insert", json!({ "name": "Door", "at": [100, 50] })).unwrap())]
    });
    shown_in_order(
        &h,
        &[
            "General", "Color", "Layer", "Linetype", "Linetype scale", "Plot style", "Lineweight", "Transparency", "Hyperlink",
            "3D Visualization", "Material", "Geometry", "Position X", "Position Y", "Position Z", "Scale X", "Scale Y", "Scale Z", "Misc",
            "Name", "Rotation", "Annotative", "Block Unit", "Unit factor",
        ],
    );
    assert!(h.query_by_label("Thickness").is_none(), "a block reference has no Thickness");
}

#[test]
fn a_hatch_shows_its_pattern_then_geometry() {
    let h = harness("hatch", |app| {
        app.run("rectang", json!({ "p1": [0, 0], "p2": [40, 60] })).unwrap();
        let r = app.run("hatch", json!({ "points": [[20, 30]], "pattern": "ANSI31" })).unwrap();
        vec![r["handles"].get(0).or(r.get("handle")).and_then(Value::as_str).unwrap().to_string()]
    });
    shown_in_order(
        &h,
        &[
            "General", "Color", "Layer", "Linetype", "Linetype scale", "Plot style", "Lineweight", "Transparency", "Hyperlink", "Pattern",
            "Type", "Pattern name", "Annotative", "Angle", "Scale", "Origin X", "Origin Y", "Spacing", "Double", "Associative",
            "Island detection style", "Background color", "Geometry", "Elevation", "Area", "Cumulative Area",
        ],
    );
}

#[test]
fn a_layout_viewport_shows_autocads_misc_rows() {
    let h = harness("viewport", |app| {
        app.run("layout.set", json!({ "name": "Layout1" })).unwrap();
        let r = app.run("mview", json!({ "p1": [20, 20], "p2": [220, 120] })).unwrap();
        vec![r["viewports"][0].as_str().unwrap().to_string()]
    });
    shown_in_order(
        &h,
        &[
            "General", "Color", "Layer", "Geometry", "Center X", "Center Y", "Center Z", "Height", "Width", "Misc", "On", "Clipped",
            "Display locked", "Annotation scale", "Standard scale", "Custom scale", "UCS per viewport", "Layer property overrides",
            "Shade plot", "Linked to Sheet View",
        ],
    );
    let _ = Handle::parse_hex("1");
}
