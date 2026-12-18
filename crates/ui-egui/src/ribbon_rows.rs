//! The ribbon's drop-down rows (the Annotate tab's style lists, the View tab's named views, the
//! Output tab's export choices): each row a drop-down, a search field or a row of buttons, as
//! AutoCAD stacks them beside a panel's large button.

use egui::{Align2, FontId, Rect, Sense, Shape, Stroke, pos2, vec2};
use serde_json::json;

use crate::homebar::{Combo, Row};
use crate::homebar_props::{BarData, Change};
use crate::icons;
use crate::theme::Tokens;

/// One row's height and the gap between rows.
const ROW_H: f32 = 22.0;
const GAP: f32 = 4.0;

/// The rows in `col`; the command a button started, if any. A drop-down's pick is a change.
pub fn rows(ui: &mut egui::Ui, rows: &'static [Row], col: Rect, data: &BarData, changes: &mut Vec<Change>) -> Option<&'static str> {
    let mut clicked = None;
    for (i, row) in rows.iter().enumerate() {
        let r = Rect::from_min_size(pos2(col.left(), col.top() + i as f32 * (ROW_H + GAP)), vec2(col.width(), ROW_H));
        match row {
            Row::Combo(kind) => combo(ui, r, *kind, data, changes),
            Row::Field(placeholder) => field(ui, r, placeholder),
            Row::Buttons(cmds) => {
                let mut x = r.left();
                for cmd in *cmds {
                    let label = crate::i18n::t(cmd.2);
                    let w = if cmd.2.is_empty() {
                        ROW_H + 2.0
                    } else {
                        ROW_H + 8.0 + ui.painter().layout_no_wrap(label.to_string(), FontId::proportional(12.0), Tokens::get().text).size().x
                    };
                    let br = Rect::from_min_size(pos2(x, r.top()), vec2(w, ROW_H));
                    if button(ui, br, *cmd) {
                        clicked = Some(cmd.1);
                    }
                    x += w + 2.0;
                }
            }
        }
    }
    clicked
}

/// A ribbon button: its icon and label, greyed (and not clickable) when CADCraft does not run its
/// command yet. True when clicked.
fn button(ui: &mut egui::Ui, r: Rect, cmd: crate::homebar::Cmd) -> bool {
    let t = Tokens::get();
    let enabled = crate::ribbon_tabs::runs(cmd.1);
    let resp = ui.interact(r, ui.scope_id().with(("ribbon_row", cmd.1, cmd.2)), if enabled { Sense::click() } else { Sense::hover() });
    if enabled && resp.hovered() {
        ui.painter().rect_filled(r, 3.0, t.control_hover.gamma_multiply(0.6));
    }
    let ir = Rect::from_center_size(pos2(r.left() + 2.0 + 9.0, r.center().y), vec2(18.0, 18.0));
    icons::paint(ui.painter(), ir, cmd.0, !enabled);
    let name = if cmd.2.is_empty() { cmd.1 } else { cmd.2 };
    if !cmd.2.is_empty() {
        let color = if enabled { t.text } else { t.text_dim.gamma_multiply(0.6) };
        ui.painter().text(pos2(ir.right() + 5.0, r.center().y), Align2::LEFT_CENTER, crate::i18n::t(cmd.2), FontId::proportional(12.0), color);
    }
    icons::describe_control(ui, &resp, name, None, false);
    enabled && resp.on_hover_text(crate::i18n::t(name)).clicked()
}

/// A search field's box with its placeholder (AutoCAD's Find text).
fn field(ui: &mut egui::Ui, r: Rect, placeholder: &str) {
    let t = Tokens::get();
    ui.painter().rect_filled(r, 2.0, t.control);
    ui.painter().text(pos2(r.left() + 6.0, r.center().y), Align2::LEFT_CENTER, crate::i18n::t(placeholder), FontId::proportional(12.5), t.text_faint);
    ui.painter().circle_stroke(pos2(r.right() - 11.0, r.center().y), 6.0, Stroke::new(1.2, t.text_dim));
}

/// What a drop-down lists, shows and runs: its items, the one shown, and the command and
/// parameter name a pick runs (`None`: it only shows).
fn contents(kind: Combo, data: &BarData) -> (Vec<String>, String, Option<(&'static str, &'static str)>) {
    let s = &data.styles;
    match kind {
        Combo::TextStyle => (s.text.0.clone(), s.text.1.clone(), Some(("style.current", "name"))),
        Combo::DimStyle => (s.dim.0.clone(), s.dim.1.clone(), Some(("dimstyle.current", "name"))),
        Combo::MLeaderStyle => (s.mleader.0.clone(), s.mleader.1.clone(), Some(("mleaderstyle", "name"))),
        Combo::TableStyle => (s.table.0.clone(), s.table.1.clone(), Some(("tablestyle", "name"))),
        Combo::TextHeight => (vec![s.text_size.clone()], s.text_size.clone(), None),
        Combo::DimLayer | Combo::LeaderLayer => {
            (std::iter::once("Use Current".to_string()).chain(s.layers.iter().cloned()).collect(), "Use Current".to_string(), None)
        }
        Combo::NamedView => (std::iter::once("Unsaved View".to_string()).chain(s.views.iter().cloned()).collect(), "Unsaved View".to_string(), None),
        Combo::ExportWhat => (vec!["Export: Current layout".to_string()], "Export: Current layout".to_string(), None),
        Combo::ExportSetup => (vec!["Page Setup: Current".to_string()], "Page Setup: Current".to_string(), None),
    }
}

/// A drop-down in `r`: its value and a down arrow; its list sets the current style.
fn combo(ui: &mut egui::Ui, r: Rect, kind: Combo, data: &BarData, changes: &mut Vec<Change>) {
    let t = Tokens::get();
    let (items, shown, run) = contents(kind, data);
    let enabled = run.is_some();
    let resp = ui.interact(r, ui.scope_id().with(("ribbon_combo", format!("{kind:?}"))), if enabled { Sense::click() } else { Sense::hover() });
    ui.painter().rect_filled(r, 2.0, if enabled && resp.hovered() { t.control_hover } else { t.control });
    let color = if enabled { t.text } else { t.text_dim };
    ui.painter().text(pos2(r.left() + 6.0, r.center().y), Align2::LEFT_CENTER, crate::i18n::t(&shown), FontId::proportional(12.5), color);
    let c = pos2(r.right() - 9.0, r.center().y);
    ui.painter().add(Shape::convex_polygon(
        vec![pos2(c.x - 4.0, c.y - 2.0), pos2(c.x + 4.0, c.y - 2.0), pos2(c.x, c.y + 2.5)],
        t.text_dim,
        Stroke::NONE,
    ));
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, enabled, crate::i18n::t(&shown)));
    let Some((command, key)) = run else { return };
    egui::Popup::from_toggle_button_response(&resp).width(r.width()).show(|ui| {
        for item in &items {
            if ui.selectable_label(item.eq_ignore_ascii_case(&shown), item).clicked() {
                let mut params = json!({ key: item });
                if matches!(kind, Combo::MLeaderStyle | Combo::TableStyle) {
                    params["current"] = json!(true);
                }
                changes.push(Change::Run(command, params));
                ui.close();
            }
        }
    });
}
