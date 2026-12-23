//! The one-line in-place text editor (#842): double-clicking TEXT, an attribute definition or a
//! dimension (TEXTEDIT with the object picked) opens a text box over the text, at its position
//! and height. Enter or a click outside keeps what was typed, Esc cancels; an emptied box keeps a
//! text's old value and gives a dimension back its measured value (`<>`). What the box edits comes
//! from the engine ([`cadcraft_engine::Session::text_editor`]); the new text goes back through
//! the running command, so undo, scripts and the command line work as before.

use cadcraft_engine::{EditorKind, Input, TextEditor};
use egui::text::{CCursor, CCursorRange};
use egui::{Color32, FontId, Key, LayerId, Stroke, pos2, vec2};

use crate::CadApp;
use crate::theme::Tokens;

/// Smallest and largest size of the text in the box, in points: readable at any zoom.
const MIN_PX: f32 = 13.0;
const MAX_PX: f32 = 36.0;
/// The box's margin around the text, in points.
const MARGIN: f32 = 3.0;

#[derive(Clone)]
struct State {
    /// The object being edited ([`TextEditor::key`]): another one starts afresh.
    key: String,
    /// The drawing that holds the object ([`cadcraft_engine::DocState::uid`]): handles repeat
    /// across drawings, so a draft never goes to another drawing's object.
    drawing: Option<u64>,
    text: String,
    /// What the box opened with: Esc after a change asks whether to keep it.
    initial: String,
    /// Esc after a change: the Unsaved Changes question is up.
    asking: bool,
    /// The box has taken the keyboard once (typing goes into it, not the command line).
    focused: bool,
}

/// A dimension's text as it shows in the box: the measurement where `<>` stands (or alone when
/// the text is the measurement), as AutoCAD shows the value rather than its placeholder.
fn shown(contents: &str, measured: &str) -> String {
    if contents.is_empty() { measured.to_string() } else { contents.replacen("<>", measured, 1) }
}

/// The text to keep for a dimension: the measurement, where it still stands whole, goes back to
/// `<>` so the value keeps following the geometry.
fn stored(text: &str, measured: &str) -> String {
    if !measured.is_empty() && text.contains(measured) { text.replacen(measured, "<>", 1) } else { text.to_string() }
}

fn state_id() -> egui::Id {
    egui::Id::unique("line_editor_state")
}

fn edit_id() -> egui::Id {
    egui::Id::unique("line_editor_text")
}

/// The one-line text the running command asks for, when it is asking for it now.
fn current(app: &CadApp) -> Option<TextEditor> {
    let ed = app.session.text_editor()?;
    let asking = app.session.current_prompt().is_some_and(|p| p.accept.text && !p.accept.point);
    (asking && matches!(ed.kind, EditorKind::Line | EditorKind::Dimension { .. })).then_some(ed)
}

enum Done {
    No,
    Ok,
    Cancel,
}

/// Whether the one-line editor is open: it reads its own Esc (it may ask to keep the text).
pub fn open(app: &CadApp) -> bool {
    current(app).is_some()
}

/// Show the editor while TEXTEDIT asks for one line of text; clears its state otherwise.
pub fn show(app: &mut CadApp, ctx: &egui::Context) {
    let Some(ed) = current(app) else {
        ctx.data_mut(|d| d.remove::<State>(state_id()));
        return;
    };
    let t = Tokens::get();
    let mt = &ed.mtext;
    let drawing = app.session.state().ok().map(|st| st.uid);
    let kept = ctx.data_mut(|d| d.get_temp::<State>(state_id())).filter(|st| st.key == ed.key && st.drawing == drawing);
    // A click outside counts from the frame after the box opened (not the double-click itself).
    let armed = kept.is_some();
    let measured = match &ed.kind {
        EditorKind::Dimension { measured } => Some(measured.clone()),
        _ => None,
    };
    let mut st = kept.unwrap_or_else(|| {
        let text = measured.as_deref().map_or_else(|| mt.contents.clone(), |m| shown(&mt.contents, m));
        State { key: ed.key.clone(), drawing, initial: text.clone(), text, asking: false, focused: false }
    });

    let (rect, scale) = app.canvas.xf.map_or((ctx.content_rect(), 20.0), |x| (x.rect, x.scale.max(1e-6)));
    let height = if mt.height > 0.0 && mt.height.is_finite() { mt.height } else { 0.2 };
    let text_px = (height * scale) as f32;
    let text_px = if text_px.is_finite() { text_px.clamp(0.0, 10_000.0) } else { 0.0 };
    let px = text_px.clamp(MIN_PX, MAX_PX);
    let font = FontId::proportional(px);
    let typed_w = ctx.layer_painter(LayerId::background()).layout_no_wrap(st.text.clone(), font.clone(), Color32::WHITE).size().x;
    // The text as drawn on screen (one line of text): the box covers it, for every justification.
    let drawn = ed.extents.zip(app.canvas.xf).map(|(b, x)| {
        let corners = [(b.min.x, b.min.y), (b.max.x, b.min.y), (b.max.x, b.max.y), (b.min.x, b.max.y)];
        egui::Rect::from_points(&corners.map(|(cx, cy)| x.to_screen(cadcraft_geom::Vec2::new(cx, cy))))
    });
    let drawn = drawn.filter(|r| r.is_finite() && r.is_positive());
    let width = (typed_w.max(drawn.map_or(0.0, |r| r.width())) + 2.0 * px).clamp(120.0, (rect.width() * 0.9).max(120.0));
    // Without drawn extents the box sits over the text by its justification: left, centre or
    // right, and top, middle or baseline. Rotation is ignored while editing, as in the MTEXT editor.
    let code = mt.attach.clamp(1, 9) - 1;
    let (col, row) = (f32::from(code % 3), code / 3);
    let anchor = app.canvas.xf.map_or(rect.center(), |x| x.to_screen(mt.insert.xy()));
    let middle = match (drawn, row) {
        (Some(r), _) => r.center().y,
        (None, 0) => anchor.y + text_px / 2.0,
        (None, 1) => anchor.y,
        (None, _) => anchor.y - text_px / 2.0,
    };
    // Tall enough to cover the drawn text too.
    let pad_y = drawn.map_or(MARGIN, |r| ((r.height() - px) / 2.0 + MARGIN).clamp(MARGIN, 120.0));
    let box_h = px + 2.0 * pad_y + 2.0;
    let max_x = (rect.right() - width - 8.0).max(rect.left());
    let max_y = (rect.bottom() - box_h - 24.0).max(rect.top());
    let left = drawn.map_or(anchor.x - col * width / 2.0, |r| r.left() - MARGIN);
    let x = left.clamp(rect.left(), max_x);
    let y = (middle - box_h / 2.0).clamp(rect.top(), max_y);

    let mut done = Done::No;
    let area = egui::Area::new(egui::Id::unique("line_editor_area"))
        .default_width(width + 2.0 * MARGIN)
        .order(egui::Order::Foreground)
        .fixed_pos(pos2(x, y))
        .show(ctx, |ui| {
            egui::Frame::NONE
                .fill(t.panel)
                .stroke(Stroke::new(1.0, t.accent))
                .inner_margin(egui::Margin::symmetric(MARGIN as i8, pad_y.round() as i8))
                .show(ui, |ui| {
                    // As wide as worked out above (an area is otherwise narrower than a long text).
                    ui.set_width(width);
                    // Every box shares one text field: a new one starts with no undo history, so
                    // Ctrl+Z can't bring back another object's text.
                    if !st.focused {
                        let mut s = egui::TextEdit::load_state(ui.ctx(), edit_id()).unwrap_or_default();
                        s.clear_undoer();
                        s.store(ui.ctx(), edit_id());
                    }
                    let out = egui::TextEdit::singleline(&mut st.text)
                        .id(edit_id())
                        .font(font)
                        .text_color(t.text)
                        .frame(egui::Frame::NONE)
                        .desired_width(width)
                        .show(ui);
                    // A text opens with the whole of it selected, as AutoCAD's does: typing replaces
                    // it. A dimension opens with the cursor before its value, which typing
                    // leaves in place.
                    if !st.focused {
                        out.response.request_focus();
                        let mut s = out.state;
                        let end = if measured.is_some() { 0 } else { st.text.chars().count() };
                        s.cursor.set_char_range(Some(CCursorRange::two(CCursor::new(0), CCursor::new(end))));
                        s.store(ui.ctx(), edit_id());
                        st.focused = true;
                    }
                    // The measured value shows as a field, shaded as AutoCAD shades it.
                    if let Some(m) = measured.as_deref().filter(|m| !m.is_empty())
                        && let Some(at) = st.text.find(m)
                    {
                        let from = st.text[..at].chars().count();
                        let to = from + m.chars().count();
                        let a = out.galley.pos_from_cursor(CCursor::new(from));
                        let b = out.galley.pos_from_cursor(CCursor::new(to));
                        let field = egui::Rect::from_min_max(out.galley_pos + a.min.to_vec2(), out.galley_pos + vec2(b.min.x, a.max.y));
                        ui.painter().rect_filled(field, 0.0, Color32::from_rgba_unmultiplied(0x80, 0x80, 0xFF, 70));
                    }
                    if out.response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                        done = Done::Ok;
                    }
                });
        });
    let outside = ctx.input(|i| i.pointer.primary_pressed() && i.pointer.interact_pos().is_some_and(|p| !area.response.rect.contains(p)));
    if st.asking {
        // The Unsaved Changes question: Yes keeps the change, No drops it, Cancel goes back.
        match unsaved_changes(app, ctx) {
            Some(Answer::Yes) => done = Done::Ok,
            Some(Answer::No) => done = Done::Cancel,
            Some(Answer::Back) => st.asking = false,
            None => {}
        }
    } else if !crate::keys::recording(ctx) && crate::framework::escape_pressed(ctx) {
        // An Esc while a shortcut is being recorded is the recorder's. After a change Esc asks
        // whether to keep it, as AutoCAD's text editor does (or does what was chosen to always do).
        done = if st.text == st.initial {
            Done::Cancel
        } else {
            match app.ui.mtext_escape {
                Some(true) => Done::Ok,
                Some(false) => Done::Cancel,
                None => {
                    st.asking = true;
                    Done::No
                }
            }
        };
    } else if armed && outside {
        done = Done::Ok;
    }
    match done {
        Done::No => {
            ctx.data_mut(|d| d.insert_temp(state_id(), st));
        }
        Done::Ok => {
            ctx.data_mut(|d| d.remove::<State>(state_id()));
            let new = st.text.replace(['\r', '\n'], " ");
            let dimension = matches!(ed.kind, EditorKind::Dimension { .. });
            // Emptied: a text keeps its value, a dimension shows its measurement again.
            let new = if new == st.initial { mt.contents.clone() } else { measured.as_deref().map_or(new.clone(), |m| stored(&new, m)) };
            let answer = match new.as_str() {
                "" if dimension => (mt.contents != "<>" && !mt.contents.is_empty()).then(|| "<>".to_string()),
                "" => None,
                s if s == mt.contents => None,
                _ => Some(new),
            };
            // Unchanged text is kept with Enter: no undo step.
            let r = app.session.input(answer.map_or(Input::Enter, Input::Text));
            if let Err(e) = r {
                app.session.echo(e.to_string());
            }
        }
        Done::Cancel => {
            ctx.data_mut(|d| d.remove::<State>(state_id()));
            app.session.cancel();
        }
    }
}

/// The answer to the Unsaved Changes question: keep the change, drop it, or go back to editing.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Answer {
    Yes,
    No,
    Back,
}

/// Multiline Text - Unsaved Changes, as AutoCAD asks it after Esc in its text editors: "Do you
/// want to save your text changes?" with Yes (Enter), No and Cancel (Esc), and Always perform my
/// current choice, which makes Esc give that answer from then on. `None` while it waits.
pub(crate) fn unsaved_changes(app: &mut CadApp, ctx: &egui::Context) -> Option<Answer> {
    use crate::win32;
    let always_id = egui::Id::unique("text_unsaved_always");
    let mut always = ctx.data(|d| d.get_temp::<bool>(always_id)).unwrap_or(false);
    let mut answer = None;
    win32::with_light(ctx, || {
        let shown = win32::window(ctx, "text_unsaved", crate::tl!("Multiline Text - Unsaved Changes"), vec2(724.0, 201.0), |d| {
            let body = d.r(0.0, 41.0, 724.0, 136.0);
            d.ui.painter().rect_filled(body, 0.0, Color32::WHITE);
            // The warning sign: a yellow triangle with a black "!".
            let c = d.p(37.0, 81.0);
            let tri = vec![c + vec2(0.0, -12.0), c + vec2(12.5, 10.0), c + vec2(-12.5, 10.0)];
            d.ui.painter().add(egui::Shape::convex_polygon(
                tri,
                Color32::from_rgb(0xF8, 0xC9, 0x1E),
                Stroke::new(1.0, Color32::from_rgb(0xC8, 0x95, 0x00)),
            ));
            d.ui.painter().text(c + vec2(0.0, 1.5), egui::Align2::CENTER_CENTER, "!", FontId::proportional(14.0), Color32::BLACK);
            let question = crate::tl!("Do you want to save your text changes?");
            let at = d.ui.painter().text(
                d.p(77.0, 76.0),
                egui::Align2::LEFT_CENTER,
                question,
                FontId::proportional(15.0),
                Color32::from_rgb(0x1E, 0x3A, 0x8A),
            );
            let label = d.ui.interact(at, d.ui.scope_id().with("question"), egui::Sense::hover());
            label.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, question));
            d.check(28.0, 172.0, "Always perform my current choice", &mut always, true);
            for (x, label, a) in [(372.0, "Yes", Answer::Yes), (487.0, "No", Answer::No), (602.0, "Cancel", Answer::Back)] {
                if d.button([x, 153.0, x + 104.0, 187.0], label, true, a == Answer::Yes) {
                    answer = Some(a);
                }
            }
        });
        if let Some((_, true)) = shown {
            answer = Some(Answer::Back);
        }
    });
    if answer.is_none() {
        if ctx.input(|i| i.key_pressed(Key::Enter)) {
            answer = Some(Answer::Yes);
        } else if crate::framework::escape_pressed(ctx) {
            answer = Some(Answer::Back);
        }
    }
    ctx.data_mut(|d| d.insert_temp(always_id, always));
    if always && let Some(a @ (Answer::Yes | Answer::No)) = answer {
        app.ui.mtext_escape = Some(a == Answer::Yes);
    }
    answer
}

#[cfg(test)]
mod tests {
    use cadcraft_engine::geom::Vec2;
    use cadcraft_engine::{Input, Session};
    use serde_json::json;

    use super::{State, state_id};
    use crate::{CadApp, Services};

    fn frame(app: &mut CadApp, ctx: &egui::Context) {
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| super::show(app, ui.ctx()));
        out.textures_delta.clear();
    }

    fn edit_text_at_origin(app: &mut CadApp) -> String {
        app.start("textedit");
        app.session.input(Input::Point(Vec2::new(0.5, 0.5))).unwrap();
        app.session.text_editor().expect("a one-line editor").key
    }

    /// A draft typed for one drawing's object is never shown or kept for an object of another
    /// drawing with the same handle (review of #842).
    #[test]
    fn a_draft_stays_with_its_drawing() {
        let mut app = CadApp::new(Session::new(), Services::default());
        let ctx = egui::Context::default();
        app.run("text", json!({ "at": [0, 0], "text": "FIRST", "height": 2.5 })).unwrap();
        let first = edit_text_at_origin(&mut app);
        frame(&mut app, &ctx);
        // Something typed into the first drawing's box.
        ctx.data_mut(|d| {
            let mut st = d.get_temp::<State>(state_id()).unwrap();
            st.text = "DRAFT".into();
            d.insert_temp(state_id(), st);
        });
        // Another drawing, with an object of the same handle, edited before any frame without a box.
        app.session.cancel();
        app.session.execute("new", &json!({})).unwrap();
        app.run("text", json!({ "at": [0, 0], "text": "SECOND", "height": 2.5 })).unwrap();
        assert_eq!(edit_text_at_origin(&mut app), first, "the same handle in both drawings");
        frame(&mut app, &ctx);
        let st = ctx.data_mut(|d| d.get_temp::<State>(state_id())).unwrap();
        assert_eq!(st.text, "SECOND", "the box shows the second drawing's text, not the draft");
    }
}
