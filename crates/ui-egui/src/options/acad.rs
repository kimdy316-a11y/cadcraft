//! The Options dialog laid out as AutoCAD LT's: a light window with Current drawing, the tabs
//! Files, Display, Open and Save, Plot and Publish, System, User Preferences, Drafting and
//! Selection, and OK, Cancel, Apply and Help.
//!
//! Settings CADCraft has change through the OPTIONS JSON form (or SETVAR for drawing variables)
//! as they are edited, so the drawing shows them at once; Cancel (and the title bar's ×) puts
//! back what was set when the dialog opened, Apply makes the current settings the ones Cancel
//! returns to, and OK keeps them and closes. Controls for settings CADCraft doesn't act on yet
//! keep their value in the interface state (`UiState::autocad_options`) so the dialog shows
//! what the user chose; buttons for dialogs CADCraft doesn't have are greyed out.
//!
//! The tab is part of the dialog name (`"options:selection"`), so `ui.set` can open any tab.

use std::collections::BTreeMap;

use egui::{Color32, Rect, Stroke, vec2};
use serde_json::{Map, Value, json};

use crate::CadApp;
use crate::win32::{self, Dlg};

/// The tabs: (id in the dialog name, label, left and right edge in the capture).
pub(super) const TABS: [(&str, &str, f32, f32); 8] = [
    ("files", "Files", 35.0, 86.0),
    ("display", "Display", 88.0, 148.0),
    ("opensave", "Open and Save", 150.0, 268.0),
    ("plot", "Plot and Publish", 270.0, 391.0),
    ("system", "System", 393.0, 455.0),
    ("preferences", "User Preferences", 457.0, 588.0),
    ("drafting", "Drafting", 590.0, 655.0),
    ("selection", "Selection", 657.0, 731.0),
];

/// The dialog's size in the capture (pixels at 150 %).
const SIZE: egui::Vec2 = egui::Vec2::new(1056.0, 881.0);

/// What the dialog keeps while it is open.
#[derive(Clone, Default)]
pub(super) struct State {
    /// The settings when the dialog opened, or when Apply was last pressed.
    pub snapshot: Value,
    pub extras: BTreeMap<String, Value>,
    pub dimassoc: Option<i64>,
    /// An open sub-dialog.
    pub sub: Option<Sub>,
    /// Files tab: expanded nodes and the selected one (paths of child indices).
    pub expanded: Vec<Vec<usize>>,
    pub selected: Vec<usize>,
    pub editing: Option<String>,
    /// Drawing Window Colors: context, element and the colour picker.
    pub color_context: usize,
    pub color_element: usize,
    pub color_pick: Option<[u8; 3]>,
}

/// The small dialogs the tabs open.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Sub {
    Colors,
    Fonts,
    GripColors,
    VisualEffects,
    ContextualTabs,
    DigitalSignatures,
    RightClick,
}

fn state_id() -> egui::Id {
    egui::Id::unique("autocad_options_state")
}

/// What the tabs ask for while they are drawn.
pub(super) struct Edits {
    /// OPTIONS JSON changes.
    pub changes: Map<String, Value>,
    /// SETVAR changes (drawing variables).
    pub setvars: Vec<(&'static str, Value)>,
    /// Settings kept in the interface state only.
    pub extras: Vec<(String, Value)>,
    /// A command to start after the dialog.
    pub start: Option<&'static str>,
    /// A file to pick for a setting (OPTIONS key).
    pub pick: Option<&'static str>,
}

/// The current drawing's file name as AutoCAD shows it ("Drawing1.dwg").
fn drawing_name(app: &CadApp) -> String {
    app.session
        .state()
        .ok()
        .map(|st| match &st.path {
            Some(p) => std::path::Path::new(p).file_name().map_or_else(|| p.clone(), |n| n.to_string_lossy().into_owned()),
            None => format!("{}.dwg", st.title),
        })
        .unwrap_or_default()
}

/// A setting kept in the interface state, or `default`.
pub(super) fn extra<'a>(app: &'a CadApp, key: &str) -> Option<&'a Value> {
    app.ui.autocad_options.get(key)
}

pub(super) fn extra_bool(app: &CadApp, key: &str, default: bool) -> bool {
    extra(app, key).and_then(Value::as_bool).unwrap_or(default)
}

pub(super) fn extra_str(app: &CadApp, key: &str, default: &str) -> String {
    extra(app, key).and_then(Value::as_str).unwrap_or(default).to_string()
}

pub(super) fn extra_num(app: &CadApp, key: &str, default: f64) -> f64 {
    extra(app, key).and_then(Value::as_f64).unwrap_or(default)
}

/// The drawing's DIMASSOC.
fn dimassoc(app: &CadApp) -> Option<i64> {
    cadcraft_engine::sysvars::get(&app.session, "DIMASSOC").and_then(|v| v.as_i64())
}

/// Show the Options dialog (`name` is `"options"` or `"options:<tab>"`).
pub fn dialog(app: &mut CadApp, ctx: &egui::Context, name: &str, open: &mut bool) {
    let tab = name.strip_prefix("options:").and_then(|t| TABS.iter().position(|(id, ..)| *id == t)).unwrap_or(1);
    let mut st = ctx.data(|d| d.get_temp::<State>(state_id())).unwrap_or_default();
    if st.selected.is_empty() {
        st.selected = vec![0];
    }
    if st.snapshot.is_null() {
        st.snapshot = super::report(app);
        st.extras = app.ui.autocad_options.clone();
        st.dimassoc = dimassoc(app);
    }
    let mut e = Edits { changes: Map::new(), setvars: Vec::new(), extras: Vec::new(), start: None, pick: None };
    let mut next_tab = None;
    let mut pressed = None;
    let dirty = super::report(app) != st.snapshot || app.ui.autocad_options != st.extras || dimassoc(app) != st.dimassoc;
    let drawing = drawing_name(app);
    win32::with_light(ctx, || {
        let shown = win32::window(ctx, "options", crate::tl!("Options"), SIZE, |d| {
            d.offset(13.0, -1.0);
            // Current drawing.
            d.drawing_mark(35.0, 54.0);
            d.text(66.0, 62.0, crate::tl!("Current drawing:"), true);
            d.text(258.0, 62.0, &drawing, true);
            d.page(33.0, 109.0, 1048.0, 818.0);
            d.face = win32::PAGE;
            let labels: Vec<(f32, f32, &str)> = TABS.iter().map(|(_, l, a, b)| (*a, *b, crate::i18n::t(l))).collect();
            next_tab = d.tabs(&labels, 85.0, 109.0, tab);
            match tab {
                0 => super::acad_tabs::files(app, d, &mut st, &mut e),
                2 => super::acad_tabs::open_save(app, d, &mut st, &mut e),
                3 => super::acad_tabs::plot(app, d, &mut e),
                4 => super::acad_tabs2::system(app, d, &mut e),
                5 => super::acad_tabs2::preferences(app, d, &mut st, &mut e),
                6 => super::acad_tabs2::drafting(app, d, &mut st, &mut e),
                7 => super::acad_tabs2::selection(app, d, &mut st, &mut e),
                _ => super::acad_tabs::display(app, d, &mut st, &mut e),
            }
            d.ok_cancel_apply_help(836.0, 868.0, [575.0, 697.0, 818.0, 940.0], 111.0, dirty)
        });
        if let Some((button, closed)) = shown {
            pressed = if closed { Some("Cancel") } else { button };
        }
        super::acad_sub::show(app, ctx, &mut st, &mut e);
    });
    apply(app, e);
    match pressed {
        Some("OK") => {
            *open = false;
            ctx.data_mut(|d| d.remove::<State>(state_id()));
            return;
        }
        Some("Cancel") => {
            cancel(app, &st);
            *open = false;
            ctx.data_mut(|d| d.remove::<State>(state_id()));
            return;
        }
        Some("Apply") => {
            st.snapshot = super::report(app);
            st.extras = app.ui.autocad_options.clone();
            st.dimassoc = dimassoc(app);
        }
        Some("Help") => app.set_status(crate::tl!("Help for Options is not available in CADCraft.").to_string()),
        _ => {}
    }
    if let Some(t) = next_tab {
        app.ui.dialog = Some(format!("options:{}", TABS[t].0));
    }
    ctx.data_mut(|d| d.insert_temp(state_id(), st));
}

/// Make the edits the tabs asked for.
fn apply(app: &mut CadApp, e: Edits) {
    for (k, v) in e.extras {
        app.ui.autocad_options.insert(k, v);
    }
    if !e.changes.is_empty()
        && let Err(err) = app.run("options", Value::Object(e.changes))
    {
        app.set_status(err);
    }
    for (name, value) in e.setvars {
        if let Err(err) = app.run("setvar", json!({ "name": name, "value": value })) {
            app.set_status(err);
        }
    }
    if let Some(key) = e.pick {
        let r = app.pick_then(crate::Pick::Open, move |app, path| app.run("options", json!({ key: path })));
        if let Some(Err(err)) = r {
            app.set_status(err);
        }
    }
    if let Some(id) = e.start {
        app.start(id);
    }
}

/// Put back the settings the dialog opened with.
fn cancel(app: &mut CadApp, st: &State) {
    if super::report(app) != st.snapshot
        && let Err(err) = app.run("options", st.snapshot.clone())
    {
        app.set_status(err);
    }
    app.ui.autocad_options.clone_from(&st.extras);
    if let Some(v) = st.dimassoc
        && dimassoc(app) != Some(v)
    {
        let _ = app.run("setvar", json!({ "name": "DIMASSOC", "value": v }));
    }
}

/// A number or text box that changes its setting when Enter is pressed or it loses focus.
/// `current` is the setting's text; returns the new text.
pub(super) fn field(d: &mut Dlg<'_>, r: [f32; 4], name: &str, current: &str, enabled: bool) -> Option<String> {
    let id = d.id(("field", name));
    let mut text = d.ui.data(|m| m.get_temp::<String>(id)).unwrap_or_else(|| current.to_string());
    let resp = d.edit(r, &mut text, name, enabled);
    if resp.has_focus() || resp.changed() {
        d.ui.data_mut(|m| m.insert_temp(id, text.clone()));
    }
    if resp.lost_focus() {
        d.ui.data_mut(|m| m.remove::<String>(id));
        if text.trim() != current {
            return Some(text.trim().to_string());
        }
    }
    None
}

/// A number field: the new value when it parses and lies in `range`.
pub(super) fn number(
    d: &mut Dlg<'_>,
    r: [f32; 4],
    name: &str,
    current: f64,
    decimals: usize,
    range: std::ops::RangeInclusive<f64>,
    enabled: bool,
) -> Option<f64> {
    let shown = format!("{current:.decimals$}");
    field(d, r, name, &shown, enabled).and_then(|t| t.parse::<f64>().ok()).filter(|v| range.contains(v))
}

/// A check box kept in the interface state.
pub(super) fn extra_check(app: &CadApp, d: &mut Dlg<'_>, e: &mut Edits, at: (f32, f32), label: &str, key: &str, default: bool) {
    let mut on = extra_bool(app, key, default);
    if d.check(at.0, at.1, label, &mut on, true) {
        e.extras.push((key.into(), json!(on)));
    }
}

/// A radio group kept in the interface state: `choices` are (x, y, label); returns nothing.
pub(super) fn extra_radios(app: &CadApp, d: &mut Dlg<'_>, e: &mut Edits, key: &str, default: usize, choices: &[(f32, f32, &str)], enabled: bool) {
    let current = extra_num(app, key, default as f64) as usize;
    for (i, (x, y, label)) in choices.iter().enumerate() {
        if d.radio(*x, *y, label, current == i, enabled) && current != i {
            e.extras.push((key.into(), json!(i)));
        }
    }
}

/// A drop-down kept in the interface state.
pub(super) fn extra_combo(app: &CadApp, d: &mut Dlg<'_>, e: &mut Edits, r: [f32; 4], key: &str, items: &[&str], default: usize) {
    let current = (extra_num(app, key, default as f64) as usize).min(items.len().saturating_sub(1));
    let list: Vec<String> = items.iter().map(|s| crate::i18n::t(s).to_string()).collect();
    if let Some(i) = d.combo(r, key, &list[current], &list, true, None) {
        e.extras.push((key.into(), json!(i)));
    }
}

/// An edit box kept in the interface state.
pub(super) fn extra_field(app: &CadApp, d: &mut Dlg<'_>, e: &mut Edits, r: [f32; 4], key: &str, default: &str) {
    let current = extra_str(app, key, default);
    if let Some(t) = field(d, r, key, &current, true) {
        e.extras.push((key.into(), json!(t)));
    }
}

/// Paint a size preview: a square outline of `side` points in `color` centred in `r`.
pub(super) fn square(p: &egui::Painter, r: Rect, side: f32, color: Color32, filled: bool) {
    let s = Rect::from_center_size(r.center(), vec2(side, side));
    if filled {
        p.rect_filled(s, 0.0, color);
    } else {
        p.rect_stroke(s, 0.0, Stroke::new(1.0, color), egui::StrokeKind::Middle);
    }
}

/// The colours a colour drop-down offers: (label, ACI).
pub(super) const NAMED_ACI: [(&str, u8); 7] = [("Red", 1), ("Yellow", 2), ("Green", 3), ("Cyan", 4), ("Blue", 5), ("Magenta", 6), ("White", 7)];

/// "Color 150" or a named colour.
pub(super) fn aci_name(n: u8) -> String {
    NAMED_ACI.iter().find(|(_, a)| *a == n).map_or_else(|| crate::tf!("Color {n}", n = n), |(l, _)| crate::i18n::t(l).to_string())
}

/// An ACI colour drop-down showing `current` ("Color 150") with the named colours to pick.
pub(super) fn aci_combo(d: &mut Dlg<'_>, r: [f32; 4], name: &str, current: u8) -> Option<u8> {
    let mut acis: Vec<u8> = NAMED_ACI.iter().map(|(_, a)| *a).collect();
    if !acis.contains(&current) {
        acis.insert(0, current);
    }
    let items: Vec<String> = acis.iter().map(|a| aci_name(*a)).collect();
    let paint = |p: &egui::Painter, s: Rect, i: usize| {
        p.rect_filled(s, 0.0, win32::aci(acis[i]));
        p.rect_stroke(s, 0.0, Stroke::new(1.0, Color32::from_gray(90)), egui::StrokeKind::Inside);
    };
    d.combo(r, name, &aci_name(current), &items, true, Some(&paint)).map(|i| acis[i])
}
