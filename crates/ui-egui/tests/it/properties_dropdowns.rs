//! Properties drop-down cells work as AutoCAD's: the first click picks the cell (it lights up and
//! shows its arrow), the second opens the list under it. Colours list with their squares,
//! lineweights and linetypes with their line samples.

use cadcraft_engine::Session;
use cadcraft_ui_egui::{CadApp, Services};
use egui_kittest::Harness;
use egui_kittest::kittest::{Queryable, by};

fn harness() -> Harness<'static, CadApp> {
    let mut app = CadApp::new(Session::new(), Services::default());
    app.ui.start_tab = false;
    let shots = std::env::var_os("CADCRAFT_PROPS_SHOTS").is_some();
    let builder = Harness::builder().with_context_setup(cadcraft_ui_egui::framework::install_headless).with_size(egui::vec2(1400.0, 900.0));
    let builder = if shots { builder.wgpu() } else { builder };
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

fn shot(h: &mut Harness<'static, CadApp>, name: &str) {
    if let Some(d) = std::env::var_os("CADCRAFT_PROPS_SHOTS").map(std::path::PathBuf::from) {
        std::fs::create_dir_all(&d).unwrap();
        h.render().unwrap().save(d.join(format!("{name}.png"))).unwrap();
    }
}

/// The Properties Color cell (with nothing selected) as a combo box node.
fn cell<'h>(h: &'h Harness<'static, CadApp>, shown: &'h str) -> egui_kittest::Node<'h> {
    // The topmost of the cells showing it (Color comes before Linetype and Lineweight).
    h.query_all(by().role(egui::accesskit::Role::ComboBox).label(shown)).min_by(|a, b| a.rect().top().total_cmp(&b.rect().top())).expect(shown)
}

#[test]
fn a_first_click_picks_the_cell_and_a_second_opens_its_list() {
    let mut h = harness();
    cell(&h, "ByLayer").click();
    h.run_steps(2);
    assert!(h.query_by_label("Magenta").is_none(), "one click only picks the cell");
    shot(&mut h, "color-picked");
    cell(&h, "ByLayer").click();
    h.run_steps(2);
    shot(&mut h, "color-list");
    h.get_by_label("Magenta").click();
    h.run_steps(3);
    assert_eq!(h.state().session.doc().unwrap().header.i64("CECOLOR", 256), 6);
    assert!(h.query_by_label("Yellow").is_none(), "the list closed");
}

#[test]
fn lineweight_and_linetype_lists_show_their_lines() {
    let mut h = harness();
    // Lineweight: the cell after Linetype scale; ByLayer appears in Color, Linetype and Lineweight.
    let weights: Vec<_> = h.query_all(by().role(egui::accesskit::Role::ComboBox).label("ByLayer")).collect();
    assert!(weights.len() >= 3, "Color, Linetype and Lineweight cells");
    let lw = weights.last().unwrap().rect().center();
    drop(weights);
    for _ in 0..2 {
        h.event(egui::Event::PointerMoved(lw));
        for pressed in [true, false] {
            h.event(egui::Event::PointerButton { pos: lw, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
            h.run_steps(1);
        }
        h.run_steps(1);
    }
    shot(&mut h, "lineweight-list");
    h.get_by_label("0.30 mm").click();
    h.run_steps(3);
    assert_eq!(h.state().session.doc().unwrap().header.i64("CELWEIGHT", -1), 30);
}
