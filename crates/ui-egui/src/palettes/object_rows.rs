//! The Properties rows of one selected object, as AutoCAD lists them: a polyline's Geometry
//! (Current Vertex and its point and widths, Global width, Elevation, Area, Length) and Misc
//! (Closed, Linetype generation).

use cadcraft_doc::{Handle, LwPolyline};
use serde_json::{Value, json};

use super::{edit_field, number, pick_menu, prop_row, read_only};

/// What an object's rows need from the panel.
pub(super) struct Rows<'a> {
    pub ids: &'a Vec<String>,
    pub len: &'a dyn Fn(f64) -> String,
    pub group: &'a dyn Fn(&mut egui::Ui, &str),
}

/// The id under which the palette keeps the polyline vertex Current Vertex shows; the canvas
/// marks that vertex with an X.
pub(crate) fn current_vertex_id() -> egui::Id {
    egui::Id::unique("properties_current_vertex")
}

/// The vertex Current Vertex shows for polyline `h` (the first when another was shown).
pub(crate) fn current_vertex(ctx: &egui::Context, h: Handle) -> usize {
    ctx.data(|d| d.get_temp::<(Handle, usize)>(current_vertex_id())).filter(|(k, _)| *k == h).map_or(0, |(_, i)| i)
}

/// Current Vertex: the vertex number with the up and down arrows that step through the vertices
/// (1 to their count, wrapping), as AutoCAD's spinner does.
fn spinner(ui: &mut egui::Ui, h: Handle, count: usize) {
    let t = crate::theme::Tokens::get();
    let i = current_vertex(ui.ctx(), h).min(count.saturating_sub(1));
    let w = ui.available_width();
    let (r, resp) = ui.allocate_exact_size(egui::vec2(w, super::grid::ROW_H - 4.0), egui::Sense::hover());
    ui.painter().text(egui::pos2(r.left() + 4.0, r.center().y), egui::Align2::LEFT_CENTER, (i + 1).to_string(), egui::FontId::proportional(13.5), t.text);
    let up = egui::Rect::from_min_max(egui::pos2(r.right() - 16.0, r.top()), egui::pos2(r.right(), r.center().y));
    let down = egui::Rect::from_min_max(egui::pos2(r.right() - 16.0, r.center().y), egui::pos2(r.right(), r.bottom()));
    let mut step = 0i64;
    for (rect, dir, name) in [(up, 1i64, "Next vertex"), (down, -1, "Previous vertex")] {
        let b = ui.interact(rect, ui.scope_id().with(("vertex_step", name)), egui::Sense::click());
        let c = rect.center();
        let tri = if dir > 0 {
            vec![egui::pos2(c.x - 4.0, c.y + 2.0), egui::pos2(c.x + 4.0, c.y + 2.0), egui::pos2(c.x, c.y - 2.5)]
        } else {
            vec![egui::pos2(c.x - 4.0, c.y - 2.0), egui::pos2(c.x + 4.0, c.y - 2.0), egui::pos2(c.x, c.y + 2.5)]
        };
        let color = if b.hovered() { t.text } else { t.text_dim };
        ui.painter().add(egui::Shape::convex_polygon(tri, color, egui::Stroke::NONE));
        b.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, crate::i18n::t(name)));
        if b.clicked() {
            step = dir;
        }
    }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::SpinButton, true, (i + 1).to_string()));
    if step != 0 && count > 0 {
        let n = i64::try_from(count).unwrap_or(1);
        let next = usize::try_from((i64::try_from(i).unwrap_or(0) + step).rem_euclid(n)).unwrap_or(0);
        ui.ctx().data_mut(|d| d.insert_temp(current_vertex_id(), (h, next)));
    }
}

/// One polyline's Geometry and Misc rows; the `properties.set` parameters of an edit.
pub(super) fn polyline(ui: &mut egui::Ui, h: Handle, pl: &LwPolyline, r: &Rows<'_>, bad: &mut Option<String>) -> Option<Value> {
    let ids = r.ids;
    let len = r.len;
    let mut out = None;
    let count = pl.vertices.len();
    let i = current_vertex(ui.ctx(), h).min(count.saturating_sub(1));
    // Shown (and marked on the drawing) from the first frame the polyline is selected.
    ui.ctx().data_mut(|d| d.insert_temp(current_vertex_id(), (h, i)));
    prop_row(ui, "Current Vertex", |ui| spinner(ui, h, count));
    let v = pl.vertices.get(i).copied().unwrap_or_default();
    let field = |ui: &mut egui::Ui, out: &mut Option<Value>, bad: &mut Option<String>, label: &str, key: &str, shown: f64| {
        prop_row(ui, label, |ui| {
            if let Some(f) = number(edit_field(ui, ui.scope_id().with(("pline", key, i, ids)), len(shown)), bad) {
                *out = Some(json!({ "handles": ids, "vertex": { "index": i, key: f } }));
            }
        });
    };
    field(ui, &mut out, bad, "Vertex X", "x", v.p.x);
    field(ui, &mut out, bad, "Vertex Y", "y", v.p.y);
    field(ui, &mut out, bad, "Start segment width", "startWidth", v.start_width);
    field(ui, &mut out, bad, "End segment width", "endWidth", v.end_width);
    prop_row(ui, "Global width", |ui| {
        if let Some(f) = number(edit_field(ui, ui.scope_id().with(("pline", "width", ids)), len(pl.const_width)), bad) {
            out = Some(json!({ "handles": ids, "width": f }));
        }
    });
    prop_row(ui, "Elevation", |ui| {
        if let Some(f) = number(edit_field(ui, ui.scope_id().with(("pline", "elevation", ids)), len(pl.elevation)), bad) {
            out = Some(json!({ "handles": ids, "elevation": f }));
        }
    });
    let g = cadcraft_geom::Polyline { vertices: pl.vertices.clone(), closed: pl.closed };
    prop_row(ui, "Area", |ui| read_only(ui, &format!("{:.4}", g.area().abs())));
    prop_row(ui, "Length", |ui| read_only(ui, &len(g.len())));
    (r.group)(ui, "Misc");
    let yes_no = |b: bool| crate::i18n::t(if b { "Yes" } else { "No" }).to_string();
    prop_row(ui, "Closed", |ui| {
        if let Some(n) = pick_menu(ui, &yes_no(pl.closed), [yes_no(true), yes_no(false)]) {
            out = Some(json!({ "handles": ids, "closed": n == yes_no(true) }));
        }
    });
    let enabled = |b: bool| crate::i18n::t(if b { "Enabled" } else { "Disabled" }).to_string();
    prop_row(ui, "Linetype generation", |ui| {
        if let Some(n) = pick_menu(ui, &enabled(pl.plinegen), [enabled(true), enabled(false)]) {
            out = Some(json!({ "handles": ids, "plinegen": n == enabled(true) }));
        }
    });
    out
}
