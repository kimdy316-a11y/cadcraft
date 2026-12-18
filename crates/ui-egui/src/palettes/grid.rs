//! The Properties palette's grid, as AutoCAD draws it: each group a dark title bar with its name
//! and a triangle that folds it, each property a row of two cells (the name on the left, the value
//! on the right) under an indent strip, ruled by thin lines. A value shows as plain text in its
//! cell; its drop-down arrow or text box shows when the pointer is on it.

use egui::{Align2, Color32, FontId, Rect, Sense, Shape, Stroke, pos2, vec2};

use crate::theme::Tokens;

/// A row's height, a group title's, and the indent strip's width.
pub(crate) const ROW_H: f32 = 24.0;
const GROUP_H: f32 = 26.0;
const INDENT: f32 = 22.0;

/// The grid's colours: the cells, the rules between them, the group titles.
fn cell() -> Color32 {
    Tokens::get().panel
}
fn rule() -> Color32 {
    Tokens::get().chrome_dark
}

/// Where the value cell starts in a row from `left` to `right`.
fn split(left: f32, right: f32) -> f32 {
    left + INDENT + ((right - left - INDENT) * 0.46).max(110.0)
}

/// The id under which a palette remembers whether the group being drawn is folded.
fn open_id() -> egui::Id {
    egui::Id::unique("properties_grid_group_open")
}

/// A group's title bar: its name and the triangle that folds it (pointing down when open, right
/// when folded). The rows after it, up to the next title, show only while it is open.
pub(crate) fn group(ui: &mut egui::Ui, title: &str) {
    let t = Tokens::get();
    let w = ui.available_width();
    let (r, resp) = ui.allocate_exact_size(vec2(w, GROUP_H), Sense::click());
    let key = egui::Id::unique(("properties_group_folded", title));
    let mut folded = ui.ctx().data(|d| d.get_temp::<bool>(key)).unwrap_or(false);
    if resp.clicked() {
        folded = !folded;
        ui.ctx().data_mut(|d| d.insert_temp(key, folded));
    }
    let bar = Rect::from_min_max(pos2(r.left(), r.top() + 1.0), r.max);
    ui.painter().rect_filled(bar, 0.0, t.chrome_dark);
    let name = crate::i18n::t(title);
    ui.painter().text(pos2(bar.left() + 10.0, bar.center().y), Align2::LEFT_CENTER, name, FontId::proportional(14.0), t.text);
    let c = pos2(bar.right() - 18.0, bar.center().y);
    let tri = if folded {
        vec![pos2(c.x - 2.5, c.y - 5.0), pos2(c.x + 3.0, c.y), pos2(c.x - 2.5, c.y + 5.0)]
    } else {
        vec![pos2(c.x - 5.0, c.y - 2.5), pos2(c.x + 5.0, c.y - 2.5), pos2(c.x, c.y + 3.0)]
    };
    ui.painter().add(Shape::convex_polygon(tri, t.text_dim, Stroke::NONE));
    // A heading that folds, not a button: its name can be a menu's (View) or a row's.
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Heading, true, !folded, name));
    ui.ctx().data_mut(|d| d.insert_temp(open_id(), !folded));
}

/// Whether the group being drawn is open (a palette without titles is).
pub(crate) fn open(ui: &egui::Ui) -> bool {
    ui.ctx().data(|d| d.get_temp::<bool>(open_id())).unwrap_or(true)
}

/// Start a palette's grid: rows before any title show.
pub(crate) fn begin(ui: &egui::Ui) {
    ui.ctx().data_mut(|d| d.insert_temp(open_id(), true));
}

/// A property's row: `label` in its cell (in `label_color`; `sense` lets it take clicks, for a
/// menu on it), and `add` drawing the value in the value cell, where buttons, menus and text
/// boxes are drawn flat as AutoCAD's cells are. Returns the label's response, or `None` when the
/// group is folded and the row is not drawn.
pub(crate) fn row(ui: &mut egui::Ui, label: &str, label_color: Color32, sense: Sense, add: impl FnOnce(&mut egui::Ui)) -> Option<egui::Response> {
    if !open(ui) {
        return None;
    }
    let t = Tokens::get();
    let w = ui.available_width();
    let (r, _) = ui.allocate_exact_size(vec2(w, ROW_H), Sense::hover());
    let x = split(r.left(), r.right());
    let p = ui.painter();
    p.rect_filled(Rect::from_min_max(r.min, pos2(r.left() + INDENT, r.bottom())), 0.0, t.chrome_dark);
    p.rect_filled(Rect::from_min_max(pos2(r.left() + INDENT, r.top()), r.max), 0.0, cell());
    p.line_segment([pos2(r.left() + INDENT, r.bottom() - 0.5), pos2(r.right(), r.bottom() - 0.5)], Stroke::new(1.0, rule()));
    p.line_segment([pos2(x - 0.5, r.top()), pos2(x - 0.5, r.bottom())], Stroke::new(1.0, rule()));
    p.line_segment([pos2(r.left() + INDENT, r.top()), pos2(r.left() + INDENT, r.bottom())], Stroke::new(1.0, rule()));
    let lr = Rect::from_min_max(pos2(r.left() + INDENT, r.top()), pos2(x - 1.0, r.bottom()));
    let label_resp = ui.interact(lr, ui.scope_id().with(("grid_label", label)), sense);
    let font = FontId::proportional(13.5);
    let galley = ui.painter().layout(label.to_string(), font, label_color, lr.width() - 10.0);
    let galley = if galley.rows.len() > 1 {
        // A name too long for its cell ends in "..." as AutoCAD cuts it.
        let mut job = egui::text::LayoutJob::simple_singleline(label.to_string(), FontId::proportional(13.5), label_color);
        job.wrap = egui::text::TextWrapping::truncate_at_width(lr.width() - 10.0);
        ui.painter().layout_job(job)
    } else {
        galley
    };
    ui.painter().galley(pos2(lr.left() + 9.0, lr.center().y - galley.size().y / 2.0), galley, label_color);
    label_resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, ui.is_enabled(), label));
    let vr = Rect::from_min_max(pos2(x + 1.0, r.top() + 2.0), pos2(r.right() - 1.0, r.bottom() - 1.0));
    let label_id = label_resp.id;
    ui.scope_builder(egui::UiBuilder::new().max_rect(vr).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
        flat(ui);
        ui.label_inputs_by(label_id, add);
    });
    Some(label_resp)
}

/// Draw the cell's widgets flat: no button fill or frame until the pointer is on them, text boxes
/// with the cell's own colour, text at the cell's size.
fn flat(ui: &mut egui::Ui) {
    let t = Tokens::get();
    ui.spacing_mut().button_padding = vec2(4.0, 1.0);
    ui.spacing_mut().interact_size.y = ROW_H - 4.0;
    let v = ui.visuals_mut();
    v.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
    v.widgets.inactive.bg_fill = Color32::TRANSPARENT;
    v.widgets.inactive.bg_stroke = Stroke::NONE;
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, t.text);
    v.widgets.noninteractive.bg_stroke = Stroke::NONE;
    v.widgets.hovered.weak_bg_fill = t.control_hover.gamma_multiply(0.5);
    v.widgets.hovered.bg_stroke = Stroke::NONE;
    v.widgets.active.bg_stroke = Stroke::NONE;
    v.widgets.open.weak_bg_fill = t.control_hover.gamma_multiply(0.5);
    v.extreme_bg_color = cell();
    v.text_edit_bg_color = Some(cell());
}
