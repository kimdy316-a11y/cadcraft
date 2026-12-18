//! The Properties rows of selected multileaders, grouped as drafters know them (Misc, Leaders,
//! Text): what CADCraft keeps for a multileader is editable; what comes from its style shows
//! read-only.

use cadcraft_doc::{Drawing, MLeader};
use serde_json::{Value, json};

use super::{edit_field, number, pick_menu, prop_row, read_only};

/// What the rows need from the panel.
pub(super) struct Rows<'a> {
    pub ids: &'a [String],
    pub len: &'a dyn Fn(f64) -> String,
    pub group: &'a dyn Fn(&mut egui::Ui, &str),
}

fn yes_no(b: bool) -> &'static str {
    if b { "Yes" } else { "No" }
}

/// A number row: shown as `shown`, typed back as `key`.
fn num(ui: &mut egui::Ui, r: &Rows<'_>, label: &str, key: &str, shown: String, bad: &mut Option<String>, out: &mut Option<Value>) {
    prop_row(ui, label, |ui| {
        if let Some(v) = number(edit_field(ui, ui.scope_id().with(("ml", key, r.ids)), shown), bad) {
            *out = Some(json!({ "handles": r.ids, key: v }));
        }
    });
}

/// A choice row: `current` among `items`, set as `key`.
fn choice(ui: &mut egui::Ui, r: &Rows<'_>, label: &str, key: &str, current: &str, items: &[&str], out: &mut Option<Value>) {
    prop_row(ui, label, |ui| {
        if let Some(v) = pick_menu(ui, current, items.iter().map(|s| (*s).to_string())) {
            *out = Some(json!({ "handles": r.ids, key: v }));
        }
    });
}

/// Draw the rows of multileader `m`; the `properties.set` parameters of an edit.
pub(super) fn rows(ui: &mut egui::Ui, d: &Drawing, m: &MLeader, r: &Rows<'_>, bad: &mut Option<String>) -> Option<Value> {
    let mut out = None;
    let style = d.mleader_styles.iter().find(|s| s.name.eq_ignore_ascii_case(&m.style)).cloned().unwrap_or_default();
    (r.group)(ui, "Misc");
    prop_row(ui, "Overall scale", |ui| read_only(ui, "1"));
    let styles: Vec<&str> = d.mleader_styles.iter().map(|s| s.name.as_str()).collect();
    choice(ui, r, "Multileader style", "mleaderStyle", &m.style, &styles, &mut out);
    (r.group)(ui, "Leaders");
    let kind = if m.leaders.is_empty() {
        "None"
    } else if m.spline {
        "Spline"
    } else {
        "Straight"
    };
    if m.leaders.is_empty() {
        prop_row(ui, "Leader type", |ui| read_only(ui, kind));
    } else {
        choice(ui, r, "Leader type", "leaderType", kind, &["Straight", "Spline"], &mut out);
    }
    for (label, value) in [("Leader color", "ByBlock"), ("Leader linetype", "ByBlock"), ("Leader lineweight", "ByBlock"), ("Arrowhead", "Closed filled")] {
        prop_row(ui, label, |ui| read_only(ui, value));
    }
    num(ui, r, "Arrowhead size", "arrowSize", (r.len)(m.arrow_size), bad, &mut out);
    choice(ui, r, "Horizontal landing", "horizontalLanding", yes_no(m.dogleg > 0.0), &["Yes", "No"], &mut out);
    if let Some(Value::Object(o)) = &mut out
        && let Some(v) = o.get("horizontalLanding").and_then(Value::as_str).map(|v| v == "Yes")
    {
        o.insert("horizontalLanding".into(), json!(v));
    }
    num(ui, r, "Landing distance", "landingDistance", (r.len)(m.dogleg), bad, &mut out);
    prop_row(ui, "Leader extension", |ui| read_only(ui, "No"));
    let Some(t) = &m.text else { return out };
    (r.group)(ui, "Text");
    prop_row(ui, "Contents", |ui| {
        if let Some(s) = edit_field(ui, ui.scope_id().with(("mltxt", r.ids)), t.contents.clone()) {
            out = Some(json!({ "handles": r.ids, "text": s }));
        }
    });
    let text_styles: Vec<&str> = d.text_styles.iter().map(|s| s.name.as_str()).collect();
    choice(ui, r, "Text style", "textStyle", &t.style, &text_styles, &mut out);
    let justify = ["Left", "Center", "Right"][usize::from((t.attach.clamp(1, 9) - 1) % 3)];
    choice(ui, r, "Justify", "justify", justify, &["Left", "Center", "Right"], &mut out);
    prop_row(ui, "Direction", |ui| read_only(ui, "By style"));
    num(ui, r, "Width", "textWidth", (r.len)(t.width), bad, &mut out);
    num(ui, r, "Height", "height", (r.len)(t.height), bad, &mut out);
    num(ui, r, "Rotation", "textRotation", format!("{}", (t.rotation.to_degrees() * 1e6).round() / 1e6), bad, &mut out);
    num(ui, r, "Line space factor", "lineSpaceFactor", format!("{}", t.line_spacing), bad, &mut out);
    // The distance from one line's base to the next: 5/3 of the text height at factor 1.
    prop_row(ui, "Line space distance", |ui| read_only(ui, &(r.len)(t.height * t.line_spacing * 5.0 / 3.0)));
    choice(ui, r, "Line space style", "lineSpaceStyle", if t.line_spacing_exact { "Exactly" } else { "At least" }, &["At least", "Exactly"], &mut out);
    choice(ui, r, "Background mask", "backgroundMask", yes_no(t.background.is_some()), &["Yes", "No"], &mut out);
    if let Some(Value::Object(o)) = &mut out
        && let Some(v) = o.get("backgroundMask").and_then(Value::as_str).map(|v| v == "Yes")
    {
        o.insert("backgroundMask".into(), json!(v));
    }
    for (label, value) in [("Attachment type", "Horizontal"), ("Left attachment", "Middle of top line"), ("Right attachment", "Middle of top line")] {
        prop_row(ui, label, |ui| read_only(ui, value));
    }
    prop_row(ui, "Landing gap", |ui| read_only(ui, &(r.len)(style.landing_gap)));
    prop_row(ui, "Text frame", |ui| read_only(ui, "No"));
    out
}
