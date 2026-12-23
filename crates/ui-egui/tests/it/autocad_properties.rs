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
    if let Some(d) = shots.filter(|_| !name.is_empty()) {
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
            "General",
            "Color",
            "Layer",
            "Linetype",
            "Linetype scale",
            "Plot style",
            "Lineweight",
            "Transparency",
            "Hyperlink",
            "Thickness",
            "Geometry",
            "Current Vertex",
            "Vertex X",
            "Vertex Y",
            "Start segment width",
            "End segment width",
            "Global width",
            "Elevation",
            "Area",
            "Length",
            "Misc",
            "Closed",
            "Linetype generation",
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
            "General",
            "Color",
            "Layer",
            "Linetype",
            "Linetype scale",
            "Plot style",
            "Lineweight",
            "Transparency",
            "Hyperlink",
            "3D Visualization",
            "Material",
            "Geometry",
            "Position X",
            "Position Y",
            "Position Z",
            "Scale X",
            "Scale Y",
            "Scale Z",
            "Misc",
            "Name",
            "Rotation",
            "Annotative",
            "Block Unit",
            "Unit factor",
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
            "General",
            "Color",
            "Layer",
            "Linetype",
            "Linetype scale",
            "Plot style",
            "Lineweight",
            "Transparency",
            "Hyperlink",
            "Pattern",
            "Type",
            "Pattern name",
            "Annotative",
            "Angle",
            "Scale",
            "Origin X",
            "Origin Y",
            "Spacing",
            "Double",
            "Associative",
            "Island detection style",
            "Background color",
            "Geometry",
            "Elevation",
            "Area",
            "Cumulative Area",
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
            "General",
            "Color",
            "Layer",
            "Geometry",
            "Center X",
            "Center Y",
            "Center Z",
            "Height",
            "Width",
            "Misc",
            "On",
            "Clipped",
            "Display locked",
            "Annotation scale",
            "Standard scale",
            "Custom scale",
            "UCS per viewport",
            "Layer property overrides",
            "Shade plot",
            "Linked to Sheet View",
        ],
    );
    let _ = Handle::parse_hex("1");
}

/// The palette and the dialogs, as the window draws them.
fn window(name: &str, setup: impl FnOnce(&mut CadApp) -> Vec<String>) -> Harness<'static, CadApp> {
    let mut app = CadApp::new(Session::default(), Services::default());
    app.ui.start_tab = false;
    let handles = setup(&mut app);
    app.run("select", json!({ "handles": handles })).unwrap();
    let shots = std::env::var_os("CADCRAFT_PROPS_SHOTS").map(std::path::PathBuf::from);
    let builder = Harness::builder().with_size(vec2(1400.0, 1100.0)).with_context_setup(cadcraft_ui_egui::framework::install_headless);
    let builder = if shots.is_some() { builder.wgpu() } else { builder };
    let mut h = builder.build_ui_state(
        move |ui, app: &mut CadApp| {
            cadcraft_ui_egui::theme::apply(ui.ctx(), egui::Theme::Dark, false);
            app.logic(&ui.ctx().clone());
            app.ui(ui);
        },
        app,
    );
    h.run_steps(4);
    let _ = name;
    h
}

fn shot(h: &mut Harness<'static, CadApp>, name: &str) {
    if let Some(d) = std::env::var_os("CADCRAFT_PROPS_SHOTS").map(std::path::PathBuf::from) {
        std::fs::create_dir_all(&d).unwrap();
        h.render().unwrap().save(d.join(format!("{name}.png"))).unwrap();
    }
}

#[test]
fn mtext_shows_autocads_text_rows_and_its_background_mask_dialog_sets_the_mask() {
    let h = harness("mtext", |app| vec![handle_of(&app.run("mtext", json!({ "at": [0, 0], "text": "ASDFASDF", "height": 2.5 })).unwrap())]);
    shown_in_order(
        &h,
        &[
            "Text",
            "Contents",
            "Style",
            "Annotative",
            "Justify",
            "Direction",
            "Text height",
            "Rotation",
            "Line space factor",
            "Line space distance",
            "Line space style",
            "Background mask",
            "Defined width",
            "Defined height",
            "Columns",
            "Text frame",
            "Geometry",
            "Position X",
            "Position Y",
            "Position Z",
        ],
    );
    drop(h);
    let mut h = window("mtext-mask", |app| vec![handle_of(&app.run("mtext", json!({ "at": [0, 0], "text": "ASDFASDF", "height": 2.5 })).unwrap())]);
    h.get_by_label("Background Mask...").click();
    h.run_steps(3);
    h.get_by_label("Use background mask").click();
    h.run_steps(2);
    shot(&mut h, "mask-dialog");
    h.get_by_label("Use drawing background color").click();
    h.run_steps(2);
    h.get_by_label("OK").click();
    h.run_steps(3);
    let bg = match &h.state().session.doc().unwrap().model.iter().next().unwrap().kind {
        EntityKind::MText(t) => t.background.clone(),
        _ => unreachable!(),
    };
    let bg = bg.expect("the mask is on");
    assert_eq!(bg.mask & 3, 3, "filled with the drawing's background colour");
    assert!((1.0..=5.0).contains(&bg.scale));
}

#[test]
fn a_dimension_has_autocads_fill_color_first_in_its_text_rows() {
    let h = harness("dimension", |app| vec![handle_of(&app.run("dimlinear", json!({ "p1": [0, 0], "p2": [10, 0], "at": [5, 3] })).unwrap())]);
    shown_in_order(&h, &["Fill color", "Text color", "Text height"]);
}

#[test]
fn with_nothing_selected_the_palette_shows_general_plot_style_view_and_misc() {
    let h = harness("no-selection", |_| Vec::new());
    shown_in_order(
        &h,
        &[
            "General",
            "Color",
            "Layer",
            "Linetype",
            "Linetype scale",
            "Lineweight",
            "Transparency",
            "Thickness",
            "Plot style",
            "Plot style table",
            "Plot table attached to",
            "Plot table type",
            "View",
            "Center X",
            "Center Y",
            "Center Z",
            "Height",
            "Width",
            "Misc",
            "Annotation scale",
            "UCS icon On",
            "UCS icon at origin",
            "UCS per viewport",
            "UCS Name",
        ],
    );
}

#[test]
fn lines_circles_and_arcs_show_autocads_geometry_rows() {
    let h = harness("line", |app| vec![handle_of(&app.run("line", json!({ "points": [[0, 0], [10, 5]] })).unwrap())]);
    shown_in_order(&h, &["Start X", "Start Y", "Start Z", "End X", "End Y", "End Z", "Delta X", "Delta Y", "Delta Z", "Length", "Angle"]);
    let h = harness("circle", |app| vec![handle_of(&app.run("circle", json!({ "center": [0, 0], "radius": 5 })).unwrap())]);
    shown_in_order(&h, &["Center X", "Center Y", "Center Z", "Radius", "Diameter", "Circumference", "Area", "Normal X", "Normal Y", "Normal Z"]);
    let h = harness("arc", |app| vec![handle_of(&app.run("arc", json!({ "center": [0, 0], "radius": 5, "start": 0, "end": 90 })).unwrap())]);
    shown_in_order(
        &h,
        &[
            "Center X",
            "Center Y",
            "Center Z",
            "Radius",
            "Start angle",
            "End angle",
            "Total angle",
            "Arc length",
            "Area",
            "Normal X",
            "Normal Y",
            "Normal Z",
        ],
    );
}
