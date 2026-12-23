//! Typing in a layer list finds a layer, as in AutoCAD, instead of going to the command line:
//! the Layer drop-down on the Home tab, and the Layer Properties Manager's list.

use cadcraft_engine::Session;
use cadcraft_ui_egui::{CadApp, Services};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::json;

fn app() -> CadApp {
    let mut app = CadApp::new(Session::new(), Services::default());
    app.ui.start_tab = false;
    app.ui.show_home_bar = true;
    for name in ["Layer1", "Layer2", "Layer3"] {
        app.run("layer.new", json!({ "name": name })).unwrap();
    }
    app
}

fn harness(app: CadApp) -> Harness<'static, CadApp> {
    // The Layer Properties Manager's states combo and transparency spinners have no names yet
    // (an older gap, not what this test checks).
    let mut h = Harness::builder()
        .with_accessibility_check(false)
        .with_context_setup(cadcraft_ui_egui::framework::install_headless)
        .with_size(egui::vec2(1700.0, 900.0))
        .build_ui_state(
            |ui, app: &mut CadApp| {
                app.logic(ui.ctx());
                app.ui(ui);
            },
            app,
        );
    h.run_steps(4);
    h
}

fn type_text(h: &mut Harness<'static, CadApp>, text: &str) {
    h.event(egui::Event::Text(text.into()));
    h.run_steps(2);
}

fn focused_label(h: &Harness<'static, CadApp>) -> Option<String> {
    use egui_kittest::kittest::NodeT;
    h.ctx.memory(|m| m.focused())?;
    h.query_all(egui_kittest::kittest::by()).find(|n| n.accesskit_node().is_focused()).and_then(|n| n.accesskit_node().label())
}

/// Home ▸ Layers drop-down open: "d" moves to Defpoints and the command line stays empty;
/// Enter makes it current.
#[test]
fn typing_in_the_layer_drop_down_finds_the_layer() {
    let mut h = harness(app());
    h.get_by_label("Layer: 0").click();
    h.run_steps(2);
    type_text(&mut h, "d");
    assert!(h.state().cmd.buffer.is_empty(), "the command line didn't get the letter: {:?}", h.state().cmd.buffer);
    assert_eq!(focused_label(&h).as_deref(), Some("Defpoints"));
    h.key_press(egui::Key::Enter);
    h.run_steps(2);
    assert_eq!(h.state().session.doc().unwrap().header.str("CLAYER", "0"), "Defpoints");
}

/// Layer Properties Manager: after a click on a layer, "d" selects Defpoints, "l" again and again
/// walks through Layer1, Layer2…, the arrows move, and nothing reaches the command line.
#[test]
fn typing_in_the_layer_manager_selects_the_layer() {
    let mut a = app();
    a.ui.dialog = Some("layers".into());
    let mut h = harness(a);
    h.get_by_label("Layer3").click();
    h.run_steps(2);
    type_text(&mut h, "d");
    assert!(h.state().cmd.buffer.is_empty(), "the command line didn't get the letter");
    assert_eq!(focused_label(&h).as_deref(), Some("Defpoints"));
    // Letters more than a second apart start a new search.
    let pause = |h: &mut Harness<'static, CadApp>| {
        for _ in 0..80 {
            h.step();
        }
    };
    pause(&mut h);
    type_text(&mut h, "l");
    let first = focused_label(&h);
    assert!(first.as_deref().is_some_and(|n| n.starts_with("Layer")), "{first:?}");
    type_text(&mut h, "l");
    assert_ne!(focused_label(&h), first, "the same letter moves to the next layer starting with it");
    h.key_press(egui::Key::ArrowUp);
    h.run_steps(2);
    assert_eq!(focused_label(&h), first, "ArrowUp goes back");
    assert!(h.state().cmd.buffer.is_empty());
}
