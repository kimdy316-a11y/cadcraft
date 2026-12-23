//! Double-clicking TEXT, an attribute definition or a dimension edits its text in place on the
//! canvas, as in AutoCAD (#842): Enter or a click outside keeps it, Esc cancels.

use cadcraft_engine::doc::{EntityKind, Handle};
use cadcraft_engine::geom::Vec2;
use cadcraft_engine::{EditorKind, Session};
use cadcraft_ui_egui::{CadApp, Services};
use egui::{Event, Key, Modifiers, PointerButton, Pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::{Value, json};

struct Drawing {
    text: Handle,
    attdef: Handle,
    dim: Handle,
}

fn handle(v: &Value) -> Handle {
    Handle::parse_hex(v["handle"].as_str().unwrap()).unwrap()
}

fn harness() -> (Harness<'static, CadApp>, Drawing) {
    let mut app = CadApp::new(Session::new(), Services::default());
    let text = handle(&app.run("text", json!({ "at": [0, 0], "text": "HELLO", "height": 2.5 })).unwrap());
    let attdef = handle(&app.run("attdef", json!({ "tag": "TAG", "default": "D1", "at": [0, 10], "height": 2.5 })).unwrap());
    let dim = handle(&app.run("dimlinear", json!({ "p1": [0, -10], "p2": [20, -10], "at": [10, -14] })).unwrap());
    app.session.execute("view.set", &json!({ "center": [10, 0], "height": 40 })).unwrap();
    app.canvas.zoom_pending = false;
    let mut h = Harness::builder()
        .with_context_setup(cadcraft_ui_egui::framework::install_headless)
        .with_size(vec2(1600.0, 1000.0))
        .with_step_dt(1.0 / 60.0)
        .build_ui_state(
            |ui, app: &mut CadApp| {
                app.logic(ui.ctx());
                app.ui(ui);
            },
            app,
        );
    h.run_steps(5);
    (h, Drawing { text, attdef, dim })
}

fn double_click(h: &mut Harness<'_, CadApp>, at: Vec2) {
    // Far enough from any earlier click not to count as its second or third.
    h.run_steps(40);
    let pos: Pos2 = h.state().canvas.xf.unwrap().to_screen(at);
    h.event(Event::PointerMoved(pos));
    h.run_steps(2);
    for _ in 0..2 {
        for pressed in [true, false] {
            h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
            h.run_steps(1);
        }
    }
    h.run_steps(3);
}

fn value(h: &Harness<'_, CadApp>, e: Handle) -> String {
    match &h.state().session.doc().unwrap().entity(e).unwrap().kind {
        EntityKind::Text(t) => t.value.clone(),
        EntityKind::AttDef(a) => a.text.value.clone(),
        EntityKind::Dimension(d) => d.text.clone(),
        k => panic!("not text: {}", k.type_name()),
    }
}

/// The one-line editor open on the double-clicked object: its kind and starting text.
fn editor(h: &Harness<'_, CadApp>) -> Option<(EditorKind, String)> {
    h.state().session.text_editor().map(|e| (e.kind, e.mtext.contents))
}

/// Type into the in-place box: the command line gets none of it.
fn type_text(h: &mut Harness<'_, CadApp>, s: &str) {
    h.event(Event::Text(s.into()));
    h.run_steps(2);
    assert!(h.state().cmd.buffer.is_empty(), "typed into the command line: {:?}", h.state().cmd.buffer);
}

fn press(h: &mut Harness<'_, CadApp>, key: Key) {
    h.key_press(key);
    h.run_steps(3);
}

/// Close the text editor keeping the text (Ctrl+Enter).
fn finish(h: &mut Harness<'_, CadApp>) {
    h.key_press_modifiers(Modifiers::COMMAND, Key::Enter);
    h.run_steps(4);
}

fn click(h: &mut Harness<'_, CadApp>, label: &str) {
    h.get(egui_kittest::kittest::by().role(egui::accesskit::Role::Button).label(label)).click();
    h.run_steps(4);
}

/// What the text editor's box holds.
fn box_text(h: &Harness<'_, CadApp>) -> String {
    let node = h.get_all_by_role(egui::accesskit::Role::MultilineTextInput).next().expect("the text box");
    node.accesskit_node().value().unwrap_or_default()
}

const TEXT_AT: Vec2 = Vec2::new(4.0, 1.2);
const ATTDEF_AT: Vec2 = Vec2::new(2.5, 11.2);
const DIM_AT: Vec2 = Vec2::new(4.0, -14.0);

#[test]
fn double_clicked_text_is_edited_in_place_and_undone_in_one_step() {
    let (mut h, d) = harness();
    double_click(&mut h, TEXT_AT);
    assert_eq!(editor(&h), Some((EditorKind::Line, "HELLO".into())));
    // The whole text opens selected: typing replaces it.
    type_text(&mut h, "WORLD");
    press(&mut h, Key::Enter);
    assert_eq!(value(&h, d.text), "WORLD");
    assert!(editor(&h).is_none(), "the editor closed");
    h.state_mut().session.cancel();
    h.state_mut().session.undo().unwrap();
    assert_eq!(value(&h, d.text), "HELLO", "one undo takes the edit back");
}

#[test]
fn escape_and_an_emptied_box_leave_the_text_as_it_was() {
    let (mut h, d) = harness();
    double_click(&mut h, TEXT_AT);
    type_text(&mut h, "WORLD");
    press(&mut h, Key::Escape);
    // After a change Esc asks whether to keep it, as AutoCAD does; No leaves the text as it was.
    click(&mut h, "No");
    assert_eq!(value(&h, d.text), "HELLO");
    assert!(h.state().session.running.is_none(), "Esc ends the edit");

    double_click(&mut h, TEXT_AT);
    assert!(editor(&h).is_some());
    press(&mut h, Key::Backspace);
    press(&mut h, Key::Enter);
    assert_eq!(value(&h, d.text), "HELLO", "an emptied box keeps the old text");
}

#[test]
fn a_click_outside_the_box_keeps_what_was_typed() {
    let (mut h, d) = harness();
    double_click(&mut h, TEXT_AT);
    type_text(&mut h, "OUTSIDE");
    let pos = h.state().canvas.xf.unwrap().to_screen(Vec2::new(25.0, 15.0));
    h.event(Event::PointerMoved(pos));
    h.run_steps(2);
    for pressed in [true, false] {
        h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
        h.run_steps(1);
    }
    h.run_steps(3);
    assert_eq!(value(&h, d.text), "OUTSIDE");
    assert!(editor(&h).is_none());
}

#[test]
fn double_clicked_attribute_definition_is_edited_in_place() {
    let (mut h, d) = harness();
    double_click(&mut h, ATTDEF_AT);
    // TEXTEDIT edits a definition's default value (as on the command line before #842).
    assert_eq!(editor(&h), Some((EditorKind::Line, "D1".into())));
    type_text(&mut h, "D2");
    press(&mut h, Key::Enter);
    assert_eq!(value(&h, d.attdef), "D2");
    h.state_mut().session.cancel();

    double_click(&mut h, ATTDEF_AT);
    type_text(&mut h, "OTHER");
    press(&mut h, Key::Escape);
    click(&mut h, "No");
    assert_eq!(value(&h, d.attdef), "D2", "Esc and No keep it");
}

#[test]
fn double_clicked_dimension_edits_its_text_override() {
    let (mut h, d) = harness();
    double_click(&mut h, DIM_AT);
    let Some((EditorKind::Dimension { measured }, contents)) = editor(&h) else { panic!("no dimension editor: {:?}", editor(&h)) };
    assert_eq!(contents, "<>", "no override: the measured value");
    assert!(measured.starts_with("20"), "{measured}");
    // A dimension's text is edited in the text editor, as in AutoCAD: the value shows as one
    // field (never as "<>"), and what is typed goes in front of it.
    assert!(h.state().session.editing_mtext().is_some(), "the text editor is open");
    assert!(!box_text(&h).contains("<>"), "no <> in the box: {:?}", box_text(&h));
    type_text(&mut h, "TYP ");
    finish(&mut h);
    assert_eq!(value(&h, d.dim), "TYP <>", "the value is kept as the live measurement");
    h.state_mut().session.cancel();

    double_click(&mut h, DIM_AT);
    assert_eq!(editor(&h).map(|e| e.1), Some("TYP <>".into()), "the editor edits the override");
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.run_steps(2);
    press(&mut h, Key::Backspace);
    type_text(&mut h, "X");
    finish(&mut h);
    assert_eq!(value(&h, d.dim), "X", "the value can be typed over");
}

/// Typing a fraction and then another character stacks it (AutoStack); the stack's lightning
/// menu unstacks it again.
#[test]
fn a_typed_fraction_stacks_in_dimension_text() {
    let (mut h, d) = harness();
    double_click(&mut h, DIM_AT);
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.run_steps(2);
    press(&mut h, Key::Backspace);
    for c in ["3", " ", "3", "/", "4", "\""] {
        type_text(&mut h, c);
    }
    assert!(h.query_by_label("AutoStack options").is_some(), "the lightning button is under the stack");
    finish(&mut h);
    assert_eq!(value(&h, d.dim), "3 \\S3/4;\"", "the fraction was stacked");
}

/// Stack Properties sets the stack's text size: 100% writes it back as a height relative to the
/// 70% stack.
#[test]
fn stack_properties_change_the_text_size() {
    let (mut h, d) = harness();
    double_click(&mut h, DIM_AT);
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.run_steps(2);
    press(&mut h, Key::Backspace);
    for c in ["1", "/", "2", " "] {
        type_text(&mut h, c);
    }
    h.get_by_label("AutoStack options").click();
    h.run_steps(3);
    h.get_by_label("Stack Properties").click();
    h.run_steps(4);
    h.get(egui_kittest::kittest::by().role(egui::accesskit::Role::ComboBox).label("Text size")).click();
    h.run_steps(3);
    h.get(egui_kittest::kittest::by().role(egui::accesskit::Role::ListBoxOption).label("100%")).click();
    h.run_steps(3);
    click(&mut h, "OK");
    finish(&mut h);
    let v = value(&h, d.dim);
    assert!(v.contains("\\S1/2;") && v.contains("\\H"), "a 100% stack: {v}");
}

/// Esc after changing the text asks "Do you want to save your text changes?" with Yes, No and
/// Cancel, as AutoCAD does; Esc with nothing changed just closes.
#[test]
fn escape_after_a_change_asks_whether_to_save_it() {
    let (mut h, d) = harness();
    double_click(&mut h, TEXT_AT);
    press(&mut h, Key::Escape);
    assert!(h.query_by_label("Yes").is_none(), "nothing changed: no question");
    assert!(editor(&h).is_none());

    double_click(&mut h, TEXT_AT);
    type_text(&mut h, "WORLD");
    press(&mut h, Key::Escape);
    assert!(h.query_by_label("Yes").is_some() && h.query_by_label("Cancel").is_some(), "the question is up");
    click(&mut h, "Cancel");
    assert!(editor(&h).is_some(), "Cancel goes back to editing");
    press(&mut h, Key::Escape);
    click(&mut h, "Yes");
    assert_eq!(value(&h, d.text), "WORLD", "Yes keeps the change");
    assert!(editor(&h).is_none());
}

#[test]
fn textedit_through_engine_execute_opens_no_editor() {
    let (mut h, d) = harness();
    h.state_mut().run("textedit", json!({ "handle": d.text.hex(), "text": "SCRIPTED" })).unwrap();
    h.run_steps(3);
    assert_eq!(value(&h, d.text), "SCRIPTED");
    assert!(h.state().session.running.is_none());
    assert!(editor(&h).is_none());
}

/// The box covers the text as drawn, from its drawn left edge, for left-justified and
/// middle-centre text alike (not starting at a centred text's insertion point).
#[test]
fn the_box_covers_the_drawn_text_whatever_its_justification() {
    let (mut h, d) = harness();
    let mc = handle(&h.state_mut().run("text", json!({ "at": [16, 16], "text": "Middle centre", "height": 2.5, "justify": "MC" })).unwrap());
    h.run_steps(3);
    for (e, at) in [(d.text, TEXT_AT), (mc, Vec2::new(16.0, 16.0))] {
        double_click(&mut h, at);
        assert!(editor(&h).is_some(), "{e:?}: no editor");
        let drawn = {
            let s = &h.state().session;
            let doc = s.doc().unwrap();
            let EntityKind::Text(t) = &doc.entity(e).unwrap().kind else { panic!("not text") };
            let b = cadcraft_engine::render::place_text_entity(doc, t, &t.value).1;
            let xf = h.state().canvas.xf.unwrap();
            egui::Rect::from_points(&[
                xf.to_screen(b.min),
                xf.to_screen(b.max),
                xf.to_screen(Vec2::new(b.min.x, b.max.y)),
                xf.to_screen(Vec2::new(b.max.x, b.min.y)),
            ])
        };
        let area = h.ctx.memory(|m| m.area_rect(egui::Id::unique("line_editor_area"))).expect("the box is shown");
        assert!(area.expand(0.5).contains_rect(drawn), "{e:?}: box {area:?} does not cover the drawn text {drawn:?}");
        assert!((area.left() - drawn.left()).abs() <= 4.0, "{e:?}: box starts at {} but the text at {}", area.left(), drawn.left());
        press(&mut h, Key::Escape);
    }
}

/// Each box starts with no undo history: Ctrl+Z in a newly opened box can't bring back the text
/// typed into the last one (review of #842).
#[test]
fn undo_in_a_new_box_does_not_bring_back_another_objects_text() {
    let (mut h, d) = harness();
    double_click(&mut h, TEXT_AT);
    type_text(&mut h, "WORLD");
    press(&mut h, Key::Enter);
    assert_eq!(value(&h, d.text), "WORLD");
    h.state_mut().session.cancel();

    double_click(&mut h, ATTDEF_AT);
    assert_eq!(editor(&h).map(|e| e.1), Some("D1".into()));
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run_steps(2);
    press(&mut h, Key::Enter);
    assert_eq!(value(&h, d.attdef), "D1", "Ctrl+Z took another object's text");
    assert_eq!(value(&h, d.text), "WORLD");
}

/// Screenshots of the dimension box and the Unsaved Changes question (with CADCRAFT_TEXT_SHOTS).
#[test]
fn text_edit_screenshots() {
    let Some(dir) = std::env::var_os("CADCRAFT_TEXT_SHOTS").map(std::path::PathBuf::from) else { return };
    std::fs::create_dir_all(&dir).unwrap();
    let mut app = CadApp::new(Session::new(), Services::default());
    app.run("dimlinear", json!({ "p1": [0, -10], "p2": [20, -10], "at": [10, -14] })).unwrap();
    app.session.execute("view.set", &json!({ "center": [10, -12], "height": 20 })).unwrap();
    app.canvas.zoom_pending = false;
    let mut h = Harness::builder()
        .with_context_setup(cadcraft_ui_egui::framework::install_headless)
        .with_size(vec2(1600.0, 1000.0))
        .with_step_dt(1.0 / 60.0)
        .wgpu()
        .build_ui_state(
            |ui, app: &mut CadApp| {
                app.logic(ui.ctx());
                app.ui(ui);
            },
            app,
        );
    h.run_steps(5);
    double_click(&mut h, DIM_AT);
    for c in ["T", "Y", "P", " ", "1", "/", "2", " "] {
        type_text(&mut h, c);
    }
    h.render().unwrap().save(dir.join("dim-box.png")).unwrap();
    h.get_by_label("AutoStack options").click();
    h.run_steps(3);
    h.render().unwrap().save(dir.join("stack-menu.png")).unwrap();
    h.get_by_label("Stack Properties").click();
    h.run_steps(30);
    h.render().unwrap().save(dir.join("stack-properties.png")).unwrap();
    h.get(egui_kittest::kittest::by().role(egui::accesskit::Role::Button).label("Cancel")).click();
    h.run_steps(3);
    press(&mut h, Key::Escape);
    h.run_steps(3);
    h.render().unwrap().save(dir.join("unsaved.png")).unwrap();
}
