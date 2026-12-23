//! The Properties rows of one selected viewport: its place and size on the sheet, display,
//! lock and scale, changed through `viewport.set`.

use cadcraft_doc::Viewport;
use serde_json::{Value, json};

use super::{edit_field, number, pick_menu, prop_row, read_only};

/// What a viewport's rows need from the panel.
pub(super) struct Rows<'a> {
    pub handle: String,
    pub len: &'a dyn Fn(f64) -> String,
    pub metric: bool,
    pub group: &'a dyn Fn(&mut egui::Ui, &str),
}

const YES_NO: [&str; 2] = ["Yes", "No"];

fn yes_no(b: bool) -> &'static str {
    if b { "Yes" } else { "No" }
}

/// Draw the Geometry and Misc rows of `v`; returns the `viewport.set` parameters of an edit.
pub(super) fn rows(ui: &mut egui::Ui, v: &Viewport, r: &Rows<'_>, bad: &mut Option<String>) -> Option<Value> {
    let mut out: Option<Value> = None;
    let h = &r.handle;
    let field =
        |ui: &mut egui::Ui, out: &mut Option<Value>, bad: &mut Option<String>, label: &str, key: &str, shown: String, make: &dyn Fn(f64) -> Value| {
            prop_row(ui, label, |ui| {
                if let Some(f) = number(edit_field(ui, ui.scope_id().with(("vp", key, h)), shown), bad) {
                    *out = Some(make(f));
                }
            });
        };
    let (cx, cy) = (v.center.x, v.center.y);
    field(ui, &mut out, bad, "Center X", "cx", (r.len)(cx), &|f| json!({ "handle": h, "paperCenter": [f, cy] }));
    field(ui, &mut out, bad, "Center Y", "cy", (r.len)(cy), &|f| json!({ "handle": h, "paperCenter": [cx, f] }));
    prop_row(ui, "Center Z", |ui| read_only(ui, &(r.len)(v.center.z)));
    field(ui, &mut out, bad, "Height", "h", (r.len)(v.height), &|f| json!({ "handle": h, "height": f }));
    field(ui, &mut out, bad, "Width", "w", (r.len)(v.width), &|f| json!({ "handle": h, "width": f }));
    (r.group)(ui, "Misc");
    prop_row(ui, "On", |ui| {
        if let Some(c) = pick_menu(ui, yes_no(v.on), YES_NO.map(String::from)) {
            out = Some(json!({ "handle": h, "on": c == "Yes" }));
        }
    });
    prop_row(ui, "Clipped", |ui| read_only(ui, yes_no(v.clip.is_some())));
    prop_row(ui, "Display locked", |ui| {
        if let Some(c) = pick_menu(ui, yes_no(v.locked), YES_NO.map(String::from)) {
            out = Some(json!({ "handle": h, "locked": c == "Yes" }));
        }
    });
    let scale = crate::vpscale::scale_of(v);
    let standard = crate::vpscale::standard(scale, r.metric).unwrap_or("Custom");
    // The annotation scale shown through the viewport: its scale as a ratio (AutoCAD's 1:1 default).
    let annotation = if standard == "Custom" { "1:1" } else { standard };
    prop_row(ui, "Annotation scale", |ui| read_only(ui, annotation));
    prop_row(ui, "Standard scale", |ui| {
        let names = crate::vpscale::scales(r.metric).into_iter().map(|(n, _)| n.to_string());
        if !v.locked
            && let Some(n) = pick_menu(ui, standard, names)
            && let Some(s) = crate::vpscale::scales(r.metric).into_iter().find(|(m, _)| *m == n).map(|(_, s)| s)
        {
            out = Some(json!({ "handle": h, "scale": s }));
        } else if v.locked {
            read_only(ui, standard);
        }
    });
    // Typed as a number or as a ratio such as 1:45; `viewport.set` reads either and refuses others.
    prop_row(ui, "Custom scale", |ui| {
        if v.locked {
            read_only(ui, &crate::vpscale::decimal(scale));
        } else if let Some(t) = edit_field(ui, ui.scope_id().with(("vp", "scale", h)), crate::vpscale::decimal(scale)) {
            out = Some(json!({ "handle": h, "scale": t.trim() }));
        }
    });
    prop_row(ui, "UCS per viewport", |ui| read_only(ui, yes_no(v.ucs_per_viewport)));
    prop_row(ui, "Layer property overrides", |ui| read_only(ui, yes_no(!v.layer_colors.is_empty() || !v.frozen_layers.is_empty())));
    prop_row(ui, "Shade plot", |ui| read_only(ui, "As Displayed"));
    prop_row(ui, "Linked to Sheet View", |ui| read_only(ui, "No"));
    out
}
