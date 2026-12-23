//! FILLET on two segments of one polyline (lines joined into one), picked with the mouse, as in
//! AutoCAD: the corner between them is rounded.

use cadcraft_engine::Session;
use cadcraft_engine::geom::Vec2;
use cadcraft_ui_egui::{CadApp, Services};
use egui::{Event, Modifiers, PointerButton, vec2};
use egui_kittest::Harness;
use serde_json::json;

fn click(h: &mut Harness<'static, CadApp>, at: Vec2) {
    h.run_steps(30);
    let pos = h.state().canvas.xf.unwrap().to_screen(at);
    h.event(Event::PointerMoved(pos));
    h.run_steps(2);
    for pressed in [true, false] {
        h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
        h.run_steps(1);
    }
    h.run_steps(3);
}

#[test]
fn two_segments_of_a_joined_polyline_are_filleted_by_mouse() {
    let mut s = Session::new();
    s.settings.osmode = 0;
    s.execute("line", &json!({"points": [[0, 0], [0, 10]]})).unwrap();
    s.execute("line", &json!({"points": [[0, 10], [20, 10]]})).unwrap();
    let all: Vec<String> = s.doc().unwrap().model.iter().map(|e| e.handle.hex()).collect();
    s.execute("join", &json!({ "handles": all })).unwrap();
    s.doc_mut().unwrap().header.set_f64("FILLETRAD", 3.0);
    s.execute("view.set", &json!({"center": [8, 5], "height": 30})).unwrap();
    let mut app = CadApp::new(s, Services::default());
    app.canvas.zoom_pending = false;
    app.ui.start_tab = false;
    let mut h = Harness::builder().with_context_setup(cadcraft_ui_egui::framework::install_headless).with_size(vec2(1400.0, 900.0)).build_ui_state(
        |ui, app: &mut CadApp| {
            app.logic(ui.ctx());
            app.ui(ui);
        },
        app,
    );
    h.run_steps(5);
    h.state_mut().start("fillet");
    h.run_steps(2);
    click(&mut h, Vec2::new(0.0, 5.0));
    click(&mut h, Vec2::new(12.0, 10.0));
    let doc = h.state().session.doc().unwrap();
    let rounded = doc
        .model
        .iter()
        .any(|e| matches!(&e.kind, cadcraft_engine::doc::EntityKind::LwPolyline(p) if p.vertices.iter().any(|v| v.bulge.abs() > 1e-6)));
    assert!(rounded, "the corner is rounded: {:?}", h.state().session.log.iter().rev().take(4).collect::<Vec<_>>());
}
