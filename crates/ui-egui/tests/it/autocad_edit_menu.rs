//! The shortcut menu with objects selected (AutoCAD's Edit mode menu), Select Similar with its
//! settings dialog, and Quick Select, as AutoCAD lays them out.

use cadcraft_engine::Session;
use cadcraft_ui_egui::menus::Entry;
use cadcraft_ui_egui::{CadApp, Services, context_menu};
use egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::json;

/// Two rectangles (polylines) on layer 0, a line, and a rectangle on layer Walls.
fn app() -> CadApp {
    let mut a = CadApp::new(Session::new(), Services::default());
    a.ui.in_window_menu = false;
    a.run("rectang", json!({ "p1": [0, 0], "p2": [10, 10] })).unwrap();
    a.run("rectang", json!({ "p1": [20, 0], "p2": [30, 10] })).unwrap();
    a.run("line", json!({ "points": [[0, 20], [10, 20]] })).unwrap();
    a.run("layer.new", json!({ "name": "Walls" })).unwrap();
    a.run("rectang", json!({ "p1": [40, 0], "p2": [50, 10] })).unwrap();
    let last = a.session.doc().unwrap().model.iter().last().unwrap().handle.hex();
    a.run("properties.set", json!({ "handles": [last], "layer": "Walls" })).unwrap();
    a.session.set_selection(Vec::new());
    a
}

fn first_polyline(a: &CadApp) -> cadcraft_engine::doc::Handle {
    a.session.doc().unwrap().model.iter().find(|e| e.kind.type_name() == "Polyline").unwrap().handle
}

fn labels(groups: &[Vec<Entry>]) -> Vec<Vec<String>> {
    groups
        .iter()
        .map(|g| {
            g.iter()
                .map(|e| match e {
                    Entry::Item { label, .. } | Entry::Sub { label, .. } => cadcraft_ui_egui::win32::plain(label).0,
                })
                .collect()
        })
        .collect()
}

/// With a polyline selected the menu has AutoCAD's groups in AutoCAD's order.
#[test]
fn the_edit_menu_follows_autocads_order() {
    let mut a = app();
    a.session.last_command = Some("rectang".into());
    a.session.set_selection(vec![first_polyline(&a)]);
    let got = labels(&context_menu::entries(&a));
    let want: Vec<Vec<&str>> = vec![
        vec!["Repeat RECTANG", "Recent Input"],
        vec!["Polyline"],
        vec!["Clipboard"],
        vec!["Isolate"],
        vec!["Erase", "Move", "Copy Selection", "Scale", "Rotate", "Draw Order"],
        vec!["Group"],
        vec!["Add Selected"],
        vec!["Select Similar", "Deselect All"],
        vec!["Quick Select...", "QuickCalc", "Count Selection", "Find...", "Properties", "Quick Properties"],
    ];
    assert_eq!(got, want);
}

/// Select Similar picks the objects of the same type on the same layer (SELECTSIMILARMODE 130).
#[test]
fn select_similar_takes_same_type_and_layer() {
    let mut a = app();
    a.session.set_selection(vec![first_polyline(&a)]);
    context_menu::choose(&mut a, "selectsimilar");
    assert_eq!(a.session.selection().len(), 2, "the two rectangles on layer 0, not the line or the one on Walls");
}

/// Add Selected starts the polyline command with the object's layer current, and puts the
/// current layer back when the command ends.
#[test]
fn add_selected_draws_on_the_objects_layer() {
    let mut a = app();
    let walls = a.session.doc().unwrap().model.iter().last().unwrap().handle;
    a.session.set_selection(vec![walls]);
    context_menu::choose(&mut a, cadcraft_ui_egui::edit_menu::ADD_SELECTED);
    assert_eq!(a.session.running.as_ref().map(|r| r.machine.name()), Some("PLINE"));
    assert_eq!(cadcraft_engine::sysvars::get(&a.session, "CLAYER"), Some(json!("Walls")));
    a.session.input(cadcraft_engine::Input::Cancel).unwrap();
    cadcraft_ui_egui::edit_menu::tick(&mut a);
    assert_eq!(cadcraft_engine::sysvars::get(&a.session, "CLAYER"), Some(json!("0")));
}

fn harness(a: CadApp) -> Harness<'static, CadApp> {
    let shots = std::env::var_os("CADCRAFT_MENU_SHOTS").is_some();
    let builder = Harness::builder().with_context_setup(cadcraft_ui_egui::framework::install_headless).with_size(vec2(1200.0, 800.0));
    let builder = if shots { builder.wgpu() } else { builder };
    let mut h = builder.build_ui_state(
        |ui, app: &mut CadApp| {
            app.logic(&ui.ctx().clone());
            app.ui(ui);
        },
        a,
    );
    h.run_steps(3);
    h
}

fn shot(h: &mut Harness<'static, CadApp>, name: &str) {
    if let Some(d) = std::env::var_os("CADCRAFT_MENU_SHOTS").map(std::path::PathBuf::from) {
        std::fs::create_dir_all(&d).unwrap();
        h.render().unwrap().save(d.join(format!("{name}.png"))).unwrap();
    }
}

/// The menu opens on a right-click with a selection (time-sensitive right-click off).
#[test]
fn a_right_click_opens_the_edit_menu() {
    let mut a = app();
    a.run("options", json!({ "timeSensitiveRightClick": false })).unwrap();
    a.session.set_selection(vec![first_polyline(&a)]);
    let mut h = harness(a);
    let at = h.state().canvas.rect.map_or(egui::pos2(500.0, 400.0), |r| r.center());
    h.event(egui::Event::PointerMoved(at));
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Secondary, pressed, modifiers: egui::Modifiers::NONE });
        h.run_steps(1);
    }
    h.run_steps(2);
    h.get_by_label("Select Similar");
    shot(&mut h, "edit-menu");
}

/// Typed SELECTSIMILAR ▸ SEttings shows Select Similar Settings; OK sets SELECTSIMILARMODE.
#[test]
fn select_similar_settings_sets_the_mode() {
    let mut a = app();
    a.start("selectsimilar");
    a.session.input(cadcraft_engine::Input::Keyword("SEttings".into())).unwrap();
    let mut h = harness(a);
    shot(&mut h, "select-similar-settings");
    // The dialog's boxes come after the Properties palette's rows of the same names.
    h.get_all_by_label("Layer").last().unwrap().click();
    h.run_steps(2);
    h.get_all_by_label("Color").last().unwrap().click();
    h.run_steps(2);
    h.get_all_by_label("OK").last().unwrap().click();
    h.run_steps(2);
    assert_eq!(h.state().session.settings.selectsimilarmode, 129, "Name and Color");
}

/// Quick Select on the current selection: Select All of the object type picks them all.
#[test]
fn quick_select_selects_by_type_and_property() {
    let mut a = app();
    a.ui.dialog = Some("qselect".into());
    let mut h = harness(a);
    shot(&mut h, "quick-select");
    h.get_by_label("Object type").click();
    h.run_steps(2);
    h.get_by_label("Polyline").click();
    h.run_steps(2);
    h.get_all_by_label("Layer").last().unwrap().click();
    h.run_steps(2);
    h.get_by_label("Value").click();
    h.run_steps(2);
    h.get_by_label("Walls").click();
    h.run_steps(2);
    h.get_all_by_label("OK").last().unwrap().click();
    h.run_steps(2);
    assert_eq!(h.state().session.selection().len(), 1, "the rectangle on Walls");
    assert!(h.state().ui.dialog.is_none());
}
