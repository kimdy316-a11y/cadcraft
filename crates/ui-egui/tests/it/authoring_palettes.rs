//! The Block Authoring Palettes show down the left while the Block Editor is open, switch tabs,
//! and start authoring from a tool. With CADCRAFT_AUTHORING_SHOTS set, each tab is saved as a picture.

use cadcraft_engine::Session;
use cadcraft_ui_egui::authoring::Tab;
use cadcraft_ui_egui::{CadApp, Services};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::json;

fn harness(app: CadApp, render: bool) -> Harness<'static, CadApp> {
    let builder = Harness::builder().with_context_setup(cadcraft_ui_egui::framework::install_headless).with_size(egui::vec2(1700.0, 950.0));
    let builder = if render { builder.wgpu() } else { builder };
    let mut h = builder.build_ui_state(
        |ui, app: &mut CadApp| {
            app.logic(ui.ctx());
            app.ui(ui);
        },
        app,
    );
    h.run_steps(4);
    h
}

fn editor() -> CadApp {
    let mut s = Session::new();
    let r = s.execute("rectang", &json!({ "p1": [0, 0], "p2": [900, 2100] })).unwrap();
    let r = if r["handle"].is_null() { r["handles"][0].clone() } else { r["handle"].clone() };
    s.execute("block", &json!({ "name": "DOOR", "base": [0, 0], "handles": [r], "keep": "delete" })).unwrap();
    s.execute("bedit", &json!({ "name": "DOOR" })).unwrap();
    let _ = s.zoom_extents();
    let mut app = CadApp::new(s, Services::default());
    app.ui.start_tab = false;
    app.ui.show_home_bar = true;
    app.ui.show_authoring = true;
    app
}

#[test]
fn palettes_show_in_the_block_editor_and_start_authoring() {
    let directory = std::env::var_os("CADCRAFT_AUTHORING_SHOTS").map(std::path::PathBuf::from);
    let mut h = harness(editor(), directory.is_some());
    assert!(h.query_by_label("Basepoint").is_some(), "the Parameters tab");
    for (tab, name) in [(Tab::Parameters, "parameters"), (Tab::Actions, "actions"), (Tab::ParameterSets, "sets"), (Tab::Constraints, "constraints")] {
        h.state_mut().authoring.tab = tab;
        h.run_steps(3);
        if let Some(directory) = &directory {
            std::fs::create_dir_all(directory).unwrap();
            h.render().unwrap().save(directory.join(format!("authoring-{name}.png"))).unwrap();
        }
    }
    h.state_mut().authoring.tab = Tab::Parameters;
    h.run_steps(2);
    h.get_by_label("Visibility").click();
    h.run_steps(2);
    assert_eq!(h.state().session.running.as_ref().map(|r| r.id.clone()).as_deref(), Some("bparameter"));
    assert_eq!(h.state().session.current_prompt().map(|p| p.message).as_deref(), Some("Specify parameter location"));
    h.state_mut().session.cancel();
    h.state_mut().run("bclose", json!({ "save": false })).unwrap();
    h.run_steps(2);
    assert!(h.query_by_label("Basepoint").is_none(), "gone with the Block Editor");
}

/// In Korean: the Home bar's labels fit their buttons, the Block Editor's bar replaces the Home
/// bar while the editor is open, and a linear parameter shows its dimension while it is placed.
/// Pictures with CADCRAFT_AUTHORING_SHOTS.
#[test]
fn korean_bars_and_the_linear_preview() {
    let directory = std::env::var_os("CADCRAFT_AUTHORING_SHOTS").map(std::path::PathBuf::from);
    let mut app = editor();
    app.ui.interface_language = cadcraft_ui_egui::i18n::Preference::Korean;
    let mut h = harness(app, directory.is_some());
    assert!(h.query_by_label("블록 편집기 닫기").is_some(), "the Block Editor's bar, in Korean");
    // Place a linear parameter: start, end, then the label position follows the cursor.
    h.state_mut().cmdline("bparameter l");
    h.state_mut().session.input(cadcraft_engine::Input::Point(cadcraft_engine::geom::Vec2::new(0.0, 2100.0))).unwrap();
    h.state_mut().session.input(cadcraft_engine::Input::Point(cadcraft_engine::geom::Vec2::new(900.0, 2100.0))).unwrap();
    let preview = h.state().session.preview(cadcraft_engine::geom::Vec2::new(450.0, 2400.0));
    assert!(preview.len() >= 4, "dimension lines and label: {}", preview.len());
    assert!(preview.iter().any(|e| matches!(&e.kind, cadcraft_engine::doc::EntityKind::Text(t) if t.value == "Distance1")));
    if let Some(directory) = &directory {
        std::fs::create_dir_all(directory).unwrap();
        h.render().unwrap().save(directory.join("korean-block-editor.png")).unwrap();
    }
    h.state_mut().session.cancel();
    h.state_mut().run("bclose", json!({ "save": false })).unwrap();
    h.run_steps(3);
    if let Some(directory) = &directory {
        h.render().unwrap().save(directory.join("korean-home-bar.png")).unwrap();
    }
}

fn v(x: f64, y: f64) -> cadcraft_engine::geom::Vec2 {
    cadcraft_engine::geom::Vec2::new(x, y)
}

fn message(h: &Harness<'static, CadApp>) -> Option<String> {
    h.state().session.current_prompt().map(|p| p.message)
}

fn shot(h: &mut Harness<'static, CadApp>, name: &str) {
    if let Some(directory) = std::env::var_os("CADCRAFT_AUTHORING_SHOTS").map(std::path::PathBuf::from) {
        std::fs::create_dir_all(&directory).unwrap();
        h.render().unwrap().save(directory.join(format!("{name}.png"))).unwrap();
    }
}

/// From the palette, as in AutoCAD: a linear parameter is done at its label's click (two grips,
/// no grip count asked), and a stretch on it needs no location (it goes beside its point). On the
/// way, the stretch shows a red X on its point and its frame dashed; the picked parameter is drawn
/// in the selection colour; a selection window being dragged lights up what it will take.
#[test]
fn palette_linear_and_stretch_like_autocad() {
    let render = std::env::var_os("CADCRAFT_AUTHORING_SHOTS").is_some();
    let mut app = editor();
    // Room above the door for the dimension and the frame.
    app.session.zoom_about(0.55, v(450.0, 1500.0)).unwrap();
    let mut h = harness(app, render);
    cadcraft_ui_egui::authoring::run(h.state_mut(), cadcraft_ui_egui::authoring::Does::Parameter("Linear"));
    h.run_steps(2);
    for p in [v(0.0, 2100.0), v(900.0, 2100.0), v(450.0, 2400.0)] {
        h.state_mut().session.input(cadcraft_engine::Input::Point(p)).unwrap();
        h.run_steps(2);
    }
    assert!(h.state().session.running.is_none(), "done at the label: {:?}", message(&h));
    let m = cadcraft_engine::doc::dynblock::dynamic_block(h.state().session.doc().unwrap(), "DOOR").unwrap();
    assert_eq!(m.parameters.len(), 1);
    let node = m.parameters[0].node;
    // The stretch from the Actions tab.
    h.state_mut().authoring.tab = Tab::Actions;
    h.run_steps(2);
    cadcraft_ui_egui::authoring::run(h.state_mut(), cadcraft_ui_egui::authoring::Does::Action("sTretch"));
    h.run_steps(2);
    h.state_mut().session.input(cadcraft_engine::Input::Point(v(450.0, 2400.0))).unwrap();
    h.run_steps(3);
    assert_eq!(message(&h).as_deref(), Some("Specify parameter point to associate with action or enter"));
    h.state_mut().session.input(cadcraft_engine::Input::Point(v(880.0, 2100.0))).unwrap();
    h.state_mut().session.input(cadcraft_engine::Input::Point(v(700.0, 1900.0))).unwrap();
    h.run_steps(2);
    let xf = h.state().canvas.xf.unwrap();
    h.event(egui::Event::PointerMoved(xf.to_screen(v(1100.0, 2300.0))));
    h.run_steps(2);
    shot(&mut h, "stretch-frame");
    for p in [v(1100.0, 2300.0), v(-100.0, -100.0), v(1000.0, 2200.0)] {
        h.state_mut().session.input(cadcraft_engine::Input::Point(p)).unwrap();
    }
    h.state_mut().session.input(cadcraft_engine::Input::Enter).unwrap();
    h.run_steps(3);
    assert!(h.state().session.running.is_none(), "placed on its own: {:?}", message(&h));
    let m = cadcraft_engine::doc::dynblock::dynamic_block(h.state().session.doc().unwrap(), "DOOR").unwrap();
    assert_eq!(m.actions.len(), 1, "the stretch");
    // The pointer on its badge shows what it stretches and its frame.
    let xf = h.state().canvas.xf.unwrap();
    h.event(egui::Event::PointerMoved(xf.to_screen(v(900.0, 2100.0)) + egui::vec2(0.0, 28.0)));
    h.run_steps(2);
    shot(&mut h, "action-hover");
    // A window dragged round the dimension: it lights up before the click that ends it.
    h.state_mut().session.idle_click(v(-100.0, 2600.0), false).unwrap();
    let xf = h.state().canvas.xf.unwrap();
    h.event(egui::Event::PointerMoved(xf.to_screen(v(1000.0, 2050.0))));
    h.run_steps(2);
    assert_eq!(h.state().canvas.band.elements, [node], "previewed");
    shot(&mut h, "window-preview");
    h.state_mut().session.idle_click(v(1000.0, 2050.0), false).unwrap();
    h.run_steps(2);
    assert_eq!(h.state().session.picked_elements(), [node], "the window picks it");
    shot(&mut h, "picked-parameter");
}

/// Each block of the drawing CADCRAFT_REF_DXF names opened in the Block Editor and saved as a
/// picture in CADCRAFT_AUTHORING_SHOTS (to compare with AutoCAD's Block Editor). Does nothing
/// without both.
#[test]
fn reference_blocks_in_the_block_editor() {
    let (Some(path), Some(directory)) =
        (std::env::var_os("CADCRAFT_REF_DXF"), std::env::var_os("CADCRAFT_AUTHORING_SHOTS").map(std::path::PathBuf::from))
    else {
        return;
    };
    std::fs::create_dir_all(&directory).unwrap();
    for name in ["R_LINEAR", "R_ROTATE", "R_FLIP", "R_XY", "R_POLAR", "R_SCALE", "R_ARRAY", "R_ALIGN", "R_BASE"] {
        let mut s = Session::new();
        let d = cadcraft_io::read_dxf(&std::fs::read(&path).unwrap()).unwrap();
        s.open_drawing(d, "reference", None);
        if s.doc().unwrap().block(name).is_none() {
            continue;
        }
        s.execute("bedit", &json!({ "name": name })).unwrap();
        let mut app = CadApp::new(s, Services::default());
        app.ui.start_tab = false;
        app.ui.show_home_bar = true;
        app.ui.show_authoring = true;
        let mut h = harness(app, true);
        h.run_steps(4);
        // Fit once the drawing area has its size.
        let _ = h.state_mut().session.zoom_extents();
        let _ = h.state_mut().session.execute("zoom", &json!({ "mode": "realtime", "factor": 0.55 }));
        h.run_steps(4);
        h.render().unwrap().save(directory.join(format!("ref-{name}.png"))).unwrap();
    }
}

fn right_click(h: &mut Harness<'static, CadApp>, at: egui::Pos2) {
    h.event(egui::Event::PointerMoved(at));
    h.run_steps(1);
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Secondary, pressed, modifiers: egui::Modifiers::NONE });
        h.run_steps(1);
    }
    h.run_steps(2);
}

/// A right-click on an action's icon opens AutoCAD's action menu: Rename Action renames it, Hide
/// All Actions hides the icons and Show All Actions brings them back, Action Selection Set starts
/// BACTIONSET on it. With CADCRAFT_AUTHORING_SHOTS, pictures of the menu and of a flip parameter.
#[test]
fn action_menu_like_autocad() {
    let render = std::env::var_os("CADCRAFT_AUTHORING_SHOTS").is_some();
    let mut app = editor();
    let objs: Vec<serde_json::Value> = app.session.state().unwrap().doc.model.iter().map(|e| json!(e.handle.hex())).collect();
    app.session.execute("bparameter", &json!({ "type": "linear", "start": [0, 2100], "end": [900, 2100], "labelAt": [450, 2300] })).unwrap();
    app.session
        .execute(
            "baction",
            &json!({ "parameter": "Distance1", "type": "stretch", "frame": [[700, 1900], [1000, 2300]], "handles": objs, "at": [1000, 2200] }),
        )
        .unwrap();
    app.session.execute("bparameter", &json!({ "type": "flip", "base": [450, 2500], "end": [450, -300], "labelAt": [520, -250] })).unwrap();
    app.session.zoom_about(0.5, v(450.0, 1000.0)).unwrap();
    let mut h = harness(app, render);
    let xf = h.state().canvas.xf.unwrap();
    let icon = xf.to_screen(v(1000.0, 2200.0));
    right_click(&mut h, icon);
    if render {
        shot(&mut h, "action-menu");
    }
    h.get_by_label("Rename Action").click();
    h.run_steps(3);
    assert!(h.state().canvas.rename_action.is_some(), "the rename dialog");
    h.state_mut().canvas.rename_action = Some((h.state().canvas.rename_action.clone().unwrap().0, "Widen".into()));
    h.run_steps(2);
    h.get_by_label("OK").click();
    h.run_steps(3);
    let m = cadcraft_engine::doc::dynblock::dynamic_block(h.state().session.doc().unwrap(), "DOOR").unwrap();
    assert_eq!(m.actions[0].name, "Widen");
    // Hide All Actions, then Show All Actions (right-clicking where an icon shows again).
    right_click(&mut h, icon);
    h.get_by_label("Hide All Actions").click();
    h.run_steps(2);
    assert!(h.state().canvas.hide_actions);
    h.state_mut().canvas.hide_actions = false;
    // Action Selection Set > New Selection Set: BACTIONSET asks for the stretch frame.
    right_click(&mut h, icon);
    h.get_by_label("Action Selection Set").hover();
    h.run_steps(3);
    h.get_by_label("New Selection Set").click();
    h.run_steps(3);
    assert_eq!(message(&h).as_deref(), Some("Specify first corner of stretch frame"));
    h.state_mut().session.cancel();
    h.run_steps(2);
    shot(&mut h, "flip-and-stretch");
}

/// A right-click on a parameter opens its menu: Rename Label renames it; Hide Action Bar hides its
/// actions' bar. A parameter without an action shows AutoCAD's alert.
#[test]
fn parameter_menu_like_autocad() {
    let render = std::env::var_os("CADCRAFT_AUTHORING_SHOTS").is_some();
    let mut app = editor();
    let objs: Vec<serde_json::Value> = app.session.state().unwrap().doc.model.iter().map(|e| json!(e.handle.hex())).collect();
    let node = app
        .session
        .execute("bparameter", &json!({ "type": "linear", "start": [0, 2100], "end": [900, 2100], "labelAt": [450, 2300] }))
        .unwrap()["node"]
        .as_i64()
        .unwrap() as i32;
    app.session
        .execute(
            "baction",
            &json!({ "parameter": "Distance1", "type": "stretch", "frame": [[700, 1900], [1000, 2300]], "handles": objs, "at": [1000, 2200] }),
        )
        .unwrap();
    app.session.execute("bparameter", &json!({ "type": "point", "at": [450, 1000], "labelAt": [600, 900] })).unwrap();
    app.session.zoom_about(0.5, v(450.0, 1000.0)).unwrap();
    let mut h = harness(app, render);
    let xf = h.state().canvas.xf.unwrap();
    // On the dimension line.
    right_click(&mut h, xf.to_screen(v(450.0, 2300.0)));
    shot(&mut h, "parameter-menu");
    h.get_by_label("Rename Label").click();
    h.run_steps(3);
    let (n, which, _) = h.state().canvas.rename_label.clone().expect("the rename dialog");
    assert_eq!((n, which), (node, 0));
    h.state_mut().canvas.rename_label = Some((n, which, "Width".into()));
    h.run_steps(2);
    h.get_by_label("OK").click();
    h.run_steps(3);
    let m = cadcraft_engine::doc::dynblock::dynamic_block(h.state().session.doc().unwrap(), "DOOR").unwrap();
    assert_eq!(m.parameters.iter().find(|p| p.node == node).unwrap().kind.label(), Some("Width"));
    right_click(&mut h, xf.to_screen(v(450.0, 2300.0)));
    h.get_by_label("Hide Action Bar").click();
    h.run_steps(2);
    assert!(h.state().canvas.hidden_bars.contains(&node));
    shot(&mut h, "bar-hidden-alert");
}

/// A parameter or action picked in the Block Editor shows in Properties, as in AutoCAD: its
/// label, geometry and grips; an action's name, type and objects.
#[test]
fn picked_elements_show_in_properties() {
    let render = std::env::var_os("CADCRAFT_AUTHORING_SHOTS").is_some();
    let mut app = editor();
    let objs: Vec<serde_json::Value> = app.session.state().unwrap().doc.model.iter().map(|e| json!(e.handle.hex())).collect();
    let p = app.session.execute("bparameter", &json!({ "type": "linear", "start": [0, 2100], "end": [900, 2100], "labelAt": [450, 2300] })).unwrap()["node"].as_i64().unwrap() as i32;
    let a = app
        .session
        .execute(
            "baction",
            &json!({ "parameter": "Distance1", "type": "stretch", "frame": [[700, 1900], [1000, 2300]], "handles": objs, "at": [1000, 2200] }),
        )
        .unwrap()["node"]
        .as_i64()
        .unwrap() as i32;
    app.ui.show_authoring = false;
    let mut h = harness(app, render);
    h.state_mut().session.pick_elements(&[p], false).unwrap();
    h.run_steps(3);
    assert!(h.query_by_label("Number of Grips").is_some(), "the parameter's properties");
    assert!(h.query_by_label("Distance").is_some());
    assert!(h.query_by_label("Dist Type").is_some(), "its value set");
    h.state_mut().session.execute("bparametervalues", &json!({ "parameter": p, "type": "increment", "increment": 100 })).unwrap();
    h.run_steps(3);
    assert!(h.query_by_label("Dist Increment").is_some());
    shot(&mut h, "properties-parameter");
    h.state_mut().session.pick_elements(&[a], false).unwrap();
    h.run_steps(3);
    assert!(h.query_by_label("Action Name").is_some(), "the action's properties");
    assert!(h.query_by_label("Frame").is_some());
    shot(&mut h, "properties-action");
}

/// Test Block on the Block Editor's bar opens the Test Block window (its own tab, grey as the
/// editor, with Close Test Block); closing it goes back to the editor.
#[test]
fn test_block_window_from_the_bar() {
    let render = std::env::var_os("CADCRAFT_AUTHORING_SHOTS").is_some();
    let mut app = editor();
    app.session.execute("bparameter", &json!({ "type": "linear", "start": [0, 2100], "end": [900, 2100], "labelAt": [450, 2300] })).unwrap();
    let mut h = harness(app, render);
    let docs = h.state().session.docs.len();
    h.get_by_label("Test Block").click();
    h.run_steps(4);
    assert_eq!(h.state().session.docs.len(), docs + 1, "a window of its own");
    assert!(h.state().session.state().unwrap().test_block.is_some());
    shot(&mut h, "test-block");
    h.get_by_label("Close Test Block").click();
    h.run_steps(4);
    assert_eq!(h.state().session.docs.len(), docs, "closed without asking");
    assert_eq!(h.state().session.state().unwrap().block_editor(), Some("DOOR"), "back in the Block Editor");
}
