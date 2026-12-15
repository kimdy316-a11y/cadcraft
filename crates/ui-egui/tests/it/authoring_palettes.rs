//! The Block Authoring Palettes show down the left while the Block Editor is open, switch tabs,
//! and start authoring from a tool. With CADCRAFT_AUTHORING_SHOTS set, each tab is saved as a picture.

use cadcraft_engine::Session;
use cadcraft_ui_egui::authoring::Tab;
use cadcraft_ui_egui::{CadApp, Services};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::json;

fn harness(app: CadApp, render: bool) -> Harness<'static, CadApp> {
    let builder = Harness::builder().with_context_setup(cadcraft_ui_egui::framework::install_headless).with_size(egui::vec2(1700.0, 950.0));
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

fn editor() -> CadApp {
    let mut s = Session::new();
    let r = s.execute("rectang", &json!({ "p1": [0, 0], "p2": [900, 2100] })).unwrap();
    let r = if r["handle"].is_null() { r["handles"][0].clone() } else { r["handle"].clone() };
    s.execute("block", &json!({ "name": "DOOR", "base": [0, 0], "handles": [r], "keep": "delete" })).unwrap();
    s.execute("bedit", &json!({ "name": "DOOR" })).unwrap();
    let _ = s.zoom_extents();
    let mut app = CadApp::new(s, Services::default());
    app.ui.start_tab = false;
    app.ui.show_home_bar = true;
    app.ui.show_authoring = true;
    app
}

#[test]
fn palettes_show_in_the_block_editor_and_start_authoring() {
    let directory = std::env::var_os("CADCRAFT_AUTHORING_SHOTS").map(std::path::PathBuf::from);
    let mut h = harness(editor(), directory.is_some());
    assert!(h.query_by_label("Basepoint").is_some(), "the Parameters tab");
    for (tab, name) in [(Tab::Parameters, "parameters"), (Tab::Actions, "actions"), (Tab::ParameterSets, "sets"), (Tab::Constraints, "constraints")] {
        h.state_mut().authoring.tab = tab;
        h.run_steps(3);
        if let Some(directory) = &directory {
            std::fs::create_dir_all(directory).unwrap();
            h.render().unwrap().save(directory.join(format!("authoring-{name}.png"))).unwrap();
        }
    }
    h.state_mut().authoring.tab = Tab::Parameters;
    h.run_steps(2);
    h.get_by_label("Visibility").click();
    h.run_steps(2);
    assert_eq!(h.state().session.running.as_ref().map(|r| r.id.clone()).as_deref(), Some("bparameter"));
    assert_eq!(h.state().session.current_prompt().map(|p| p.message).as_deref(), Some("Specify parameter location"));
    h.state_mut().session.cancel();
    h.state_mut().run("bclose", json!({ "save": false })).unwrap();
    h.run_steps(2);
    assert!(h.query_by_label("Basepoint").is_none(), "gone with the Block Editor");
}

/// In Korean: the Home bar's labels fit their buttons, the Block Editor's bar replaces the Home
/// bar while the editor is open, and a linear parameter shows its dimension while it is placed.
/// Pictures with CADCRAFT_AUTHORING_SHOTS.
#[test]
fn korean_bars_and_the_linear_preview() {
    let directory = std::env::var_os("CADCRAFT_AUTHORING_SHOTS").map(std::path::PathBuf::from);
    let mut app = editor();
    app.ui.interface_language = cadcraft_ui_egui::i18n::Preference::Korean;
    let mut h = harness(app, directory.is_some());
    assert!(h.query_by_label("블록 편집기 닫기").is_some(), "the Block Editor's bar, in Korean");
    // Place a linear parameter: start, end, then the label position follows the cursor.
    h.state_mut().cmdline("bparameter l");
    h.state_mut().session.input(cadcraft_engine::Input::Point(cadcraft_engine::geom::Vec2::new(0.0, 2100.0))).unwrap();
    h.state_mut().session.input(cadcraft_engine::Input::Point(cadcraft_engine::geom::Vec2::new(900.0, 2100.0))).unwrap();
    let preview = h.state().session.preview(cadcraft_engine::geom::Vec2::new(450.0, 2400.0));
    assert!(preview.len() >= 4, "dimension lines and label: {}", preview.len());
    assert!(preview.iter().any(|e| matches!(&e.kind, cadcraft_engine::doc::EntityKind::Text(t) if t.value == "Distance1")));
    if let Some(directory) = &directory {
        std::fs::create_dir_all(directory).unwrap();
        h.render().unwrap().save(directory.join("korean-block-editor.png")).unwrap();
    }
    h.state_mut().session.cancel();
    h.state_mut().run("bclose", json!({ "save": false })).unwrap();
    h.run_steps(3);
    if let Some(directory) = &directory {
        h.render().unwrap().save(directory.join("korean-home-bar.png")).unwrap();
    }
}
