//! The base-to-cursor line is drawn dashed, as AutoCAD draws the rubber band, so it is not taken
//! for an object being drawn: MOVE's, and CIRCLE's radius. LINE's next segment is the object
//! itself and stays solid. Picture with CADCRAFT_RUBBER_SHOTS.

use cadcraft_engine::Input;
use cadcraft_engine::Session;
use cadcraft_engine::doc::Drawing;
use cadcraft_engine::geom::Vec2;
use cadcraft_ui_egui::{CadApp, Services};
use egui::{Event, vec2};
use egui_kittest::Harness;
use serde_json::json;

#[test]
fn moves_rubber_band_is_dashed() {
    let mut session = Session::empty();
    session.open_drawing(Drawing::new_imperial(), "Rubber band", None);
    session.execute("view.set", &json!({"center": [50, 50], "height": 100})).unwrap();
    session.settings.osmode = 0;
    session.execute("circle", &json!({"center": [30, 50], "radius": 5})).unwrap();
    let mut app = CadApp::new(session, Services::default());
    app.canvas.zoom_pending = false;
    app.ui.start_tab = false;
    let mut h =
        Harness::builder().with_context_setup(cadcraft_ui_egui::framework::install_headless).with_size(vec2(1400.0, 900.0)).wgpu().build_ui_state(
            |ui, app: &mut CadApp| {
                app.logic(ui.ctx());
                app.ui(ui);
            },
            app,
        );
    h.run_steps(5);
    let circle = h.state().session.doc().unwrap().model.iter().next().unwrap().handle;
    h.state_mut().session.set_selection(vec![circle]);
    h.state_mut().start("move");
    h.run_steps(2);
    h.state_mut().session.input(Input::Point(Vec2::new(30.0, 50.0))).unwrap();
    h.run_steps(2);
    let xf = h.state().canvas.xf.unwrap();
    let (a, b) = (xf.to_screen(Vec2::new(30.0, 50.0)), xf.to_screen(Vec2::new(75.0, 50.0)));
    h.event(Event::PointerMoved(b));
    h.run_steps(4);
    let image = h.render().unwrap();
    if let Some(d) = std::env::var_os("CADCRAFT_RUBBER_SHOTS").map(std::path::PathBuf::from) {
        std::fs::create_dir_all(&d).unwrap();
        image.save(d.join("move-rubber-band.png")).unwrap();
    }
    // Along the band, between the circle and the cursor: lit and unlit stretches alternate.
    let ppp = image.width() as f32 / 1400.0;
    let y = (a.y * ppp).round() as u32;
    let lit: Vec<bool> = (((a.x + 60.0) * ppp) as u32..((b.x - 60.0) * ppp) as u32)
        .map(|x| {
            let p = image.get_pixel(x, y).0;
            let q = image.get_pixel(x, y.saturating_sub(1)).0;
            let bright = |p: [u8; 4]| u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2]) > 300;
            bright(p) || bright(q)
        })
        .collect();
    let changes = lit.windows(2).filter(|w| w[0] != w[1]).count();
    assert!(lit.iter().any(|l| *l), "the band is drawn");
    assert!(changes >= 6, "dashed: {changes} breaks along {} px", lit.len());
}

/// A drawing at the given view, the cursor on the canvas, with `cmd` started and `base` given.
fn started(cmd: &str, base: Vec2) -> (Harness<'static, CadApp>, egui::Pos2, egui::Pos2) {
    let mut session = Session::empty();
    session.open_drawing(Drawing::new_imperial(), "Rubber band", None);
    session.execute("view.set", &json!({"center": [50, 50], "height": 100})).unwrap();
    session.settings.osmode = 0;
    let mut app = CadApp::new(session, Services::default());
    app.canvas.zoom_pending = false;
    app.ui.start_tab = false;
    let mut h =
        Harness::builder().with_context_setup(cadcraft_ui_egui::framework::install_headless).with_size(vec2(1400.0, 900.0)).wgpu().build_ui_state(
            |ui, app: &mut CadApp| {
                app.logic(ui.ctx());
                app.ui(ui);
            },
            app,
        );
    h.run_steps(5);
    h.state_mut().start(cmd);
    h.run_steps(2);
    h.state_mut().session.input(Input::Point(base)).unwrap();
    h.run_steps(2);
    let xf = h.state().canvas.xf.unwrap();
    let (a, b) = (xf.to_screen(base), xf.to_screen(Vec2::new(base.x + 45.0, base.y)));
    h.event(Event::PointerMoved(b));
    h.run_steps(4);
    (h, a, b)
}

/// How often the line from `a` to `b` turns from lit to unlit, between its ends (and whether
/// any of it is lit).
fn breaks(h: &mut Harness<'static, CadApp>, a: egui::Pos2, b: egui::Pos2, name: &str) -> (bool, usize) {
    let image = h.render().unwrap();
    if let Some(d) = std::env::var_os("CADCRAFT_RUBBER_SHOTS").map(std::path::PathBuf::from) {
        std::fs::create_dir_all(&d).unwrap();
        image.save(d.join(format!("{name}.png"))).unwrap();
    }
    let ppp = image.width() as f32 / 1400.0;
    let y = (a.y * ppp).round() as u32;
    let lit: Vec<bool> = (((a.x + 20.0) * ppp) as u32..((b.x - 40.0) * ppp) as u32)
        .map(|x| {
            let bright = |p: [u8; 4]| u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2]) > 300;
            bright(image.get_pixel(x, y).0) || bright(image.get_pixel(x, y.saturating_sub(1)).0)
        })
        .collect();
    (lit.iter().any(|l| *l), lit.windows(2).filter(|w| w[0] != w[1]).count())
}

#[test]
fn circles_radius_band_is_dashed_and_lines_next_segment_is_solid() {
    let (mut h, a, b) = started("circle", Vec2::new(30.0, 50.0));
    let (drawn, changes) = breaks(&mut h, a, b, "circle-rubber-band");
    assert!(drawn, "the radius band is drawn");
    assert!(changes >= 6, "CIRCLE's radius band is dashed: {changes} breaks");
    let (mut h, a, b) = started("line", Vec2::new(30.0, 50.0));
    let (drawn, changes) = breaks(&mut h, a, b, "line-segment");
    assert!(drawn, "the next segment is drawn");
    assert!(changes <= 2, "LINE's next segment is solid: {changes} breaks");
}

/// ARC's band from its start point to the cursor is dashed (asked for the second point).
#[test]
fn arcs_band_is_dashed() {
    let (mut h, a, b) = started("arc", Vec2::new(30.0, 50.0));
    let (drawn, changes) = breaks(&mut h, a, b, "arc-rubber-band");
    assert!(drawn, "the band is drawn");
    assert!(changes >= 6, "ARC's band is dashed: {changes} breaks");
}
