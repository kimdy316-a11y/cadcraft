//! Pressing on empty space and dragging selects with a lasso: leftward a crossing lasso (what it
//! touches), rightward a window lasso (what lies inside), Space cycles window, crossing and
//! fence. Click, release and click still makes the rectangle. Pictures with CADCRAFT_LASSO_SHOTS.

use cadcraft_engine::Session;
use cadcraft_engine::geom::Vec2;
use cadcraft_ui_egui::{CadApp, Services};
use egui::{Pos2, vec2};
use egui_kittest::Harness;
use serde_json::json;

fn harness(render: bool) -> Harness<'static, CadApp> {
    let mut s = Session::new();
    s.execute("rectang", &json!({ "p1": [0, 0], "p2": [100, 80] })).unwrap();
    s.execute("circle", &json!({ "center": [250, 40], "radius": 20 })).unwrap();
    // Two short marks far out, so zooming to the extents leaves room around the rectangle.
    s.execute("line", &json!({ "points": [[-150, -120], [-148, -120]] })).unwrap();
    s.execute("line", &json!({ "points": [[420, 220], [422, 220]] })).unwrap();
    let mut app = CadApp::new(s, Services::default());
    app.ui.start_tab = false;
    let b = Harness::builder()
        .with_context_setup(cadcraft_ui_egui::framework::install_headless)
        .with_size(vec2(1400.0, 900.0))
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
    h.state_mut().run("zoom", json!({ "mode": "extents" })).unwrap();
    h.run_steps(4);
    h
}

fn screen(h: &Harness<'static, CadApp>, x: f64, y: f64) -> Pos2 {
    h.state().canvas.xf.expect("the canvas is laid out").to_screen(Vec2::new(x, y))
}

fn button(h: &mut Harness<'static, CadApp>, at: Pos2, pressed: bool) {
    h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
    h.run_steps(1);
}

/// Drag through `path` (drawing points) with the button held, a few frames per point.
fn drag(h: &mut Harness<'static, CadApp>, path: &[(f64, f64)], shot: Option<&str>) {
    let first = screen(h, path[0].0, path[0].1);
    h.event(egui::Event::PointerMoved(first));
    h.run_steps(1);
    button(h, first, true);
    for &(x, y) in &path[1..] {
        let at = screen(h, x, y);
        h.event(egui::Event::PointerMoved(at));
        h.run_steps(5);
    }
    if let (Some(name), Some(d)) = (shot, std::env::var_os("CADCRAFT_LASSO_SHOTS").map(std::path::PathBuf::from)) {
        std::fs::create_dir_all(&d).unwrap();
        h.render().unwrap().save(d.join(format!("{name}.png"))).unwrap();
    }
    let last = path[path.len() - 1];
    let end = screen(h, last.0, last.1);
    button(h, end, false);
    h.run_steps(2);
}

fn selected(h: &Harness<'static, CadApp>) -> usize {
    h.state().session.state().unwrap().selection.len()
}

/// A wavy path from the upper right to the lower left, through the rectangle's right side: what
/// the video drags.
const CROSSING_PATH: &[(f64, f64)] =
    &[(140.0, 150.0), (120.0, 120.0), (90.0, 100.0), (85.0, 60.0), (95.0, 20.0), (80.0, -20.0), (130.0, -30.0), (150.0, 40.0)];

#[test]
fn lasso_leftward_crosses_rightward_encloses_and_space_cycles() {
    let mut h = harness(std::env::var_os("CADCRAFT_LASSO_SHOTS").is_some());
    // Leftward (it ends left of where it began, partly): a crossing lasso through the rectangle.
    let leftward: Vec<(f64, f64)> = CROSSING_PATH.iter().copied().take(6).collect();
    drag(&mut h, &leftward, Some("1-crossing-lasso"));
    assert_eq!(selected(&h), 1, "the crossing lasso takes the rectangle it cuts");
    h.state_mut().session.set_selection(Vec::new());
    // Rightward around the rectangle only: a window lasso.
    let around =
        [(-20.0, -20.0), (60.0, -40.0), (140.0, -20.0), (150.0, 50.0), (130.0, 110.0), (40.0, 120.0), (-30.0, 100.0), (-25.0, 10.0), (-15.0, -25.0)];
    drag(&mut h, &around, Some("2-window-lasso"));
    assert_eq!(selected(&h), 1, "the window lasso takes the rectangle inside it, not the circle");
    h.state_mut().session.set_selection(Vec::new());
    // The same crossing path that cuts the rectangle, turned into a window lasso with Space twice
    // (crossing -> fence -> window): nothing lies wholly inside it.
    let first = screen(&h, leftward[0].0, leftward[0].1);
    h.event(egui::Event::PointerMoved(first));
    h.run_steps(1);
    button(&mut h, first, true);
    for &(x, y) in &leftward[1..] {
        h.event(egui::Event::PointerMoved(screen(&h, x, y)));
        h.run_steps(5);
    }
    for _ in 0..2 {
        h.event(egui::Event::Key { key: egui::Key::Space, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE });
        h.event(egui::Event::Text(" ".into()));
        h.run_steps(1);
    }
    let last = leftward[leftward.len() - 1];
    let end = screen(&h, last.0, last.1);
    button(&mut h, end, false);
    h.run_steps(2);
    assert_eq!(selected(&h), 0, "a window lasso through the rectangle takes nothing");
    assert!(h.state().session.running.is_none(), "Space did not reach the command line");
}

#[test]
fn lasso_click_release_click_still_makes_the_rectangle() {
    let mut h = harness(false);
    let a = screen(&h, -10.0, -10.0);
    h.event(egui::Event::PointerMoved(a));
    h.run_steps(1);
    button(&mut h, a, true);
    button(&mut h, a, false);
    let b = screen(&h, 110.0, 90.0);
    h.event(egui::Event::PointerMoved(b));
    h.run_steps(2);
    assert!(!h.state().canvas.lasso_active(), "moving with the button up draws no lasso");
    button(&mut h, b, true);
    button(&mut h, b, false);
    assert_eq!(selected(&h), 1, "the window rectangle takes the rectangle");
}

#[test]
fn lasso_a_quick_press_and_drag_is_a_rectangle() {
    let mut h = harness(false);
    // Pressed on empty space, flicked across the rectangle and let go at once: a rectangle from
    // the press to the release, not a lasso (the drag was far shorter than the drag delay).
    let a = screen(&h, -10.0, -10.0);
    let b = screen(&h, 110.0, 90.0);
    h.event(egui::Event::PointerMoved(a));
    h.run_steps(1);
    h.event(egui::Event::PointerButton { pos: a, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE });
    for k in [0.25_f32, 0.5, 0.75, 1.0] {
        h.event(egui::Event::PointerMoved(a + (b - a) * k));
    }
    h.event(egui::Event::PointerButton { pos: b, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE });
    h.run_steps(1);
    assert!(!h.state().canvas.lasso_active(), "no lasso for a flick");
    if h.state().session.pending_window.is_some() {
        // The window waits for its other corner: click it.
        button(&mut h, b, true);
        button(&mut h, b, false);
    }
    assert_eq!(selected(&h), 1, "the rectangle takes the rectangle");
}
