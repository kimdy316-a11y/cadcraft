//! Ctrl+Z and Ctrl+Y in the window walk through the Block Editor's steps as the engine's undo and
//! redo do: a save made in the editor opens it again, and redo comes back out with the save.

use cadcraft_engine::Session;
use cadcraft_ui_egui::{CadApp, Services};
use egui::{Key, Modifiers};
use egui_kittest::Harness;
use serde_json::json;

fn key(h: &mut Harness<'static, CadApp>, k: Key) {
    let m = Modifiers::COMMAND;
    h.event(egui::Event::Key { key: k, physical_key: None, pressed: true, repeat: false, modifiers: m });
    h.event(egui::Event::Key { key: k, physical_key: None, pressed: false, repeat: false, modifiers: m });
    h.run_steps(3);
}

fn editor(h: &Harness<'static, CadApp>) -> Option<String> {
    h.state().session.state().ok().and_then(|st| st.block_editor().map(str::to_string))
}

#[test]
fn ctrl_z_goes_back_into_the_block_editor_and_ctrl_y_comes_back_out() {
    let mut s = Session::new();
    let r = s.execute("rectang", &json!({ "p1": [0, 0], "p2": [10, 4] })).unwrap()["handle"].clone();
    s.execute("block", &json!({ "name": "B", "base": [0, 0], "handles": [r], "keep": "delete" })).unwrap();
    s.execute("bedit", &json!({ "name": "B" })).unwrap();
    s.execute("circle", &json!({ "center": [5, 2], "radius": 1 })).unwrap();
    s.execute("bclose", &json!({ "save": true })).unwrap();
    let mut app = CadApp::new(s, Services::default());
    app.ui.start_tab = false;
    let mut h = Harness::builder()
        .with_context_setup(cadcraft_ui_egui::framework::install_headless)
        .with_size(egui::vec2(1200.0, 800.0))
        .with_accessibility_check(false)
        .build_ui_state(
            |ui, app: &mut CadApp| {
                app.logic(ui.ctx());
                app.ui(ui);
            },
            app,
        );
    h.run_steps(4);
    assert_eq!(editor(&h), None);
    key(&mut h, Key::Z);
    assert_eq!(editor(&h).as_deref(), Some("B"), "Ctrl+Z opens the editor the save was made in");
    key(&mut h, Key::Z);
    key(&mut h, Key::Z);
    assert_eq!(editor(&h), None, "past its first step, back to the drawing");
    key(&mut h, Key::Y);
    assert_eq!(editor(&h).as_deref(), Some("B"), "Ctrl+Y goes into the editor again");
    key(&mut h, Key::Y);
    key(&mut h, Key::Y);
    assert_eq!(editor(&h), None, "and out with the save");
    let objects = h.state().session.doc().unwrap().block("B").map_or(0, |b| b.entities.iter().count());
    assert_eq!(objects, 2);
}
