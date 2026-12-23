//! Find and Replace laid out and working as AutoCAD LT's: Find steps to each object found (the
//! button becomes Find Next), Replace All rewrites them, List results lists them, and the round
//! button shows the Search Options and Text Types.

use cadcraft_engine::Session;
use cadcraft_engine::doc::EntityKind;
use cadcraft_ui_egui::{CadApp, Services};
use egui::accesskit::Role;
use egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable, by};
use serde_json::json;

fn harness() -> Harness<'static, CadApp> {
    let mut app = CadApp::new(Session::new(), Services::default());
    app.run("text", json!({ "at": [0, 0], "height": 1, "text": "PANEL SDD 1" })).unwrap();
    app.run("text", json!({ "at": [0, 5], "height": 1, "text": "SDD 2" })).unwrap();
    app.run("text", json!({ "at": [0, 10], "height": 1, "text": "OTHER" })).unwrap();
    app.ui.dialog = Some("find".into());
    let mut h = Harness::builder()
        .with_context_setup(cadcraft_ui_egui::framework::install_headless)
        .with_size(vec2(1500.0, 950.0))
        .wgpu()
        .build_ui_state(
            |ui, app: &mut CadApp| {
                app.logic(ui.ctx());
                app.ui(ui);
            },
            app,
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

fn texts(h: &Harness<'_, CadApp>) -> Vec<String> {
    let d = h.state().session.doc().unwrap();
    let mut v: Vec<String> = d.model.iter().filter_map(|e| if let EntityKind::Text(t) = &e.kind { Some(t.value.clone()) } else { None }).collect();
    v.sort();
    v
}

fn type_find(h: &mut Harness<'static, CadApp>, text: &str) {
    h.get(by().role(Role::TextInput).label("Find what:")).click();
    h.run_steps(2);
    h.get(by().role(Role::TextInput).label("Find what:")).type_text(text);
    h.run_steps(2);
}

#[test]
fn find_steps_through_what_it_finds_and_replace_all_rewrites_it() {
    let mut h = harness();
    shot(&mut h, "find-1");
    assert!(h.get(by().role(Role::Button).label("Find")).accesskit_node().is_disabled(), "Find waits for text");
    type_find(&mut h, "SDD");
    h.get(by().role(Role::Button).label("Find")).click();
    h.run_steps(3);
    let first = h.state().session.selection().to_vec();
    assert_eq!(first.len(), 1, "the first object found is shown");
    // The button is now Find Next, and moves on to the other one.
    h.get(by().role(Role::Button).label("Find Next")).click();
    h.run_steps(3);
    let second = h.state().session.selection().to_vec();
    assert_eq!(second.len(), 1);
    assert_ne!(first, second, "Find Next shows the next object found");
    h.get(by().role(Role::TextInput).label("Replace with:")).click();
    h.run_steps(2);
    h.get(by().role(Role::TextInput).label("Replace with:")).type_text("AA");
    h.run_steps(2);
    h.get(by().role(Role::Button).label("Replace All")).click();
    h.run_steps(3);
    assert_eq!(texts(&h), vec!["AA 2".to_string(), "OTHER".to_string(), "PANEL AA 1".to_string()]);
}

#[test]
fn list_results_lists_each_object_and_more_options_shows_the_switches() {
    let mut h = harness();
    type_find(&mut h, "SDD");
    h.get(by().role(Role::CheckBox).label("List results")).click();
    h.run_steps(3);
    h.get(by().role(Role::Button).label("Find")).click();
    h.run_steps(3);
    let rows = h.query_all(by().role(Role::ListBoxOption)).count();
    assert_eq!(rows, 2, "one row for each object found");
    shot(&mut h, "find-2-list");
    h.get_by_label("More Options").click();
    h.run_steps(3);
    for name in ["Match case", "Use wildcards", "Block attribute value", "Single-line or multiline text"] {
        h.get(by().role(Role::CheckBox).label(name));
    }
    shot(&mut h, "find-3-options");
    // Done closes it.
    h.get(by().role(Role::Button).label("Done")).click();
    h.run_steps(3);
    assert!(h.state().ui.dialog.is_none());
}
