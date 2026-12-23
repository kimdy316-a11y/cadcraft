//! MLEADER's text step as in AutoCAD: the placed leader stays drawn while the text is typed in
//! the in-place editor at its landing, and Esc asks whether to keep the changes, Yes placing the
//! leader without text.

use cadcraft_engine::geom::Vec2;
use cadcraft_engine::{Input, Session};
use cadcraft_ui_egui::{CadApp, Services};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

fn harness() -> Harness<'static, CadApp> {
    let mut app = CadApp::new(Session::new(), Services::default());
    app.ui.start_tab = false;
    // The ribbon, as the app opens with it.
    app.ui.show_home_bar = true;
    let mut h = Harness::builder()
        .with_context_setup(cadcraft_ui_egui::framework::install_headless)
        .with_size(egui::vec2(1400.0, 1100.0))
        .wgpu()
        .build_ui_state(
            |ui, app: &mut CadApp| {
                app.logic(ui.ctx());
                app.ui(ui);
            },
            app,
        );
    h.run_steps(3);
    h
}

fn leaders(h: &Harness<'static, CadApp>) -> Vec<cadcraft_engine::doc::MLeader> {
    h.state()
        .session
        .doc()
        .unwrap()
        .model
        .iter()
        .filter_map(|e| if let cadcraft_engine::doc::EntityKind::MLeader(m) = &e.kind { Some(m.clone()) } else { None })
        .collect()
}

fn place_leader(h: &mut Harness<'static, CadApp>) {
    h.state_mut().start("mleader");
    h.run_steps(2);
    for p in [Vec2::new(2.0, 2.0), Vec2::new(5.0, 4.0)] {
        h.state_mut().session.input(Input::Point(p)).unwrap();
        h.run_steps(1);
    }
    h.run_steps(3);
}

#[test]
fn the_leader_shows_while_its_text_is_typed_and_esc_asks_to_keep_it() {
    let mut h = harness();
    place_leader(&mut h);
    assert!(h.state().session.prompt_text().contains("Enter leader text"), "{}", h.state().session.prompt_text());
    // The in-place editor is open, and the leader is drawn under it.
    if let Some(d) = std::env::var_os("CADCRAFT_MLEADER_SHOTS").map(std::path::PathBuf::from) {
        std::fs::create_dir_all(&d).unwrap();
        h.render().unwrap().save(d.join("mleader-text-step.png")).unwrap();
    }
    assert!(h.query_by_label("Close Text Editor").is_some(), "the ribbon shows the Text Editor tab");
    assert!(h.query_by_label("Text").is_some(), "the text is typed in place");
    assert!(!h.state().session.preview(Vec2::new(9.0, 9.0)).is_empty(), "the placed leader is previewed");
    if let Some(d) = std::env::var_os("CADCRAFT_MLEADER_SHOTS").map(std::path::PathBuf::from) {
        std::fs::create_dir_all(&d).unwrap();
        h.event(egui::Event::Text("12313123".to_string()));
        h.run_steps(3);
        h.render().unwrap().save(d.join("mleader-typing.png")).unwrap();
    }
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert!(h.query_by_label("Do you want to save your text changes?").is_some(), "Esc asks");
    assert!(h.state().session.running.is_some(), "the leader waits for the answer");
    // The question's Yes (the palette's cells can show Yes too).
    h.query_all_by_label("Yes").last().unwrap().click();
    h.run_steps(3);
    assert!(h.state().session.running.is_none());
    let ls = leaders(&h);
    assert_eq!(ls.len(), 1, "placed without text");
    assert!(ls[0].text.as_ref().is_none_or(|t| t.contents.is_empty()));
}

#[test]
fn no_drops_the_leader_and_cancel_goes_back_to_the_text() {
    let mut h = harness();
    place_leader(&mut h);
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    // The question's Cancel (the editor has one too), drawn last.
    h.get_all_by_label("Cancel").last().unwrap().click();
    h.run_steps(3);
    assert!(h.query_by_label("Do you want to save your text changes?").is_none());
    assert!(h.state().session.running.is_some(), "back at the text");
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    h.query_all_by_label("No").last().unwrap().click();
    h.run_steps(3);
    assert!(h.state().session.running.is_none());
    assert!(leaders(&h).is_empty(), "No places nothing");
}

/// A selected multileader's Properties: Misc, Leaders and Text groups as drafters know them.
#[test]
fn a_selected_multileader_shows_its_leader_and_text_properties() {
    let mut h = harness();
    h.state_mut().run("mleader", serde_json::json!({ "points": [[2, 2], [5, 4]], "text": "NOTE" })).unwrap();
    let handle = h.state().session.doc().unwrap().model.iter().next().unwrap().handle;
    h.state_mut().session.set_selection(vec![handle]);
    h.run_steps(4);
    if let Some(d) = std::env::var_os("CADCRAFT_MLEADER_SHOTS").map(std::path::PathBuf::from) {
        std::fs::create_dir_all(&d).unwrap();
        h.render().unwrap().save(d.join("mleader-properties.png")).unwrap();
    }
    for label in [
        "Multileader style",
        "Leader type",
        "Arrowhead size",
        "Horizontal landing",
        "Landing distance",
        "Text style",
        "Justify",
        "Line space factor",
        "Background mask",
    ] {
        assert!(h.query_by_label(label).is_some(), "{label}");
    }
}

/// A click on the drawing outside the text box ends the text, keeping what was typed, as in
/// AutoCAD; the click picks nothing.
#[test]
fn a_click_outside_keeps_the_typed_text() {
    let mut h = harness();
    place_leader(&mut h);
    h.event(egui::Event::Text("NOTE".to_string()));
    h.run_steps(3);
    let xf = h.state().canvas.xf.unwrap();
    let far = xf.rect.center() + egui::vec2(-250.0, 200.0);
    h.event(egui::Event::PointerMoved(far));
    h.run_steps(2);
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton { pos: far, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
        h.run_steps(1);
    }
    h.run_steps(3);
    assert!(h.state().session.running.is_none(), "the leader is placed: {}", h.state().session.prompt_text());
    let ls = leaders(&h);
    assert_eq!(ls.len(), 1);
    assert!(ls[0].text.as_ref().is_some_and(|t| t.contents.contains("NOTE")), "the text is kept: {:?}", ls[0].text.as_ref().map(|t| &t.contents));
}
