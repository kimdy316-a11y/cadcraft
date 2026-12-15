//! BLOCK typed alone opens the Block Definition window with the objects already selected; its
//! text inputs are named. With CADCRAFT_BLOCK_SHOTS set, the window is saved as a picture.

use cadcraft_engine::Session;
use cadcraft_ui_egui::{CadApp, Services, dialogs, theme};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;

fn harness(app: CadApp, render: bool) -> Harness<'static, CadApp> {
    let builder = Harness::builder().with_size(egui::vec2(900.0, 700.0));
    let builder = if render { builder.wgpu() } else { builder };
    let mut h = builder.build_ui_state(
        |ui, app: &mut CadApp| {
            theme::apply(ui.ctx(), egui::Theme::Dark, false);
            dialogs::show(app, ui.ctx());
        },
        app,
    );
    h.run_steps(3);
    h
}

#[test]
fn block_window_shows_the_selection_and_names_its_inputs() {
    let mut s = Session::new();
    let r = s.execute("line", &json!({ "points": [[0, 0], [10, 0]] })).unwrap();
    let h = cadcraft_doc::Handle::parse_hex(r["handles"][0].as_str().unwrap()).unwrap();
    s.set_selection(vec![h]);
    let mut app = CadApp::new(s, Services::default());
    app.cmdline("b");
    let directory = std::env::var_os("CADCRAFT_BLOCK_SHOTS").map(std::path::PathBuf::from);
    let mut h = harness(app, directory.is_some());
    assert!(h.query_by_label_contains("1 object selected").is_some());
    assert!(h.query_by_label_contains("Convert to block").is_some());
    let unnamed: Vec<String> = h
        .query_all_by_role(Role::TextInput)
        .chain(h.query_all_by_role(Role::MultilineTextInput))
        .filter(|n| n.accesskit_node().label().as_deref().is_none_or(str::is_empty) && n.accesskit_node().labelled_by().next().is_none())
        .map(|n| format!("{:?}", n.accesskit_node().value()))
        .collect();
    assert!(unnamed.is_empty(), "unnamed inputs: {unnamed:?}");
    if let Some(directory) = directory {
        h.state_mut().block.name = "DOOR".into();
        h.run_steps(3);
        std::fs::create_dir_all(&directory).unwrap();
        h.render().unwrap().save(directory.join("cadcraft-block.png")).unwrap();
    }
}
