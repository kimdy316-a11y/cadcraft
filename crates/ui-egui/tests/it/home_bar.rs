//! The Home bar shows its panels under the tool bar with a drawing open, starts commands from its
//! buttons, and goes with Window > Home Bar. With CADCRAFT_HOME_SHOTS set, the window is saved as
//! a picture.

use cadcraft_engine::Session;
use cadcraft_ui_egui::{CadApp, Services};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::json;

fn harness(app: CadApp, render: bool) -> Harness<'static, CadApp> {
    let builder = Harness::builder().with_context_setup(cadcraft_ui_egui::framework::install_headless).with_size(egui::vec2(1700.0, 900.0));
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

fn app() -> CadApp {
    let mut s = Session::new();
    s.execute("line", &json!({ "points": [[0, 0], [10, 5]] })).unwrap();
    let mut app = CadApp::new(s, Services::default());
    app.ui.start_tab = false;
    app.ui.show_home_bar = true;
    app
}

#[test]
fn home_bar_buttons_start_their_commands_and_the_bar_can_be_hidden() {
    let directory = std::env::var_os("CADCRAFT_HOME_SHOTS").map(std::path::PathBuf::from);
    let mut h = harness(app(), directory.is_some());
    if let Some(directory) = &directory {
        std::fs::create_dir_all(directory).unwrap();
        h.render().unwrap().save(directory.join("cadcraft-home-bar.png")).unwrap();
    }
    // Names only the Home bar uses (the Tool Sets palette has its own Polyline, Move, ...).
    for name in ["Edit Attributes", "Group Edit", "Copy Clip", "QuickCalc"] {
        assert!(h.query_all_by_label(name).next().is_some(), "{name} is on the bar");
    }
    h.get_by_label("Group Edit").click();
    h.run_steps(2);
    assert_eq!(h.state().session.running.as_ref().map(|r| r.id.clone()).as_deref(), Some("groupedit"));
    h.state_mut().session.cancel();
    h.state_mut().run("ui.toggle.homebar", json!({ "on": false })).unwrap();
    h.run_steps(2);
    assert!(h.query_by_label("Group Edit").is_none(), "hidden");
}

/// Click the entry `name` of the open list (not a drop-down showing the same name).
fn pick(h: &Harness<'static, CadApp>, name: &str) {
    use egui_kittest::kittest::NodeT;
    let node = h.query_all_by_label(name).find(|n| n.accesskit_node().role() != egui::accesskit::Role::ComboBox).expect(name);
    node.click();
}

fn header(h: &Harness<'static, CadApp>, name: &str) -> i64 {
    h.state().session.doc().unwrap().header.i64(name, 9999)
}

/// The Layers and Properties panels have AutoCAD's drop-downs: with nothing selected they set
/// what new objects get; with objects selected they change the objects. Pictures with
/// CADCRAFT_HOME_SHOTS.
#[test]
fn layer_and_property_drop_downs() {
    let directory = std::env::var_os("CADCRAFT_HOME_SHOTS").map(std::path::PathBuf::from);
    let mut app = app();
    app.run("layer.new", json!({ "name": "WALL", "color": 1 })).unwrap();
    app.run("linetype", json!({ "load": "HIDDEN" })).ok();
    let mut h = harness(app, directory.is_some());
    // Nothing selected: the current colour.
    h.get_by_label("Color: ByLayer").click();
    h.run_steps(2);
    if let Some(directory) = &directory {
        std::fs::create_dir_all(directory).unwrap();
        h.render().unwrap().save(directory.join("home-color-list.png")).unwrap();
    }
    h.get_by_label("Yellow").click();
    h.run_steps(2);
    assert_eq!(header(&h, "CECOLOR"), 2, "the current colour");
    // The current lineweight.
    h.get_by_label("Lineweight: ByLayer").click();
    h.run_steps(2);
    h.get_by_label("0.30 mm").click();
    h.run_steps(2);
    assert_eq!(header(&h, "CELWEIGHT"), 30);
    // The current layer.
    h.get_by_label("Layer: 0").click();
    h.run_steps(2);
    if let Some(directory) = &directory {
        h.render().unwrap().save(directory.join("home-layer-list.png")).unwrap();
    }
    pick(&h, "WALL");
    h.run_steps(2);
    assert_eq!(h.state().session.doc().unwrap().header.str("CLAYER", "0"), "WALL");
    // A selected line: its colour, layer and linetype change, the current ones stay.
    let line = h.state().session.doc().unwrap().model.iter().next().unwrap().handle.hex();
    h.state_mut().run("select", json!({ "handles": [line.clone()] })).unwrap();
    h.run_steps(2);
    h.get_by_label("Color: ByLayer").click();
    h.run_steps(2);
    h.get_by_label("Green").click();
    h.run_steps(2);
    h.get_by_label("Layer: 0").click();
    h.run_steps(2);
    pick(&h, "WALL");
    h.run_steps(2);
    h.get_by_label("Linetype: ByLayer").click();
    h.run_steps(2);
    if let Some(directory) = &directory {
        h.render().unwrap().save(directory.join("home-linetype-list.png")).unwrap();
    }
    h.get_by_label("HIDDEN").click();
    h.run_steps(3);
    let d = h.state().session.doc().unwrap();
    let e = d.model.iter().next().unwrap();
    assert_eq!(e.common.color, cadcraft_engine::doc::color::Color::Index(3));
    assert_eq!(e.common.layer, "WALL");
    assert_eq!(e.common.linetype, "HIDDEN");
    assert_eq!(header(&h, "CECOLOR"), 2, "the current colour is left alone");
    if let Some(directory) = &directory {
        h.render().unwrap().save(directory.join("home-selected.png")).unwrap();
    }
}

/// Ctrl+H turns group selection off (one member of a group picks alone, to edit without
/// ungrouping) and on again, as in AutoCAD.
#[test]
fn ctrl_h_toggles_group_selection() {
    let mut app = app();
    let a = app.run("line", json!({ "points": [[0, 50], [10, 50]] })).unwrap();
    let b = app.run("line", json!({ "points": [[0, 60], [10, 60]] })).unwrap();
    let handle = |r: &serde_json::Value| r["handles"].get(0).or(r.get("handle")).cloned().unwrap();
    app.run("group", json!({ "name": "PAIR", "handles": [handle(&a), handle(&b)] })).unwrap();
    let mut h = harness(app, false);
    let press = |h: &mut Harness<'static, CadApp>| {
        h.input_mut().events.push(egui::Event::Key { key: egui::Key::H, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::COMMAND });
        h.run_steps(2);
    };
    assert_eq!(h.state().session.settings.pickstyle & 1, 1, "on by default");
    press(&mut h);
    assert_eq!(h.state().session.settings.pickstyle & 1, 0, "off");
    // One member picks alone.
    h.state_mut().session.idle_click(cadcraft_engine::geom::Vec2::new(5.0, 50.0), false).unwrap();
    assert_eq!(h.state().session.selection().len(), 1);
    press(&mut h);
    assert_eq!(h.state().session.settings.pickstyle & 1, 1, "on again");
    h.state_mut().session.set_selection(Vec::new());
    h.state_mut().session.idle_click(cadcraft_engine::geom::Vec2::new(5.0, 50.0), false).unwrap();
    assert_eq!(h.state().session.selection().len(), 2, "the whole group");
}
