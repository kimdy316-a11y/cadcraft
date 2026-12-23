//! The file tabs as AutoCAD's: the + for a new drawing sits after the last tab, and the button at
//! the left end opens the menu of Start, the open drawings and New Drawing, New..., Open...,
//! Save All and Close All.

use cadcraft_engine::Session;
use cadcraft_ui_egui::{CadApp, Services};
use egui::accesskit::Role;
use egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable, by};

fn harness() -> Harness<'static, CadApp> {
    let mut app = CadApp::new(Session::new(), Services::default());
    app.ui.start_tab = false;
    let mut h = Harness::builder().with_context_setup(cadcraft_ui_egui::framework::install_headless).with_size(vec2(1500.0, 900.0)).build_ui_state(
        |ui, app: &mut CadApp| {
            app.logic(ui.ctx());
            app.ui(ui);
        },
        app,
    );
    h.run_steps(3);
    h
}

fn left(n: &egui_kittest::Node<'_>) -> f64 {
    n.accesskit_node().bounding_box().map_or(0.0, |b| b.x0)
}

#[test]
fn plus_follows_the_last_tab_and_the_menu_lists_drawings_and_file_commands() {
    let mut h = harness();
    let before = h.state().session.docs.len();
    h.get(by().role(Role::Button).label("New Drawing")).click();
    h.run_steps(4);
    assert_eq!(h.state().session.docs.len(), before + 1, "+ starts a new drawing");
    let plus = left(&h.get(by().role(Role::Button).label("New Drawing")));
    let last = h.state().session.docs.last().unwrap().title.clone();
    let tab = left(&h.get(by().label(last.as_str())));
    assert!(plus > tab, "the + is right of the last tab ({plus} > {tab})");

    h.get_by_label("File tabs menu").click();
    h.run_steps(3);
    for name in ["Start", "New...", "Open...", "Save All", "Close All"] {
        assert!(h.query_by_role_and_label(Role::MenuItem, name).is_some(), "{name} is in the menu");
    }
    let first = h.state().session.docs[0].title.clone();
    h.get_by_role_and_label(Role::MenuItem, &first).click();
    h.run_steps(3);
    assert_eq!(h.state().session.active, 0, "picking a drawing switches to it");
}
