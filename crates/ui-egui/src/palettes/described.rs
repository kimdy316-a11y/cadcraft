//! The Properties palette rows the engine describes (`properties.describe`): text, mtext,
//! dimensions and layout viewports, for one object or many of the same type, with *VARIES*, values in the drawing's
//! units, and dimension variables the dimension overrides.

use std::hash::{Hash, Hasher};
use std::sync::Arc;

use cadcraft_engine::doc::{Drawing, EntityKind, Handle};
use cadcraft_engine::properties::{Description, Kind, Row, VARIES};
use cadcraft_engine::units::AngleSettings;
use egui::Sense;
use serde_json::{Value, json};

use super::visual_rows::{self, Sample};
use super::{edit_field, number, read_only_value_box, value_box};
use crate::CadApp;
use crate::theme::Tokens;

/// What the engine says the palette shows for `sel`, worked out again only when the drawing,
/// its revision, the selection or, for viewports, their layout's objects change (dimension rows
/// draw each dimension to measure it).
pub(super) fn described(ui: &egui::Ui, app: &CadApp, sel: &[Handle]) -> Option<Arc<Description>> {
    let st = app.session.state().ok()?;
    let mut hasher = std::hash::DefaultHasher::new();
    // Zooming inside an unlocked viewport changes its scale without a new revision, but not
    // without a new token for the layout's objects. Only a selection of viewports shows a scale
    // (so its first object is one); any other is not described again for each step of a zoom.
    let viewport = sel.first().is_some_and(|h| matches!(st.doc.entity(*h).map(|e| &e.kind), Some(EntityKind::Viewport(_))));
    let objects = st.doc.space(&st.space).filter(|_| viewport).map(cadcraft_engine::doc::EntityStore::content_token);
    (st.uid, st.revision, sel, objects).hash(&mut hasher);
    let key = hasher.finish();
    let id = egui::Id::unique("properties-describe");
    if let Some((k, d)) = ui.data(|m| m.get_temp::<(u64, Arc<Description>)>(id))
        && k == key
    {
        return Some(d);
    }
    let d = Arc::new(cadcraft_engine::properties::describe(&st.doc, sel, None));
    ui.data_mut(|m| m.insert_temp(id, (key, d.clone())));
    Some(d)
}

/// A group header, as the palette draws General and Geometry.
fn group(ui: &mut egui::Ui, title: &str) {
    super::grid::group(ui, title);
}

/// An edit the palette makes: the `properties.set` call and the row it came from.
pub(super) struct Edit {
    pub params: Value,
    pub label: &'static str,
}

/// The described groups after General (the palette draws General itself). Returns false when
/// the description has none, so the palette draws its own rows for the object.
pub(super) fn groups(ui: &mut egui::Ui, d: &Drawing, desc: &Description, ids: &[String], edit: &mut Option<Edit>, bad: &mut Option<String>) -> bool {
    let typed: Vec<_> = desc.groups.iter().filter(|g| g.name != "General").collect();
    if typed.is_empty() {
        return false;
    }
    let angles = AngleSettings::from_header(&d.header);
    // A fixed-height text style names itself in the dimension's Text style row.
    let text_style = typed.iter().flat_map(|g| &g.rows).find(|r| r.key == "textStyle" && !r.varies).map(|r| r.display.clone());
    let rows = Rows { d, ids, angles: &angles, text_style: text_style.as_deref() };
    for g in typed {
        group(ui, g.name);
        for row in &g.rows {
            // The row's label names its input fields for screen readers.
            ui.name_inputs(crate::i18n::t(row.label).to_string(), |ui| described_row(ui, &rows, row, edit, bad));
        }
    }
    true
}

/// The value as the row shows it: *VARIES* and choice labels in the interface language, the
/// drawing's own names and the objects' text as they are.
fn shown(row: &Row) -> String {
    if row.varies {
        return crate::i18n::t(VARIES).to_string();
    }
    match row.kind {
        Kind::Bool | Kind::Choice | Kind::Color => crate::i18n::t(&row.display).to_string(),
        Kind::Mask => crate::i18n::t(if row.value["on"].as_bool() == Some(true) { "Yes" } else { "No" }).to_string(),
        Kind::Linetype if row.display == "ByBlock" => crate::i18n::t("ByBlock").to_string(),
        _ => row.display.clone(),
    }
}

/// Why a row can't be edited (or what decides its value), in the interface language.
fn note(row: &Row, text_style: Option<&str>) -> Option<String> {
    row.note.as_ref()?;
    Some(match (row.key, row.editable, text_style) {
        ("textHeight", false, Some(style)) => crate::tf!(
            "Set by text style \"{style}\", which has a fixed height. Give the style a height of 0 to use the dimension text height.",
            style = style
        )
        .to_string(),
        ("textHeight", _, _) => crate::tl!("Some of these dimensions take their text height from a fixed-height text style.").to_string(),
        _ => crate::i18n::t(row.note.as_deref().unwrap_or_default()).to_string(),
    })
}

/// What every described row is drawn with: the drawing, the selected objects' handles, how the
/// drawing measures angles, and the dimension text style when the objects share one.
#[derive(Clone, Copy)]
struct Rows<'a> {
    d: &'a Drawing,
    ids: &'a [String],
    angles: &'a AngleSettings,
    text_style: Option<&'a str>,
}

/// How a Yes/No row reads as drafters know it: the dimension and extension lines shown On or Off
/// (the stored value hides them), a fixed extension length On or Off. The label and whether On
/// is the stored false.
fn on_off(key: &str) -> Option<(&'static str, bool)> {
    Some(match key {
        "suppressDim1" => ("Dim line 1", true),
        "suppressDim2" => ("Dim line 2", true),
        "suppressExt1" => ("Ext line 1", true),
        "suppressExt2" => ("Ext line 2", true),
        "fixedExt" => ("Ext line fixed", false),
        _ => return None,
    })
}

/// The samples a row's drop-down shows, if any: arrowheads by shape, lineweights by weight,
/// linetypes by pattern.
fn sample_of(row: &Row) -> Option<Sample> {
    match row.kind {
        Kind::Linetype => Some(Sample::Linetype),
        Kind::Choice if matches!(row.key, "arrowBlock1" | "arrowBlock2" | "arrowBlock" | "leaderArrowBlock") => Some(Sample::Arrow),
        Kind::Choice if row.key.ends_with("ineweight") => Some(Sample::Lineweight),
        _ => None,
    }
}

/// A linetype's dash lengths in the drawing (Continuous and ByBlock: none).
fn pattern(d: &Drawing, name: &str) -> Option<Vec<f64>> {
    d.linetype(name).map(|l| l.pattern.iter().map(|e| e.length).collect())
}

/// A sampled drop-down for `row`; the value picked.
fn sampled(ui: &mut egui::Ui, d: &Drawing, row: &Row, sample: Sample, shown: &str, id: egui::Id) -> Option<Value> {
    if sample == Sample::Linetype {
        let names = std::iter::once("ByBlock".to_string())
            .chain(d.linetypes.iter().map(|l| l.name.clone()).filter(|n| !n.eq_ignore_ascii_case("ByLayer") && !n.eq_ignore_ascii_case("ByBlock")));
        let items: Vec<(Value, String, Option<Vec<f64>>)> =
            names.map(|n| (json!(n), if n == "ByBlock" { crate::i18n::t("ByBlock").to_string() } else { n.clone() }, pattern(d, &n))).collect();
        let cur = pattern(d, row.value.as_str().unwrap_or(""));
        return visual_rows::choice(ui, id, sample, (&row.value, shown), &items, cur.as_deref());
    }
    let items: Vec<(Value, String, Option<Vec<f64>>)> =
        row.options.iter().map(|o| (o.value.clone(), crate::i18n::t(&o.label).to_string(), None)).collect();
    visual_rows::choice(ui, id, sample, (&row.value, shown), &items, None)
}

fn described_row(ui: &mut egui::Ui, rows: &Rows<'_>, row: &Row, edit: &mut Option<Edit>, bad: &mut Option<String>) {
    let Rows { d, ids, angles, text_style } = *rows;
    let t = Tokens::get();
    let key = row.key;
    let mut picked: Option<Value> = None;
    // The label: in the accent color where a dimension overrides its style, with a menu that
    // goes back to the style's value.
    let color = if row.overridden { t.accent } else { t.text };
    let label = on_off(key).map_or(row.label, |(l, _)| l);
    let sense = if row.overridden { Sense::click() } else { Sense::hover() };
    let resp = super::grid::row(ui, crate::i18n::t(label), color, sense, |ui| {
        let shown = shown(row);
        if !row.editable {
            let tip = note(row, text_style).unwrap_or_else(|| crate::tl!("Read-only").to_string());
            read_only_value_box(ui, &shown, &format!("{label}: {shown}")).on_hover_text(tip);
            return;
        }
        let id = ui.scope_id().with(("described", key, ids));
        if let Some(sample) = sample_of(row) {
            picked = sampled(ui, d, row, sample, &shown, id);
            return;
        }
        match row.kind {
            Kind::Text | Kind::Contents => picked = edit_field(ui, id, shown).map(Value::String),
            // A scale is typed as a ratio (`1:50`) or a number; text that is neither is reported.
            Kind::Scale => {
                if let Some(typed) = edit_field(ui, id, shown) {
                    match cadcraft_engine::properties::parse_scale(&typed) {
                        Some(v) => picked = Some(json!(v)),
                        None => *bad = Some(typed),
                    }
                }
            }
            Kind::Number | Kind::Distance => picked = number(edit_field(ui, id, shown), bad).map(|v| json!(v)),
            Kind::Angle | Kind::Direction => {
                if let Some(typed) = edit_field(ui, id, shown) {
                    // A direction is typed as the drawing measures directions (from ANGBASE in the
                    // ANGDIR sense; bearings and `<<` overrides absolute); properties.set takes it
                    // from +X counterclockwise.
                    let parsed = if row.kind == Kind::Direction {
                        angles.direction(&typed).map(|a| a.rem_euclid(std::f64::consts::TAU))
                    } else {
                        angles.amount(&typed)
                    };
                    match parsed {
                        Some(a) => picked = Some(json!(a.to_degrees())),
                        None => *bad = Some(typed),
                    }
                }
            }
            Kind::Bool => {
                // Yes/No, or On/Off where the row names a line that is shown or not.
                let items: Vec<(Value, String, Option<Vec<f64>>)> = match on_off(key) {
                    Some((_, inverted)) => {
                        vec![(json!(!inverted), crate::i18n::t("On").to_string(), None), (json!(inverted), crate::i18n::t("Off").to_string(), None)]
                    }
                    None => vec![(json!(true), crate::i18n::t("Yes").to_string(), None), (json!(false), crate::i18n::t("No").to_string(), None)],
                };
                let face = if row.varies {
                    shown.clone()
                } else {
                    items.iter().find(|(v, ..)| *v == row.value).map_or(shown.clone(), |(_, l, _)| l.clone())
                };
                picked = visual_rows::choice(ui, id, Sample::Plain, (&row.value, &face), &items, None);
            }
            Kind::Choice | Kind::TextStyle | Kind::DimStyle => {
                // Choice labels are ours to translate; style names are the drawing's.
                let translate = row.kind == Kind::Choice;
                let items: Vec<(Value, String, Option<Vec<f64>>)> = row
                    .options
                    .iter()
                    .map(|o| (o.value.clone(), if translate { crate::i18n::t(&o.label).to_string() } else { o.label.clone() }, None))
                    .collect();
                picked = visual_rows::choice(ui, id, Sample::Plain, (&row.value, &shown), &items, None);
            }
            Kind::Color => {
                // A swatch and the colour's name; the list is the standard colours and the full
                // colour picker.
                let cur = cadcraft_color::Color::parse(&row.display).unwrap_or(cadcraft_color::Color::ByBlock);
                let w = ui.available_width() - 10.0;
                if let Some(c) = crate::layers::color_button(ui, id, cur, true, w) {
                    picked = Some(match c {
                        cadcraft_color::Color::ByBlock => json!(0),
                        cadcraft_color::Color::ByLayer => json!(256),
                        cadcraft_color::Color::Index(i) => json!(i),
                        other => serde_json::to_value(other).unwrap_or(Value::Null),
                    });
                }
            }
            // Yes or No, and the "..." button that opens the Background Mask dialog, as AutoCAD has it.
            Kind::Mask => crate::mask_dialog::cell(ui, &row.value, ids),
            // General's own kinds (layer, lineweight, transparency) aren't in the typed groups.
            _ => {
                value_box(ui, &shown, false, false);
            }
        }
    });
    if let Some(resp) = resp.filter(|_| row.overridden) {
        resp.on_hover_text(crate::tl!("Overrides the dimension style. Right-click to use the style's value.")).context_menu(|ui| {
            if ui.button(crate::tl!("Use the style's value")).clicked() {
                *edit = Some(Edit { params: json!({ "handles": ids, "clear": [key] }), label: row.label });
                ui.close();
            }
        });
    }
    if let Some(v) = picked.filter(|v| row.varies || *v != row.value) {
        *edit = Some(Edit { params: json!({ "handles": ids, key: v }), label: row.label });
    }
}
