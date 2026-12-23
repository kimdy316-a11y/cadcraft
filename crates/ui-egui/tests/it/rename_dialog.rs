//! RENAME as AutoCAD's dialog: Layers open, an item picked shows as Old Name, a name already
//! taken is refused with a message and nothing changes, a free one renames and OK closes.

use cadcraft_engine::Session;
use cadcraft_ui_egui::{CadApp, Services};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{Queryable, by};
use serde_json::json;

#[test]
fn a_taken_name_is_refused_with_a_message_and_a_free_one_renames() {
    let mut app = CadApp::new(Session::new(), Services::default());
    for name in ["0_1", "0_2"] {
        app.run("layer.new", json!({ "name": name })).unwrap();
    }
    app.ui.start_tab = false;
    let mut h = Harness::builder()
        .with_context_setup(cadcraft_ui_egui::framework::install_headless)
        .with_size(egui::vec2(1400.0, 900.0))
        .wgpu()
        .build_ui_state(
            |ui, app: &mut CadApp| {
                app.logic(ui.ctx());
                app.ui(ui);
            },
            app,
        );
    h.run_steps(3);
    h.state_mut().cmdline("RENAME");
    h.run_steps(5);
    assert!(h.query(by().role(Role::ListBoxOption).label("Layers")).is_some(), "Named Objects lists Layers");
    h.get(by().role(Role::ListBoxOption).label("0_1")).click();
    h.run_steps(3);
    h.get_by_label("Rename To").click();
    h.run_steps(2);
    h.event(egui::Event::Text("0_2".into()));
    h.run_steps(2);
    h.get(by().role(Role::Button).label("OK")).click();
    h.run_steps(4);
    if let Some(d) = std::env::var_os("CADCRAFT_RENAME_SHOTS").map(std::path::PathBuf::from) {
        std::fs::create_dir_all(&d).unwrap();
        h.render().unwrap().save(d.join("rename-taken.png")).unwrap();
    }
    assert!(h.query_by_label("A layer named \"0_2\" already exists.").is_some(), "the refusal is shown");
    assert!(h.state().session.doc().unwrap().layer("0_1").is_some(), "nothing renamed");
    h.get_all(by().role(Role::Button).label("OK")).last().unwrap().click();
    h.run_steps(4);
    assert!(h.query_by_label("A layer named \"0_2\" already exists.").is_none(), "the message closed");
    h.get_by_label("Rename To").click();
    h.run_steps(2);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.event(egui::Event::Text("WALLS".into()));
    h.run_steps(2);
    h.get(by().role(Role::Button).label("OK")).click();
    h.run_steps(4);
    let doc = h.state().session.doc().unwrap();
    assert!(doc.layer("WALLS").is_some() && doc.layer("0_1").is_none(), "renamed");
    assert!(h.state().ui.dialog.is_none(), "OK closed the dialog");
}
