//! A selected layout viewport, as in AutoCAD: its scale grip beside the centre grip opens the
//! scale list (Scale to fit, the standard scales, Custom...), the status bar list has the same
//! choices, and Properties shows its scale and lock. Pictures with CADCRAFT_VP_SHOTS.

use cadcraft_doc::{EntityKind, Handle, Viewport};
use cadcraft_engine::Session;
use cadcraft_ui_egui::{CadApp, Services};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::json;

fn harness(render: bool) -> (Harness<'static, CadApp>, Handle) {
    let mut s = Session::new();
    s.execute("line", &json!({ "points": [[0, 0], [100, 50]] })).unwrap();
    s.execute("layout.set", &json!({ "name": "Layout1" })).unwrap();
    let old: Vec<String> = s
        .doc()
        .unwrap()
        .layout("Layout1")
        .unwrap()
        .entities
        .iter()
        .filter(|e| matches!(&e.kind, EntityKind::Viewport(v) if v.id != 1))
        .map(|e| e.handle.hex())
        .collect();
    if !old.is_empty() {
        s.execute("erase", &json!({ "handles": old })).unwrap();
    }
    let r = s.execute("mview", &json!({ "p1": [40, 40], "p2": [240, 160] })).unwrap();
    let h = Handle::parse_hex(r["viewports"][0].as_str().unwrap()).unwrap();
    s.set_selection(vec![h]);
    let mut app = CadApp::new(s, Services::default());
    app.ui.start_tab = false;
    let b = Harness::builder()
        .with_context_setup(cadcraft_ui_egui::framework::install_headless)
        .with_size(egui::vec2(1400.0, 900.0))
        .with_accessibility_check(false);
    let b = if render { b.wgpu() } else { b };
    let mut h2 = b.build_ui_state(
        |ui, app: &mut CadApp| {
            app.logic(ui.ctx());
            app.ui(ui);
        },
        app,
    );
    h2.state_mut().run("zoom", json!({ "mode": "extents" })).ok();
    h2.run_steps(4);
    (h2, h)
}

fn vp(h: &Harness<'static, CadApp>, v: Handle) -> Viewport {
    match &h.state().session.doc().unwrap().entity(v).unwrap().kind {
        EntityKind::Viewport(x) => x.clone(),
        _ => panic!(),
    }
}

fn shot(h: &mut Harness<'static, CadApp>, name: &str) {
    if let Some(d) = std::env::var_os("CADCRAFT_VP_SHOTS").map(std::path::PathBuf::from) {
        std::fs::create_dir_all(&d).unwrap();
        h.render().unwrap().save(d.join(format!("{name}.png"))).unwrap();
    }
}

/// The screen point of the scale grip: right of the viewport's centre, where the canvas draws it.
fn scale_grip(h: &Harness<'static, CadApp>, v: Handle) -> egui::Pos2 {
    let app = h.state();
    let c = vp(h, v).center.xy();
    let xf = app.canvas.xf.expect("canvas drawn");
    xf.to_screen(c) + egui::vec2(app.session.settings.gripsize as f32 * 3.2, 0.0)
}

fn click(h: &mut Harness<'static, CadApp>, at: egui::Pos2) {
    h.event(egui::Event::PointerMoved(at));
    h.run_steps(1);
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
        h.run_steps(1);
    }
    h.run_steps(2);
}

#[test]
fn the_scale_grip_opens_the_scale_list_and_a_choice_sets_the_scale() {
    let render = std::env::var_os("CADCRAFT_VP_SHOTS").is_some();
    let (mut h, v) = harness(render);
    shot(&mut h, "1-selected");
    // Properties shows the viewport's own rows.
    for label in ["Standard scale", "Custom scale", "Display locked"] {
        assert!(h.query_by_label(label).is_some(), "{label} in Properties");
    }
    let at = scale_grip(&h, v);
    click(&mut h, at);
    assert!(h.query_by_label("Scale to fit").is_some(), "the list opened");
    assert!(h.query_by_label("Custom...").is_some());
    shot(&mut h, "2-list");
    h.get_all_by_label("1:50").max_by(|a, b| a.rect().top().total_cmp(&b.rect().top())).unwrap().click();
    h.run_steps(3);
    let s = vp(&h, v);
    assert!((s.height / s.view_height - 0.02).abs() < 1e-9, "1:50 set");
    assert!(h.query_by_label("Scale to fit").is_none(), "the list closed");
    shot(&mut h, "3-scaled");
}

#[test]
fn custom_scale_typed_as_a_ratio_and_scale_to_fit() {
    let (mut h, v) = harness(std::env::var_os("CADCRAFT_VP_SHOTS").is_some());
    let fitted = {
        let s = vp(&h, v);
        s.height / s.view_height
    };
    let at = scale_grip(&h, v);
    click(&mut h, at);
    // The list scrolls: an imperial drawing lists the architectural and engineering scales too.
    h.get_by_label("Custom...").scroll_to_me();
    h.run_steps(3);
    h.get_by_label("Custom...").click();
    h.run_steps(3);
    shot(&mut h, "4-custom");
    let field = h.get(egui_kittest::kittest::by().role(egui::accesskit::Role::TextInput).label_contains("ratio such as"));
    field.focus();
    h.run_steps(1);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.run_steps(1);
    h.get(egui_kittest::kittest::by().role(egui::accesskit::Role::TextInput).label_contains("ratio such as")).type_text("1:45");
    h.run_steps(1);
    h.get_by_label("OK").click();
    h.run_steps(3);
    let s = vp(&h, v);
    assert!((s.height / s.view_height - 1.0 / 45.0).abs() < 1e-9, "1:45 set");
    let at = scale_grip(&h, v);
    click(&mut h, at);
    h.get_by_label("Scale to fit").scroll_to_me();
    h.run_steps(3);
    h.get_by_label("Scale to fit").click();
    h.run_steps(3);
    let s = vp(&h, v);
    assert!((s.height / s.view_height - fitted).abs() < fitted * 1e-6, "fitted again");
}
