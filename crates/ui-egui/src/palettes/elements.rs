//! The Properties palette for a parameter or action picked in the Block Editor, as AutoCAD's
//! shows them: a parameter's property labels (renamed in place), description, geometry and
//! number of grips; an action's name (renamed in place), type, the parameter it follows, its
//! objects and a stretch's frame.

use cadcraft_engine::doc::dynblock::{ActionKind, ParameterKind, dynamic_block};
use serde_json::{Value, json};

use super::{edit_field, prop_row, value_box};
use crate::CadApp;

/// What the Properties header names when one parameter or action is picked in the Block Editor
/// ("Linear Parameter", "Stretch Action"), as AutoCAD's selection box does.
pub(super) fn title(app: &CadApp) -> Option<String> {
    let picked = app.session.picked_elements();
    let [node] = picked[..] else { return None };
    let st = app.session.state().ok()?;
    let be = st.block_edit.as_ref()?;
    let m = dynamic_block(&st.doc, &be.name)?;
    if let Some(p) = m.parameters.iter().find(|p| p.node == node) {
        return Some(crate::i18n::t(&format!("{} Parameter", p.element.trim_end_matches(char::is_numeric))).to_string());
    }
    m.actions.iter().find(|a| a.node == node).map(|a| format!("{} ({})", a.name, crate::i18n::t("Action")))
}

/// Show the one parameter or action picked in the Block Editor (nothing else selected); whether
/// there was one.
pub(super) fn show(app: &mut CadApp, ui: &mut egui::Ui) -> bool {
    if !app.session.selection().is_empty() {
        return false;
    }
    let picked = app.session.picked_elements();
    let [node] = picked[..] else { return false };
    ui.add_space(4.0);
    let Ok(st) = app.session.state() else { return false };
    let Some(be) = &st.block_edit else { return false };
    let Some(m) = dynamic_block(&st.doc, &be.name) else { return false };
    let base = be.base();
    let len = |v: f64| format!("{v:.4}");
    let mut run: Option<(&'static str, Value)> = None;
    let read = |ui: &mut egui::Ui, label: &str, text: &str| {
        prop_row(ui, label, |ui| {
            value_box(ui, text, false, false).on_hover_text(crate::tl!("Read-only"));
        });
    };
    if let Some(p) = m.parameters.iter().find(|p| p.node == node) {
        read(ui, "Type", crate::i18n::t(&format!("{} Parameter", p.element.trim_end_matches(char::is_numeric))));
        // Its property labels, renamed in place (BPARAMETERRENAME).
        let names: Vec<(&str, usize, String)> = match &p.kind {
            ParameterKind::Polar { label, angle_label, .. } => vec![("Distance Name", 0, label.clone()), ("Angle Name", 1, angle_label.clone())],
            ParameterKind::Xy { x_label, y_label, .. } => vec![("Horizontal Name", 0, x_label.clone()), ("Vertical Name", 1, y_label.clone())],
            other => other.label().map(|l| vec![("Label", 0, l.to_string())]).unwrap_or_default(),
        };
        for (row, which, value) in names {
            prop_row(ui, row, |ui| {
                if let Some(text) = edit_field(ui, ui.scope_id().with(("element_label", node, which)), value) {
                    run = Some(("bparameterrename", json!({ "parameter": node, "which": which, "name": text.trim() })));
                }
            });
        }
        let description = match &p.kind {
            ParameterKind::Linear { description, .. }
            | ParameterKind::Point { description, .. }
            | ParameterKind::Rotation { description, .. }
            | ParameterKind::Flip { description, .. }
            | ParameterKind::Polar { description, .. }
            | ParameterKind::Lookup { description, .. } => Some(description.clone()),
            _ => None,
        };
        if let Some(d) = description {
            read(ui, "Description", &d);
        }
        // Its geometry, in the editor's coordinates.
        match &p.kind {
            ParameterKind::Linear { base: b, end: e, .. }
            | ParameterKind::Polar { base: b, end: e, .. }
            | ParameterKind::Xy { base: b, end: e, .. }
            | ParameterKind::Rotation { base: b, end: e, .. }
            | ParameterKind::Flip { base: b, end: e, .. }
            | ParameterKind::Alignment { base: b, end: e, .. } => {
                let (b, e) = (b.xy() - base, e.xy() - base);
                read(ui, "Start X", &len(b.x));
                read(ui, "Start Y", &len(b.y));
                read(ui, "End X", &len(e.x));
                read(ui, "End Y", &len(e.y));
                read(ui, "Distance", &len((e - b).len()));
                read(ui, "Angle", &format!("{:.2}°", (e - b).angle().to_degrees().rem_euclid(360.0)));
            }
            ParameterKind::Point { at, .. }
            | ParameterKind::Visibility { at, .. }
            | ParameterKind::Lookup { at, .. }
            | ParameterKind::BasePoint { at } => {
                read(ui, "Position X", &len(at.x - base.x));
                read(ui, "Position Y", &len(at.y - base.y));
            }
            ParameterKind::Other { .. } => {}
        }
        // Its value set (AutoCAD's Value Set: Dist type None, Increment or List).
        let values = match &p.kind {
            ParameterKind::Linear { values, .. } | ParameterKind::Polar { values, .. } => Some((values.clone(), false)),
            ParameterKind::Rotation { values, .. } => Some((values.clone(), true)),
            _ => None,
        };
        if let Some((set, angle)) = values {
            value_set_rows(ui, node, &set, angle, &mut run);
        }
        read(ui, "Number of Grips", &p.grips.iter().filter(|g| **g != 0).count().to_string());
        read(ui, "Show Properties", crate::i18n::t(if p.show_properties { "Yes" } else { "No" }));
    } else if let Some(a) = m.actions.iter().find(|a| a.node == node) {
        prop_row(ui, "Action Name", |ui| {
            if let Some(text) = edit_field(ui, ui.scope_id().with(("element_name", node)), a.name.clone()) {
                run = Some(("bactionrename", json!({ "action": node, "name": text.trim() })));
            }
        });
        let kind = match &a.kind {
            ActionKind::Move { .. } => "Move",
            ActionKind::Stretch { .. } => "Stretch",
            ActionKind::PolarStretch { .. } => "Polar Stretch",
            ActionKind::Scale { .. } => "Scale",
            ActionKind::Rotate { .. } => "Rotate",
            ActionKind::Flip => "Flip",
            ActionKind::Array { .. } => "Array",
            ActionKind::Lookup { .. } => "Lookup",
            ActionKind::Other { .. } => "Other",
        };
        read(ui, "Action Type", crate::i18n::t(kind));
        let followed = a.connections.first().and_then(|c| m.parameters.iter().find(|p| p.node == c.0)).map(|p| p.kind.labels().join(", "));
        if let Some(f) = followed {
            read(ui, "Parameter", &f);
        }
        read(ui, "Objects", &a.selection.len().to_string());
        if let ActionKind::Stretch { frame, .. } | ActionKind::PolarStretch { frame, .. } = &a.kind {
            let corners: Vec<String> = frame.iter().map(|q| format!("({}, {})", len(q.x - base.x), len(q.y - base.y))).collect();
            read(ui, "Frame", &corners.join(" "));
        }
        if let ActionKind::Move { multiplier, angle_offset } | ActionKind::PolarStretch { multiplier, angle_offset, .. } = &a.kind {
            read(ui, "Distance Multiplier", &format!("{multiplier:.4}"));
            read(ui, "Angle Offset", &format!("{:.2}°", angle_offset.to_degrees()));
        }
    } else {
        return false;
    }
    if let Some((cmd, p)) = run
        && let Err(e) = app.run(cmd, p)
    {
        app.session.echo(e);
    }
    true
}

/// The Value Set rows of parameter `node`: its type, and its increment, minimum and maximum or
/// its list (a rotation parameter's in degrees); a change runs BPARAMETERVALUES.
fn value_set_rows(
    ui: &mut egui::Ui,
    node: i32,
    set: &cadcraft_engine::doc::dynblock::ValueSet,
    angle: bool,
    run: &mut Option<(&'static str, Value)>,
) {
    let shown = |v: f64| if angle { v.to_degrees() } else { v };
    let num = |v: f64| format!("{:.4}", shown(v)).trim_end_matches('0').trim_end_matches('.').to_string();
    let kind = if set.is_list() {
        "List"
    } else if set.has_increment() {
        "Increment"
    } else {
        "None"
    };
    let (type_row, inc_row, min_row, max_row, list_row) = if angle {
        ("Ang Type", "Ang Increment", "Ang Minimum", "Ang Maximum", "Ang Value List")
    } else {
        ("Dist Type", "Dist Increment", "Dist Minimum", "Dist Maximum", "Dist Value List")
    };
    let values = |inc: Option<f64>, min: Option<f64>, max: Option<f64>| {
        let mut p = json!({ "parameter": node, "type": "increment", "increment": inc.unwrap_or(1.0) });
        if let Some(v) = min {
            p["minimum"] = json!(v);
        }
        if let Some(v) = max {
            p["maximum"] = json!(v);
        }
        p
    };
    let current = (
        set.has_increment().then_some(shown(set.increment)),
        set.has_minimum().then_some(shown(set.minimum)),
        set.has_maximum().then_some(shown(set.maximum)),
    );
    prop_row(ui, type_row, |ui| {
        ui.menu_button(crate::i18n::t(kind), |ui| {
            for k in ["None", "Increment", "List"] {
                if ui.button(crate::i18n::t(k)).clicked() {
                    *run = Some(match k {
                        "Increment" => ("bparametervalues", values(current.0.or(Some(1.0)), current.1, current.2)),
                        "List" => {
                            ("bparametervalues", json!({ "parameter": node, "type": "list", "list": [shown(set.maximum.max(set.minimum)).max(1.0)] }))
                        }
                        _ => ("bparametervalues", json!({ "parameter": node, "type": "none" })),
                    });
                    ui.close();
                }
            }
        });
    });
    let parse = |t: &str| t.trim().parse::<f64>().ok().filter(|v| v.is_finite());
    if set.has_increment() && !set.is_list() {
        for (row, which) in [(inc_row, 0), (min_row, 1), (max_row, 2)] {
            let now = [current.0, current.1, current.2][which];
            prop_row(ui, row, |ui| {
                let text = now.map(|v| num(if angle { v.to_radians() } else { v })).unwrap_or_default();
                if let Some(t) = edit_field(ui, ui.scope_id().with(("value_set", node, which)), text) {
                    let mut v = [current.0, current.1, current.2];
                    v[which] = parse(&t);
                    *run = Some(("bparametervalues", values(v[0], v[1], v[2])));
                }
            });
        }
    }
    if set.is_list() {
        prop_row(ui, list_row, |ui| {
            let text = set.list.iter().map(|v| num(*v)).collect::<Vec<_>>().join(", ");
            if let Some(t) = edit_field(ui, ui.scope_id().with(("value_list", node)), text) {
                let list: Vec<f64> = t.split([',', ' ', ';']).filter_map(parse).collect();
                *run = Some(("bparametervalues", json!({ "parameter": node, "type": "list", "list": list })));
            }
        });
    }
}
