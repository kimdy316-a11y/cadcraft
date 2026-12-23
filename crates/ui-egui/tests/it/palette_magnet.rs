//! Palettes dock as in AutoCAD: a floating palette let go with its side at the window's left or
//! right side docks there; held off with Ctrl it stays floating; Tool Sets are no longer docked
//! at the start. Pictures with CADCRAFT_DOCK_SHOTS.

use cadcraft_engine::Session;
use cadcraft_ui_egui::{CadApp, Services};
use egui_kittest::Harness;
use serde_json::json;

fn harness(render: bool) -> Harness<'static, CadApp> {
    let mut app = CadApp::new(Session::new(), Services::default());
    app.ui.start_tab = false;
    let b = Harness::builder()
        .with_context_setup(cadcraft_ui_egui::framework::install_headless)
        .with_size(egui::vec2(1400.0, 900.0))
        .with_accessibility_check(false);
    let b = if render { b.wgpu() } else { b };
    let mut h = b.build_ui_state(
        |ui, app: &mut CadApp| {
            app.logic(ui.ctx());
            app.ui(ui);
        },
        app,
    );
    h.run_steps(4);
    h
}

fn shot(h: &mut Harness<'static, CadApp>, name: &str) {
    if let Some(d) = std::env::var_os("CADCRAFT_DOCK_SHOTS").map(std::path::PathBuf::from) {
        std::fs::create_dir_all(&d).unwrap();
        h.render().unwrap().save(d.join(format!("{name}.png"))).unwrap();
    }
}

fn floating(h: &Harness<'static, CadApp>) -> usize {
    h.state().ui.docking.layout().floating.len()
}

fn dock(h: &mut Harness<'static, CadApp>, params: serde_json::Value) {
    h.state_mut().run("ui.dock", params).unwrap();
    h.run_steps(3);
}

#[test]
fn magnet_docks_a_palette_let_go_at_the_window_side() {
    let render = std::env::var_os("CADCRAFT_DOCK_SHOTS").is_some();
    let mut h = harness(render);
    assert!(!h.state().ui.show_toolsets, "no Tool Sets at the start");
    shot(&mut h, "1-start");
    dock(&mut h, json!({ "operation": "float", "panel": "properties", "rect": [400, 200, 280, 500] }));
    assert_eq!(floating(&h), 1);
    shot(&mut h, "2-floating");
    // Moved and let go somewhere in the middle: it stays floating.
    dock(&mut h, json!({ "operation": "moveFloating", "panel": "properties", "rect": [500, 220, 280, 500] }));
    assert_eq!(floating(&h), 1);
    // Let go touching the left side: docked on the left.
    dock(&mut h, json!({ "operation": "moveFloating", "panel": "properties", "rect": [2, 220, 280, 500] }));
    assert_eq!(floating(&h), 0, "docked");
    shot(&mut h, "3-docked-left");
    let json = serde_json::to_string(h.state().ui.docking.layout()).unwrap();
    assert!(json.contains("start") || json.contains("Start"), "on the left: {json}");
}

#[test]
fn magnet_holds_off_with_ctrl() {
    let mut h = harness(false);
    dock(&mut h, json!({ "operation": "float", "panel": "properties", "rect": [400, 200, 280, 500] }));
    h.event(egui::Event::ModifiersChanged(egui::Modifiers::CTRL));
    h.run_steps(1);
    h.state_mut().run("ui.dock", json!({ "operation": "moveFloating", "panel": "properties", "rect": [1118, 220, 280, 500] })).unwrap();
    // Ctrl held while it is let go at the right side.
    h.run_steps(1);
    h.run_steps(2);
    assert_eq!(floating(&h), 1, "Ctrl keeps it floating");
}
