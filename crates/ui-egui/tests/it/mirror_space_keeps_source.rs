//! MIRROR's last question, "Erase source objects?", takes No when Space or Enter is pressed, as
//! AutoCAD's does: the mirrored copy is added and the source stays.

use cadcraft_engine::Session;
use cadcraft_ui_egui::{CadApp, Services};
use egui::{Key, Modifiers, vec2};
use egui_kittest::Harness;
use serde_json::json;

fn harness() -> Harness<'static, CadApp> {
    let mut app = CadApp::new(Session::new(), Services::default());
    app.run("line", json!({ "points": [[1, 0], [3, 2]] })).unwrap();
    let mut h = Harness::builder().with_context_setup(cadcraft_ui_egui::framework::install_headless).with_size(vec2(1400.0, 900.0)).build_ui_state(
        |ui, app: &mut CadApp| {
            app.logic(ui.ctx());
            app.ui(ui);
        },
        app,
    );
    h.run_steps(3);
    h
}

/// Type `text` at the keyboard: a space arrives as the Space key and as text, like a real press.
fn type_keys(h: &mut Harness<'static, CadApp>, text: &str) {
    for c in text.chars() {
        if c == ' ' {
            h.event(egui::Event::Key { key: Key::Space, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE });
        }
        h.event(egui::Event::Text(c.to_string()));
        h.run_steps(1);
    }
    h.run_steps(1);
}

fn lines(h: &Harness<'_, CadApp>) -> usize {
    h.state().session.doc().unwrap().model.iter().count()
}

#[test]
fn space_at_erase_source_objects_keeps_the_source() {
    for end in [Key::Space, Key::Enter] {
        let mut h = harness();
        let before = lines(&h);
        type_keys(&mut h, "mirror all  0,0 0,1 ");
        assert!(h.state().session.prompt_text().contains("Erase source objects?"), "{} {:?}", h.state().session.prompt_text(), h.state().session.log);
        if end == Key::Space {
            type_keys(&mut h, " ");
        } else {
            h.key_press(end);
            h.run_steps(3);
        }
        assert!(h.state().session.running.is_none(), "{end:?} ends MIRROR");
        assert_eq!(lines(&h), before * 2, "{end:?}: the source stays beside its mirrored copy");
    }
}
