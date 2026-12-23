//! "Block - Changes Not Saved": the question BCLOSE asks when the Block Editor has changes not
//! saved into the block, as AutoCAD's task dialog: save them into the block, discard them and
//! close the editor, or cancel and keep editing. The command line's Yes/No still answers it too.

use egui::{FontId, Pos2, Rect, RichText, Sense, Stroke, pos2, vec2};

use crate::CadApp;
use crate::theme::Tokens;

/// BCLOSE waits for its "Save changes to block?" answer: the block's name.
fn waiting(app: &CadApp) -> Option<String> {
    let running = app.session.running.as_ref()?;
    if !running.id.eq_ignore_ascii_case("bclose") {
        return None;
    }
    let prompt = app.session.current_prompt()?;
    prompt
        .message
        .starts_with("Save changes to block")
        .then(|| app.session.state().ok().and_then(|st| st.block_editor().map(str::to_string)).unwrap_or_default())
}

/// The warning sign: a yellow triangle with an exclamation mark, drawn (no glyph needed).
fn warning_sign(p: &egui::Painter, r: Rect) {
    let (top, left, right) = (pos2(r.center().x, r.top()), pos2(r.left(), r.bottom()), pos2(r.right(), r.bottom()));
    p.add(egui::Shape::convex_polygon(
        vec![top, right, left],
        egui::Color32::from_rgb(0xf5, 0xc5, 0x18),
        Stroke::new(1.0, egui::Color32::from_rgb(0xb0, 0x8a, 0x00)),
    ));
    let x = r.center().x;
    let ink = egui::Color32::from_rgb(0x20, 0x20, 0x20);
    p.line_segment([pos2(x, r.top() + r.height() * 0.32), pos2(x, r.top() + r.height() * 0.68)], Stroke::new(2.5, ink));
    p.circle_filled(pos2(x, r.top() + r.height() * 0.82), 1.6, ink);
}

/// An arrow pointing right at `at` (the command links' mark).
fn arrow(p: &egui::Painter, at: Pos2, color: egui::Color32) {
    let s = Stroke::new(1.6, color);
    p.line_segment([at, at + vec2(14.0, 0.0)], s);
    p.line_segment([at + vec2(14.0, 0.0), at + vec2(9.0, -5.0)], s);
    p.line_segment([at + vec2(14.0, 0.0), at + vec2(9.0, 5.0)], s);
}

/// A command link: an arrow and a sentence, framed when the pointer is on it. True when clicked.
fn command_link(ui: &mut egui::Ui, text: &str) -> bool {
    let t = Tokens::get();
    let width = ui.available_width();
    let galley = ui.painter().layout(text.to_string(), FontId::proportional(15.0), t.accent, width - 40.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(width, galley.size().y + 16.0), Sense::click());
    if resp.hovered() || resp.has_focus() {
        ui.painter().rect_filled(rect, 3.0, t.control_hover);
        ui.painter().rect_stroke(rect, 3.0, Stroke::new(1.0, t.accent), egui::StrokeKind::Inside);
    }
    arrow(ui.painter(), pos2(rect.left() + 10.0, rect.top() + 8.0 + 9.0), t.accent);
    ui.painter().galley(pos2(rect.left() + 34.0, rect.top() + 8.0), galley, t.accent);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, text));
    resp.clicked()
}

/// What the user chose.
enum Choice {
    Save,
    Discard,
    Cancel,
}

/// Show the question while BCLOSE asks it; answer BCLOSE with the choice.
pub fn show(app: &mut CadApp, ctx: &egui::Context) {
    let Some(name) = waiting(app) else { return };
    let t = Tokens::get();
    let mut choice = None;
    crate::modal::instant(ctx, egui::Id::unique("cc_bclose_dialog")).show(ctx, |ui| {
        ui.set_width(460.0);
        ui.label(RichText::new(crate::tl!("Block - Changes Not Saved")).color(t.text_dim));
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(34.0, 30.0), Sense::hover());
            warning_sign(ui.painter(), r);
            ui.add_space(8.0);
            ui.vertical(|ui| {
                ui.set_max_width(400.0);
                let text = RichText::new(crate::tl!("The changes you made have not been saved. What do you want to do?")).size(15.0).color(t.text);
                ui.add(egui::Label::new(text).wrap());
            });
        });
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            ui.add_space(42.0);
            ui.vertical(|ui| {
                ui.set_max_width(400.0);
                if command_link(ui, &crate::tf!("Save the changes to {name}", name = name)) {
                    choice = Some(Choice::Save);
                }
                if command_link(ui, crate::tl!("Discard the changes and close the Block Editor")) {
                    choice = Some(Choice::Discard);
                }
            });
        });
        ui.add_space(10.0);
        ui.separator();
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.add(egui::Button::new(crate::tl!("Cancel")).min_size(vec2(84.0, 24.0))).clicked() {
                choice = Some(Choice::Cancel);
            }
        });
        if crate::framework::escape_pressed(ui.ctx()) {
            choice = Some(Choice::Cancel);
        }
    });
    let Some(choice) = choice else { return };
    let answer = match choice {
        Choice::Save => "Yes",
        Choice::Discard => "No",
        Choice::Cancel => {
            app.session.cancel();
            ctx.request_repaint();
            return;
        }
    };
    if let Err(e) = app.session.input(cadcraft_engine::Input::Keyword(answer.into())) {
        app.session.echo(e.to_string());
    }
    ctx.request_repaint();
}
