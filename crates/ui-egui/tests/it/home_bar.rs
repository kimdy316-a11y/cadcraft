//! The Home bar shows its panels under the tool bar with a drawing open, starts commands from its
//! buttons, and goes with Window > Home Bar. With CADCRAFT_HOME_SHOTS set, the window is saved as
//! a picture.

use cadcraft_engine::Session;
use cadcraft_ui_egui::{CadApp, Services};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::json;

fn harness(app: CadApp, render: bool) -> Harness<'static, CadApp> {
    let builder = Harness::builder().with_context_setup(cadcraft_ui_egui::framework::install_headless).with_size(egui::vec2(1700.0, 900.0));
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

fn app() -> CadApp {
    let mut s = Session::new();
    s.execute("line", &json!({ "points": [[0, 0], [10, 5]] })).unwrap();
    let mut app = CadApp::new(s, Services::default());
    app.ui.start_tab = false;
    app.ui.show_home_bar = true;
    app
}

#[test]
fn home_bar_buttons_start_their_commands_and_the_bar_can_be_hidden() {
    let directory = std::env::var_os("CADCRAFT_HOME_SHOTS").map(std::path::PathBuf::from);
    let mut h = harness(app(), directory.is_some());
    if let Some(directory) = &directory {
        std::fs::create_dir_all(directory).unwrap();
        h.render().unwrap().save(directory.join("cadcraft-home-bar.png")).unwrap();
    }
    // Names only the Home bar uses (the Tool Sets palette has its own Polyline, Move, ...).
    for name in ["Edit Attributes", "Group Edit", "Copy Clip", "QuickCalc"] {
        assert!(h.query_all_by_label(name).next().is_some(), "{name} is on the bar");
    }
    h.get_by_label("Group Edit").click();
    h.run_steps(2);
    assert_eq!(h.state().session.running.as_ref().map(|r| r.id.clone()).as_deref(), Some("groupedit"));
    h.state_mut().session.cancel();
    h.state_mut().run("ui.toggle.homebar", json!({ "on": false })).unwrap();
    h.run_steps(2);
    assert!(h.query_by_label("Group Edit").is_none(), "hidden");
}
