//! The Properties rows of one selected object, as AutoCAD lists them: a polyline's Geometry
//! (Current Vertex and its point and widths, Global width, Elevation, Area, Length) and Misc
//! (Closed, Linetype generation).

use cadcraft_doc::{Drawing, Handle, Hatch, Insert, LwPolyline};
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

/// A drawing unit's name (INSUNITS code) and its length in inches (unitless: none).
fn unit(code: u8) -> (&'static str, Option<f64>) {
    match code {
        1 => ("Inches", Some(1.0)),
        2 => ("Feet", Some(12.0)),
        3 => ("Miles", Some(63_360.0)),
        4 => ("Millimeters", Some(1.0 / 25.4)),
        5 => ("Centimeters", Some(1.0 / 2.54)),
        6 => ("Meters", Some(1000.0 / 25.4)),
        7 => ("Kilometers", Some(1_000_000.0 / 25.4)),
        8 => ("Microinches", Some(1e-6)),
        9 => ("Mils", Some(0.001)),
        10 => ("Yards", Some(36.0)),
        14 => ("Decimeters", Some(100.0 / 25.4)),
        _ => ("Unitless", None),
    }
}

/// One block reference's Geometry rows (Position X, Y, Z and Scale X, Y, Z) and Misc rows (Name,
/// Rotation, Annotative, Block Unit, Unit factor); the `properties.set` parameters of an edit.
/// `name` is the block's name as shown (a dynamic block's own); `rotation` the angle as the drawing
/// shows directions.
pub(super) fn insert(ui: &mut egui::Ui, d: &Drawing, i: &Insert, name: &str, rotation: &str, r: &Rows<'_>, bad: &mut Option<String>) -> Option<Value> {
    let ids = r.ids;
    let len = r.len;
    let mut out = None;
    let p = i.insert;
    for (label, key, shown, at) in [("Position X", "px", p.x, 0), ("Position Y", "py", p.y, 1), ("Position Z", "pz", p.z, 2)] {
        prop_row(ui, label, |ui| {
            if let Some(f) = number(edit_field(ui, ui.scope_id().with(("insert", key, ids)), len(shown)), bad) {
                let mut xyz = [p.x, p.y, p.z];
                xyz[at] = f;
                out = Some(json!({ "handles": ids, "position": xyz }));
            }
        });
    }
    for (label, key, shown) in [("Scale X", "scaleX", i.scale.x), ("Scale Y", "scaleY", i.scale.y), ("Scale Z", "scaleZ", i.scale.z)] {
        prop_row(ui, label, |ui| {
            if let Some(f) = number(edit_field(ui, ui.scope_id().with(("insert", key, ids)), format!("{shown:.4}")), bad) {
                out = Some(json!({ "handles": ids, key: f }));
            }
        });
    }
    (r.group)(ui, "Misc");
    prop_row(ui, "Name", |ui| read_only(ui, name));
    prop_row(ui, "Rotation", |ui| {
        if let Some(f) = number(edit_field(ui, ui.scope_id().with(("insert", "rotation", ids)), rotation.to_string()), bad) {
            out = Some(json!({ "handles": ids, "rotation": f }));
        }
    });
    let block = d.block(&i.block);
    let annotative = block.is_some_and(|b| b.annotative);
    prop_row(ui, "Annotative", |ui| read_only(ui, if annotative { "Yes" } else { "No" }));
    let (block_unit, block_inches) = unit(block.map_or(0, |b| b.units));
    let (_, drawing_inches) = unit(u8::try_from(d.header.i64("INSUNITS", 1)).unwrap_or(0));
    prop_row(ui, "Block Unit", |ui| read_only(ui, block_unit));
    let factor = block_inches.zip(drawing_inches).map_or(1.0, |(b, dr)| b / dr);
    prop_row(ui, "Unit factor", |ui| read_only(ui, &len(factor)));
    out
}

/// A hatch's area: its outer loops' less its islands'.
fn hatch_area(h: &Hatch) -> f64 {
    let area = h
        .loops
        .iter()
        .map(|l| {
            let a = cadcraft_geom::Polyline { vertices: l.vertices.clone(), closed: true }.area().abs();
            if l.outer { a } else { -a }
        })
        .sum::<f64>();
    let outer_only: f64 = h.loops.iter().filter(|l| l.outer).map(|l| cadcraft_geom::Polyline { vertices: l.vertices.clone(), closed: true }.area().abs()).sum();
    // Loops read from a file may not say which is outer: then the largest is, the others islands.
    if h.loops.iter().any(|l| l.outer) {
        area.max(0.0).min(outer_only)
    } else {
        let areas: Vec<f64> = h.loops.iter().map(|l| cadcraft_geom::Polyline { vertices: l.vertices.clone(), closed: true }.area().abs()).collect();
        let max = areas.iter().copied().fold(0.0, f64::max);
        (2.0 * max - areas.iter().sum::<f64>()).max(0.0)
    }
}

/// One hatch's Pattern rows (Type, Pattern name, Annotative, Angle, Scale, Origin X and Y,
/// Spacing, Double, Associative, Island detection style, Background color) and Geometry rows
/// (Elevation, Area, Cumulative Area); the `properties.set` parameters of an edit.
pub(super) fn hatch(ui: &mut egui::Ui, d: &Drawing, h: &Hatch, r: &Rows<'_>, bad: &mut Option<String>) -> Option<Value> {
    let ids = r.ids;
    let len = r.len;
    let mut out = None;
    let kind = if h.solid || h.gradient.is_some() {
        if h.gradient.is_some() { "Gradient" } else { "Predefined" }
    } else if h.pattern.eq_ignore_ascii_case("_USER") {
        "User defined"
    } else {
        "Predefined"
    };
    prop_row(ui, "Type", |ui| read_only(ui, kind));
    prop_row(ui, "Pattern name", |ui| {
        ui.menu_button(h.pattern.clone(), |ui| {
            if let Some(name) = super::patterns::menu(ui, &h.pattern, d) {
                out = Some(json!({ "handles": ids, "pattern": name }));
                ui.close();
            }
        });
    });
    prop_row(ui, "Annotative", |ui| read_only(ui, "No"));
    let num = |ui: &mut egui::Ui, out: &mut Option<Value>, bad: &mut Option<String>, label: &str, key: &str, shown: String, make: &dyn Fn(f64) -> Value| {
        prop_row(ui, label, |ui| {
            if let Some(f) = number(edit_field(ui, ui.scope_id().with(("hatch", key, ids)), shown), bad) {
                *out = Some(make(f));
            }
        });
    };
    let angle = cadcraft_engine::units::format_angle(h.angle, 0, d.header.i64("AUPREC", 0));
    num(ui, &mut out, bad, "Angle", "angle", angle, &|f| json!({ "handles": ids, "angle": f }));
    num(ui, &mut out, bad, "Scale", "scale", format!("{:.4}", h.scale), &|f| json!({ "handles": ids, "scale": f }));
    let o = h.origin;
    num(ui, &mut out, bad, "Origin X", "ox", len(o.x), &|f| json!({ "handles": ids, "origin": [f, o.y] }));
    num(ui, &mut out, bad, "Origin Y", "oy", len(o.y), &|f| json!({ "handles": ids, "origin": [o.x, f] }));
    // Spacing and Double are a user-defined pattern's; greyed for the others, as AutoCAD shows them.
    let spacing = h.pattern_lines.first().map_or(1.0, |l| l.delta.1.abs());
    prop_row(ui, "Spacing", |ui| read_only(ui, &len(spacing)));
    prop_row(ui, "Double", |ui| read_only(ui, "No"));
    let yes_no = |b: bool| crate::i18n::t(if b { "Yes" } else { "No" }).to_string();
    prop_row(ui, "Associative", |ui| {
        if let Some(n) = pick_menu(ui, &yes_no(h.associative), [yes_no(true), yes_no(false)]) {
            out = Some(json!({ "handles": ids, "associative": n == yes_no(true) }));
        }
    });
    let styles = ["Normal", "Outer", "Ignore"];
    let style = styles.get(usize::from(h.style)).copied().unwrap_or("Normal");
    prop_row(ui, "Island detection style", |ui| {
        if let Some(n) = pick_menu(ui, crate::i18n::t(style), styles.map(|s| crate::i18n::t(s).to_string())) {
            let picked = styles.iter().find(|s| crate::i18n::t(s) == n).copied().unwrap_or("Normal");
            out = Some(json!({ "handles": ids, "islandStyle": picked }));
        }
    });
    prop_row(ui, "Background color", |ui| {
        let current = h.background.map_or_else(|| crate::i18n::t("None").to_string(), |c| crate::i18n::t(&c.name()).to_string());
        let names = ["None", "Red", "Yellow", "Green", "Cyan", "Blue", "Magenta", "White"];
        if let Some(n) = pick_menu(ui, &current, names.map(|s| crate::i18n::t(s).to_string())) {
            let picked = names.iter().find(|s| crate::i18n::t(s) == n).copied().unwrap_or("None");
            out = Some(json!({ "handles": ids, "background": picked }));
        }
    });
    (r.group)(ui, "Geometry");
    prop_row(ui, "Elevation", |ui| read_only(ui, &len(h.elevation)));
    let area = hatch_area(h);
    prop_row(ui, "Area", |ui| read_only(ui, &format!("{area:.4}")));
    prop_row(ui, "Cumulative Area", |ui| read_only(ui, &format!("{area:.4}")));
    out
}
