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
    ui.ctx().data_mut(|d| d.insert_temp(place_id(), (title.to_string(), String::new())));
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
    ui.painter().rect_filled(bar, 0.0, t.group_bar);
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
    // The cell's place (group, row) keeps its drop-down's state apart from every other cell's.
    ui.ctx().data_mut(|d| {
        let group = d.get_temp::<(String, String)>(place_id()).map(|p| p.0).unwrap_or_default();
        d.insert_temp(place_id(), (group, label.to_string()));
    });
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

/// The group and row being drawn.
fn place_id() -> egui::Id {
    egui::Id::unique("properties_grid_place")
}

/// The value cell that is picked (AutoCAD highlights it and shows its arrow), and the one whose
/// list is open.
fn active_id() -> egui::Id {
    egui::Id::unique("properties_grid_active_cell")
}
fn list_id() -> egui::Id {
    egui::Id::unique("properties_grid_open_list")
}

/// A drop-down value cell as AutoCAD's Properties has it. The first click picks the cell: it
/// lights up and shows its ▼ arrow. A second click (on the cell or the arrow) opens the list under
/// it, as wide as the cell; a click on an item chooses it, a click elsewhere or Escape closes it.
///
/// `labels` are the items; `current` is the item shown (if it is one); `shown` the text in the
/// cell. `sample_w` is the room before each label for its picture (0 for none), drawn by
/// `paint(painter, rect, item)` with `None` for the cell's own value. Returns the item chosen.
pub(crate) fn dropdown(
    ui: &mut egui::Ui,
    key: impl std::hash::Hash + std::fmt::Debug,
    labels: &[String],
    current: Option<usize>,
    shown: &str,
    sample_w: f32,
    paint: &dyn Fn(&egui::Painter, Rect, Option<usize>),
) -> Option<usize> {
    let enabled = ui.is_enabled();
    let t = Tokens::get();
    let place = ui.ctx().data(|d| d.get_temp::<(String, String)>(place_id())).unwrap_or_default();
    let id = egui::Id::unique(("properties_dropdown", place, key));
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(w, ROW_H - 3.0), if enabled { Sense::click() } else { Sense::hover() });
    let ctx = ui.ctx().clone();
    let active = ctx.data(|d| d.get_temp::<egui::Id>(active_id())) == Some(id);
    let mut open = ctx.data(|d| d.get_temp::<egui::Id>(list_id())) == Some(id);
    if resp.clicked() {
        if active {
            open = !open;
        } else {
            ctx.data_mut(|d| d.insert_temp(active_id(), id));
            open = false;
        }
        set_open(&ctx, id, open);
    }
    // Keyboard: Enter or Alt+Down opens the focused cell's list.
    if resp.has_focus() && ctx.input(|i| i.key_pressed(egui::Key::Enter) || (i.modifiers.alt && i.key_pressed(egui::Key::ArrowDown))) {
        ctx.data_mut(|d| d.insert_temp(active_id(), id));
        open = true;
        set_open(&ctx, id, true);
    }
    let lit = active || open;
    let p = ui.painter();
    if lit && enabled {
        p.rect_filled(rect, 0.0, t.control);
    } else if resp.hovered() && enabled {
        p.rect_filled(rect, 0.0, t.control_hover.gamma_multiply(0.35));
    }
    let text_color = if enabled { t.text } else { t.text_faint };
    let mut x = rect.left() + 4.0;
    if sample_w > 0.0 {
        let sr = Rect::from_min_size(pos2(x, rect.top() + 2.0), vec2(sample_w, rect.height() - 4.0));
        paint(p, sr, None);
        x = sr.right() + 6.0;
    }
    let mut job = egui::text::LayoutJob::simple_singleline(shown.to_string(), FontId::proportional(13.5), text_color);
    job.wrap = egui::text::TextWrapping::truncate_at_width((rect.right() - 20.0 - x).max(10.0));
    let galley = ui.painter().layout_job(job);
    ui.painter().galley(pos2(x, rect.center().y - galley.size().y / 2.0), galley, text_color);
    if lit && enabled {
        let c = pos2(rect.right() - 10.0, rect.center().y);
        ui.painter().add(Shape::convex_polygon(vec![pos2(c.x - 5.0, c.y - 2.5), pos2(c.x + 5.0, c.y - 2.5), pos2(c.x, c.y + 3.0)], t.text, Stroke::NONE));
    }
    resp.widget_info(|| {
        let mut info = egui::WidgetInfo::labeled(egui::Role::ComboBox, enabled, shown);
        info.selected = Some(open);
        info
    });
    if !open || !enabled {
        return None;
    }
    // The list under the cell. The arrows and typed letters move the highlight; Enter chooses it.
    let row_h = 17.0;
    let mut chosen = None;
    let hl_id = id.with("highlight");
    let mut hl = ctx.data(|d| d.get_temp::<usize>(hl_id)).or(current);
    let (down, up, enter) = ctx.input(|i| (i.key_pressed(egui::Key::ArrowDown), i.key_pressed(egui::Key::ArrowUp), i.key_pressed(egui::Key::Enter)));
    let names: Vec<&str> = labels.iter().map(String::as_str).collect();
    let mut moved = false;
    if let Some(k) = crate::palettes::type_ahead(&ctx, id.with("type_ahead"), &names, hl) {
        hl = Some(k);
        moved = true;
    }
    if down && !labels.is_empty() {
        hl = Some(hl.map_or(0, |h| (h + 1).min(labels.len() - 1)));
        moved = true;
    }
    if up {
        hl = Some(hl.map_or(0, |h| h.saturating_sub(1)));
        moved = true;
    }
    if enter && !resp.clicked() && ctx.data(|d| d.get_temp::<bool>(id.with("scrolled"))).is_some() {
        chosen = hl;
    }
    if let Some(h) = hl {
        ctx.data_mut(|d| d.insert_temp(hl_id, h));
    }
    let area = egui::Area::new(id.with("list"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos2(rect.left(), rect.bottom() + 1.0))
        .show(&ctx, |ui| {
            egui::Frame::NONE.fill(t.panel).stroke(Stroke::new(1.0, t.border)).show(ui, |ui| {
                ui.set_width(rect.width());
                egui::ScrollArea::vertical().id_salt(id.with("scroll")).max_height(row_h * 12.0).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    for (i, label) in labels.iter().enumerate() {
                        let (r, item) = ui.allocate_exact_size(vec2(rect.width(), row_h), Sense::click());
                        let on = current == Some(i);
                        if item.hovered() || hl == Some(i) {
                            ui.painter().rect_filled(r, 0.0, t.control_hover);
                        } else if on {
                            ui.painter().rect_filled(r, 0.0, t.control);
                        }
                        let mut x = r.left() + 4.0;
                        if sample_w > 0.0 {
                            let sr = Rect::from_min_size(pos2(x, r.top() + 2.0), vec2(sample_w, r.height() - 4.0));
                            paint(ui.painter(), sr, Some(i));
                            x = sr.right() + 6.0;
                        }
                        ui.painter().text(pos2(x, r.center().y), Align2::LEFT_CENTER, label, FontId::proportional(13.5), t.text);
                        item.widget_info(|| egui::WidgetInfo::selected(egui::Role::ListBoxOption, true, on, label));
                        if (on && ctx.data(|d| d.get_temp::<bool>(id.with("scrolled"))).is_none()) || (moved && hl == Some(i)) {
                            item.scroll_to_me(Some(egui::Align::Center));
                        }
                        if item.clicked() {
                            chosen = Some(i);
                        }
                    }
                });
            });
        });
    ctx.data_mut(|d| d.insert_temp(id.with("scrolled"), true));
    let outside = ctx.input(|i| i.pointer.any_pressed()) && !area.response.contains_pointer() && !resp.contains_pointer();
    if chosen.is_some() || outside || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        set_open(&ctx, id, false);
    }
    chosen
}

/// Open or close cell `id`'s list (one list at a time).
fn set_open(ctx: &egui::Context, id: egui::Id, open: bool) {
    ctx.data_mut(|d| {
        d.remove::<bool>(id.with("scrolled"));
        d.remove::<usize>(id.with("highlight"));
        if open {
            d.insert_temp(list_id(), id);
        } else if d.get_temp::<egui::Id>(list_id()) == Some(id) {
            d.remove::<egui::Id>(list_id());
        }
    });
}

/// Whether a Properties cell's list is open (the drawing and the command line leave keys to it).
pub(crate) fn list_open(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<egui::Id>(list_id())).is_some()
}
