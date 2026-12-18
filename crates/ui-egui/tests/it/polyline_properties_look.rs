//! A closed polyline's Properties as AutoCAD shows them: General (Color, Layer, Linetype,
//! Linetype scale, Plot style, Lineweight, Transparency, Hyperlink, Thickness), Geometry
//! (Current Vertex, Vertex X, Vertex Y, Start segment width, End segment width, Global width,
//! Elevation, Area, Length) and Misc (Closed, Linetype generation), in a grid of label and value
//! cells.

use cadcraft_engine::Session;
use cadcraft_ui_egui::{CadApp, Services};
use egui::vec2;
use egui_kittest::Harness;
use serde_json::json;

fn harness() -> Harness<'static, CadApp> {
    let mut app = CadApp::new(Session::default(), Services::default());
    app.run("rectang", json!({ "p1": [0, 0], "p2": [40, 60] })).unwrap();
    let all: Vec<String> = app.session.doc().unwrap().model.iter().map(|e| e.handle.hex()).collect();
    app.run("select", json!({ "handles": all })).unwrap();
    let mut h = Harness::builder().with_size(vec2(420.0, 1000.0)).wgpu().build_ui_state(
        move |ui, app: &mut CadApp| {
            cadcraft_ui_egui::theme::apply(ui.ctx(), egui::Theme::Dark, false);
            app.logic(&ui.ctx().clone());
            cadcraft_ui_egui::palettes::right_palettes(app, ui);
        },
        app,
    );
    h.run_steps(4);
    h
}

#[test]
fn shot() {
    let mut h = harness();
    if let Some(d) = std::env::var_os("CADCRAFT_PLINE_SHOTS").map(std::path::PathBuf::from) {
        std::fs::create_dir_all(&d).unwrap();
        h.render().unwrap().save(d.join("pline.png")).unwrap();
    }
}
