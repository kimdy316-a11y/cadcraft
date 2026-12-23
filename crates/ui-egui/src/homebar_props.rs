//! The Home bar's Layers and Properties drop-downs, as AutoCAD's Home tab has them: the current
//! layer (its On, Freeze and Lock buttons and colour beside each name) and the colour, lineweight
//! and linetype. With objects selected at the Command prompt they show the objects' common value
//! (blank when they differ) and a choice changes the objects; otherwise they show and change the
//! current settings new objects get.

use cadcraft_color::Color;
use cadcraft_doc::Lineweight;
use egui::{Align2, FontId, Painter, Rect, Sense, Stroke, pos2, vec2};
use serde_json::{Value, json};

use crate::CadApp;
use crate::icons::{self, Icon};
use crate::theme::Tokens;

/// Width of the layer drop-down and the row of layer buttons under it.
pub const LAYER_W: f32 = 200.0;
/// Width of the colour, lineweight and linetype drop-downs.
pub const PROPS_W: f32 = 184.0;
const ROW_H: f32 = 24.0;
const COMBO_H: f32 = 22.0;
const ICON_BTN: f32 = 24.0;
/// At most this many selected objects are read for their common properties each frame.
const READ_AT_MOST: usize = 20_000;

/// One layer as the drop-down lists it: name, on, frozen, locked, colour.
type LayerRow = (String, bool, bool, bool, Color);

/// What the drop-downs show this frame.
#[derive(Default)]
pub struct BarData {
    layers: Vec<LayerRow>,
    /// The value shown in each drop-down; `None` where the selected objects differ.
    layer: Option<String>,
    color: Option<Color>,
    linetype: Option<String>,
    lineweight: Option<Lineweight>,
    /// What ByLayer stands for on the layer shown: its colour, linetype and lineweight.
    by_layer: (Color, String, Lineweight),
    linetypes: Vec<String>,
    /// Each loaded linetype's dash pattern (lengths in drawing units: dashes positive, gaps
    /// negative, dots 0), by lower-case name, for its sample in the list.
    patterns: std::collections::HashMap<String, Vec<f64>>,
    /// Objects are selected at the Command prompt: a choice changes them.
    selected: bool,
    /// The drawing's styles and named views and the current ones, for the other tabs' drop-downs.
    pub(crate) styles: Styles,
}

/// The drawing's text, dimension, multileader and table styles and named views, each with the
/// current one, and the current text height as the drawing writes lengths.
#[derive(Default)]
pub(crate) struct Styles {
    pub text: (Vec<String>, String),
    pub dim: (Vec<String>, String),
    pub mleader: (Vec<String>, String),
    pub table: (Vec<String>, String),
    pub views: Vec<String>,
    pub text_size: String,
    pub layers: Vec<String>,
}

/// A choice made in one of the drop-downs.
pub enum Change {
    Layer(String),
    LayerFlag(String, &'static str, bool),
    Color(Value),
    Linetype(String),
    Lineweight(Value),
    /// A command started as typed ("Select Colors...", "Other...").
    Start(&'static str),
    /// A command run with its parameters (a current style picked).
    Run(&'static str, Value),
}

/// The values to show: the selected objects' common ones, or the current settings.
pub fn read(app: &CadApp) -> BarData {
    let Ok(d) = app.session.doc() else { return BarData::default() };
    let h = &d.header;
    let mut layers: Vec<LayerRow> = d.layers.iter().map(|l| (l.name.clone(), l.on, l.frozen, l.locked, l.color)).collect();
    layers.sort_by_key(|l| crate::layers::natural_lower(&l.0));
    let sel = if app.session.running.is_none() { app.session.selection() } else { Vec::new() };
    let objects: Vec<_> = sel.iter().take(READ_AT_MOST).filter_map(|s| d.entity(*s)).collect();
    // Lengths in inches: a metric drawing's linetypes are in millimetres.
    let k = if h.i64("MEASUREMENT", 0) == 1 { 1.0 / 25.4 } else { 1.0 };
    let patterns = d.linetypes.iter().map(|l| (l.name.to_lowercase(), l.pattern.iter().map(|e| e.length * k).collect())).collect();
    let mut data = BarData {
        layers,
        linetypes: d.linetypes.iter().map(|l| l.name.clone()).collect(),
        patterns,
        selected: !objects.is_empty(),
        ..BarData::default()
    };
    if objects.is_empty() {
        data.layer = Some(h.str("CLAYER", "0"));
        data.color = Some(Color::from_aci(h.i64("CECOLOR", 256) as i16));
        data.linetype = Some(h.str("CELTYPE", "ByLayer"));
        data.lineweight = Some(Lineweight::from_dxf(h.i64("CELWEIGHT", -1) as i16));
    } else {
        let common = |f: &dyn Fn(&cadcraft_doc::Common) -> String| {
            let first = f(&objects[0].common);
            objects.iter().all(|e| f(&e.common) == first).then_some(first)
        };
        data.layer = common(&|c| c.layer.clone());
        data.color = common(&|c| c.color.name()).map(|_| objects[0].common.color);
        data.linetype = common(&|c| c.linetype.clone());
        data.lineweight = common(&|c| c.lineweight.name()).map(|_| objects[0].common.lineweight);
    }
    if let Some(l) = data.layer.as_deref().and_then(|n| d.layers.iter().find(|l| l.name.eq_ignore_ascii_case(n))) {
        data.by_layer = (l.color, l.linetype.clone(), l.lineweight);
    }
    data.styles = Styles {
        text: (d.text_styles.iter().map(|s| s.name.clone()).collect(), h.str("TEXTSTYLE", "Standard")),
        dim: (d.dim_styles.iter().map(|s| s.name.clone()).collect(), h.str("DIMSTYLE", "Standard")),
        mleader: (d.mleader_styles.iter().map(|s| s.name.clone()).collect(), h.str("CMLEADERSTYLE", "Standard")),
        table: (d.table_styles.iter().map(|s| s.name.clone()).collect(), h.str("CTABLESTYLE", "Standard")),
        views: d.views.iter().map(|v| v.name.clone()).collect(),
        text_size: cadcraft_engine::units::format_distance(h.f64("TEXTSIZE", 0.2), h.i64("LUNITS", 2), h.i64("LUPREC", 4)),
        layers: data.layers.iter().map(|l| l.0.clone()).collect(),
    };
    data
}

/// Carry out a choice: on the selected objects, or as the current setting.
pub fn apply(app: &mut CadApp, data: &BarData, change: Change) {
    let on_objects = data.selected;
    let result = match change {
        Change::Layer(n) if on_objects => app.run("properties.set", json!({ "layer": n })),
        Change::Layer(n) => app.run("layer.current", json!({ "name": n })),
        Change::LayerFlag(n, k, v) => app.run("layer.set", json!({ "name": n, k: v })),
        Change::Color(c) if on_objects => app.run("properties.set", json!({ "color": c })),
        Change::Color(c) => app.run("color", json!({ "color": c })),
        Change::Linetype(l) if on_objects => app.run("properties.set", json!({ "linetype": l })),
        Change::Linetype(l) => app.run("linetype", json!({ "current": l })),
        Change::Lineweight(w) if on_objects => app.run("properties.set", json!({ "lineweight": w })),
        Change::Lineweight(w) => app.run("lweight", json!({ "lineweight": w })),
        Change::Start(c) => {
            app.start(c);
            Ok(Value::Null)
        }
        Change::Run(c, params) => app.run(c, params),
    };
    if let Err(e) = result {
        app.session.echo(e.to_string());
    }
}

/// A drop-down's box in `rect`: its face drawn by `face`, a down arrow on the right, and its list
/// (drawn by `list`) under it while open. `name`: what it is, for screen readers and its tooltip.
fn combo(ui: &mut egui::Ui, rect: Rect, name: &str, shown: &str, face: impl FnOnce(&Painter, Rect), list: impl FnOnce(&mut egui::Ui)) {
    let t = Tokens::get();
    let resp = ui.interact(rect, ui.scope_id().with(("home_combo", name)), Sense::click());
    let p = ui.painter();
    p.rect_filled(rect, 2.0, t.control);
    let border = if resp.hovered() || resp.has_focus() { t.accent } else { t.border };
    p.rect_stroke(rect, 2.0, Stroke::new(1.0, border), egui::StrokeKind::Inside);
    face(p, Rect::from_min_max(rect.min + vec2(4.0, 0.0), pos2(rect.right() - 18.0, rect.bottom())));
    icons::paint(p, Rect::from_center_size(pos2(rect.right() - 10.0, rect.center().y), vec2(11.0, 11.0)), Icon::ChevronDown, false);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, format!("{}: {shown}", crate::i18n::t(name))));
    let resp = resp.on_hover_text(crate::i18n::t(name));
    egui::Popup::from_toggle_button_response(&resp)
        .width(rect.width().max(200.0))
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            egui::ScrollArea::vertical().id_salt(("home_combo_list", name)).max_height(crate::palettes::LAYER_MENU_HEIGHT).show(ui, list);
        });
}

/// A small line showing lineweight `w` (screen points), and the text after it.
fn weight_sample(p: &Painter, r: Rect, w: Option<Lineweight>, label: &str) {
    let t = Tokens::get();
    let px = match w {
        Some(Lineweight::Mm100(v)) => (f32::from(v) / 25.0).clamp(1.0, 5.0),
        _ => 1.0,
    };
    let y = r.center().y;
    p.line_segment([pos2(r.left() + 2.0, y), pos2(r.left() + 40.0, y)], Stroke::new(px, t.text));
    p.text(pos2(r.left() + 48.0, y), Align2::LEFT_CENTER, label, FontId::proportional(12.5), t.text);
}

/// A small line drawn as linetype `name` looks (dashed unless it is continuous), and its name.
fn linetype_sample(p: &Painter, r: Rect, resolved: &str, label: &str, pattern: Option<&[f64]>) {
    let t = Tokens::get();
    let y = r.center().y;
    let (x0, x1) = (r.left() + 2.0, r.left() + 40.0);
    let continuous = resolved.is_empty() || resolved.eq_ignore_ascii_case("Continuous") || resolved.eq_ignore_ascii_case("ByBlock");
    let period: f64 = pattern.map_or(0.0, |d| d.iter().map(|x| x.abs()).sum());
    if continuous {
        p.line_segment([pos2(x0, y), pos2(x1, y)], Stroke::new(1.0, t.text));
    } else if let Some(dashes) = pattern.filter(|_| period > 1e-9) {
        // The linetype's own pattern at one size for all (24 px an inch), so fine dashes look
        // fine and coarse ones coarse; a pattern too long or too short for the sample is
        // brought to one repeat or a few pixels.
        let px = (24.0f64.clamp(4.0 / period, 38.0 / period)) as f32;
        let mut x = x0;
        'draw: loop {
            for &d in dashes {
                let len = (d.abs() as f32 * px).max(if d == 0.0 { 1.2 } else { 0.0 });
                if d >= 0.0 {
                    p.line_segment([pos2(x, y), pos2((x + len).min(x1), y)], Stroke::new(1.0, t.text));
                }
                x += if d < 0.0 { len.max(1.5) } else { len };
                if x >= x1 {
                    break 'draw;
                }
            }
        }
    } else {
        // Dots for a dotted linetype, dashes and dots for a centre line, dashes otherwise.
        let lower = resolved.to_ascii_lowercase();
        let (dash, gap) = if lower.contains("dot") {
            (1.5, 3.0)
        } else if lower.contains("center") || lower.contains("dashdot") {
            (8.0, 3.0)
        } else {
            (5.0, 3.0)
        };
        let mut x = x0;
        while x < x1 {
            p.line_segment([pos2(x, y), pos2((x + dash).min(x1), y)], Stroke::new(1.0, t.text));
            x += dash + gap;
        }
    }
    p.text(pos2(r.left() + 48.0, y), Align2::LEFT_CENTER, label, FontId::proportional(12.5), t.text);
}

/// A colour's name as the list shows it, translated.
fn color_label(c: Color) -> String {
    crate::i18n::t(&c.name()).to_string()
}

/// Blank, as AutoCAD shows a property the selected objects don't share.
const VARIES: &str = "";

/// The layer drop-down over two rows of layer buttons, in `col`.
pub fn layer_stack(ui: &mut egui::Ui, data: &BarData, col: Rect, out: &mut Vec<Change>, clicked: &mut Option<&'static str>) {
    let t = Tokens::get();
    let r = Rect::from_min_size(col.min + vec2(0.0, 1.0), vec2(col.width(), COMBO_H));
    let shown = data.layer.clone().unwrap_or_default();
    let info = data.layers.iter().find(|l| data.layer.as_deref().is_some_and(|n| l.0.eq_ignore_ascii_case(n))).cloned();
    combo(
        ui,
        r,
        "Layer",
        &shown,
        |p, f| {
            let Some((name, on, frozen, locked, color)) = &info else { return };
            let mut x = f.left();
            for icon in [
                if *on { Icon::Bulb } else { Icon::BulbOff },
                if *frozen { Icon::Snowflake } else { Icon::Sun },
                if *locked { Icon::Lock } else { Icon::Unlock },
            ] {
                icons::paint(p, Rect::from_min_size(pos2(x, f.center().y - 8.0), vec2(16.0, 16.0)), icon, false);
                x += 18.0;
            }
            crate::palettes::swatch(p, Rect::from_min_size(pos2(x + 2.0, f.center().y - 5.0), vec2(10.0, 10.0)), *color);
            p.text(pos2(x + 18.0, f.center().y), Align2::LEFT_CENTER, name, FontId::proportional(12.5), t.text);
        },
        |ui| {
            let mut rows = Vec::with_capacity(data.layers.len());
            for (name, on, frozen, locked, color) in &data.layers {
                ui.horizontal(|ui| {
                    let a = crate::palettes::layer_row_icon(ui, if *on { Icon::Bulb } else { Icon::BulbOff }, "On/Off", name);
                    if a.clicked() {
                        out.push(Change::LayerFlag(name.clone(), "on", !*on));
                    }
                    let b = crate::palettes::layer_row_icon(ui, if *frozen { Icon::Snowflake } else { Icon::Sun }, "Freeze/Thaw", name);
                    if b.clicked() {
                        out.push(Change::LayerFlag(name.clone(), "frozen", !*frozen));
                    }
                    let c = crate::palettes::layer_row_icon(ui, if *locked { Icon::Lock } else { Icon::Unlock }, "Lock/Unlock", name);
                    if c.clicked() {
                        out.push(Change::LayerFlag(name.clone(), "locked", !*locked));
                    }
                    let (sr, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
                    crate::palettes::swatch(ui.painter(), sr, *color);
                    let label = ui.selectable_label(data.layer.as_deref().is_some_and(|n| n.eq_ignore_ascii_case(name)), name);
                    if label.clicked() {
                        out.push(Change::Layer(name.clone()));
                        ui.close();
                    }
                    let focused = [&a, &b, &c, &label].iter().any(|r| r.has_focus());
                    rows.push((label, focused));
                });
            }
            let current = data.layers.iter().position(|l| data.layer.as_deref().is_some_and(|n| l.0.eq_ignore_ascii_case(n)));
            let names: Vec<&str> = data.layers.iter().map(|l| l.0.as_str()).collect();
            crate::palettes::arrow_through_layer_names(ui, &rows, &names, false, current);
        },
    );
    // Under it, as AutoCAD lays them out: layer buttons, then Make Current and Match Layer.
    type Row = (&'static [crate::homebar::Cmd], crate::homebar::Cmd);
    const ROWS: [Row; 2] = [
        (
            &[
                (Icon::LayerOff, "layoff", "Layer Off"),
                (Icon::LayerIso, "layiso", "Isolate"),
                (Icon::LayerFreeze, "layfrz", "Freeze"),
                (Icon::LayerLock, "laylck", "Lock"),
            ],
            (Icon::MakeCurrent, "laymcur", "Make Current"),
        ),
        (
            &[(Icon::Bulb, "layon", "Turn All Layers On"), (Icon::Unlock, "layulk", "Unlock"), (Icon::LayerPrev, "layerp", "Previous")],
            (Icon::LayerMatch, "laymch", "Match Layer"),
        ),
    ];
    let gap = ((col.bottom() - r.bottom() - 2.0 * ROW_H) / 3.0).max(0.0);
    for (i, (buttons, labelled)) in ROWS.iter().enumerate() {
        let y = r.bottom() + gap + i as f32 * (ROW_H + gap);
        let mut x = col.left();
        for cmd in *buttons {
            if crate::homebar::icon_button(ui, Rect::from_min_size(pos2(x, y), vec2(ICON_BTN, ROW_H)), *cmd) {
                *clicked = Some(cmd.1);
            }
            x += ICON_BTN + 2.0;
        }
        // The labelled buttons line up after the longest row of icons.
        let lx = col.left() + 4.0 * (ICON_BTN + 2.0) + 4.0;
        if crate::homebar::labelled_button(ui, Rect::from_min_max(pos2(lx, y), pos2(col.right(), y + ROW_H)), *labelled) {
            *clicked = Some(labelled.1);
        }
    }
}

/// The colour, lineweight and linetype drop-downs, one under another, in `col`.
pub fn props_stack(ui: &mut egui::Ui, data: &BarData, col: Rect, out: &mut Vec<Change>) {
    let gap = ((col.height() - 3.0 * COMBO_H) / 2.0).max(0.0);
    let row = |i: usize| Rect::from_min_size(pos2(col.left(), col.top() + 1.0 + i as f32 * (COMBO_H + gap)), vec2(col.width(), COMBO_H));
    color_combo(ui, data, row(0), out);
    lineweight_combo(ui, data, row(1), out);
    linetype_combo(ui, data, row(2), out);
}

fn color_combo(ui: &mut egui::Ui, data: &BarData, r: Rect, out: &mut Vec<Change>) {
    let t = Tokens::get();
    let by_layer = data.by_layer.0;
    let shown = data.color.map_or_else(|| VARIES.to_string(), color_label);
    let face_color = data.color;
    let swatch_of = move |c: Color| match c {
        Color::ByLayer => by_layer,
        Color::ByBlock => Color::Index(7),
        other => other,
    };
    combo(
        ui,
        r,
        "Color",
        &shown,
        |p, f| {
            if let Some(c) = face_color {
                crate::palettes::swatch(p, Rect::from_min_size(pos2(f.left() + 2.0, f.center().y - 6.0), vec2(14.0, 12.0)), swatch_of(c));
            }
            p.text(pos2(f.left() + 24.0, f.center().y), Align2::LEFT_CENTER, &shown, FontId::proportional(12.5), t.text);
        },
        |ui| {
            let choices = [(Color::ByLayer, json!("ByLayer")), (Color::ByBlock, json!("ByBlock"))]
                .into_iter()
                .chain((1..=7u8).map(|i| (Color::Index(i), json!(i))));
            for (c, v) in choices {
                let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width().max(180.0), 22.0), Sense::click());
                if resp.hovered() {
                    ui.painter().rect_filled(rect, 2.0, t.control_hover);
                }
                crate::palettes::swatch(
                    ui.painter(),
                    Rect::from_min_size(pos2(rect.left() + 6.0, rect.center().y - 6.0), vec2(14.0, 12.0)),
                    swatch_of(c),
                );
                ui.painter().text(pos2(rect.left() + 28.0, rect.center().y), Align2::LEFT_CENTER, color_label(c), FontId::proportional(12.5), t.text);
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, color_label(c)));
                if resp.clicked() {
                    out.push(Change::Color(v));
                    ui.close();
                }
            }
            ui.separator();
            if ui.button(crate::i18n::t("Select Colors...")).clicked() {
                out.push(Change::Start("color"));
                ui.close();
            }
        },
    );
}

fn lineweight_combo(ui: &mut egui::Ui, data: &BarData, r: Rect, out: &mut Vec<Change>) {
    let t = Tokens::get();
    let by_layer = data.by_layer.2;
    let resolve = move |w: Lineweight| if w == Lineweight::ByLayer { by_layer } else { w };
    let shown = data.lineweight.map_or_else(|| VARIES.to_string(), |w| crate::i18n::t(&w.name()).to_string());
    let face = data.lineweight;
    combo(
        ui,
        r,
        "Lineweight",
        &shown,
        |p, f| {
            if face.is_some() {
                weight_sample(p, f, face.map(resolve), &shown);
            }
        },
        |ui| {
            let choices = [(Lineweight::ByLayer, json!("ByLayer")), (Lineweight::ByBlock, json!("ByBlock")), (Lineweight::Default, json!("Default"))]
                .into_iter()
                .chain(Lineweight::STANDARD.into_iter().map(|v| (Lineweight::Mm100(v), json!(f64::from(v) / 100.0))));
            for (w, v) in choices {
                let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width().max(180.0), 22.0), Sense::click());
                if resp.hovered() {
                    ui.painter().rect_filled(rect, 2.0, t.control_hover);
                }
                let label = crate::i18n::t(&w.name()).to_string();
                weight_sample(ui.painter(), rect.shrink2(vec2(4.0, 0.0)), Some(resolve(w)), &label);
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
                if resp.clicked() {
                    out.push(Change::Lineweight(v));
                    ui.close();
                }
            }
        },
    );
}

fn linetype_combo(ui: &mut egui::Ui, data: &BarData, r: Rect, out: &mut Vec<Change>) {
    let t = Tokens::get();
    let by_layer = data.by_layer.1.clone();
    let resolve = |n: &str| if n.eq_ignore_ascii_case("ByLayer") { by_layer.clone() } else { n.to_string() };
    let shown = data.linetype.as_deref().map_or_else(|| VARIES.to_string(), |n| crate::i18n::t(n).to_string());
    let face = data.linetype.clone();
    let patterns = data.patterns.clone();
    combo(
        ui,
        r,
        "Linetype",
        &shown,
        |p, f| {
            if let Some(n) = &face {
                linetype_sample(p, f, &resolve(n), &shown, patterns.get(&resolve(n).to_lowercase()).map(Vec::as_slice));
            }
        },
        |ui| {
            // ByLayer and ByBlock, then the loaded linetypes by name.
            let mut loaded: Vec<String> =
                data.linetypes.iter().filter(|l| !l.eq_ignore_ascii_case("ByLayer") && !l.eq_ignore_ascii_case("ByBlock")).cloned().collect();
            loaded.sort_by_key(|n| n.to_lowercase());
            let names: Vec<String> = ["ByLayer".to_string(), "ByBlock".to_string()].into_iter().chain(loaded).collect();
            for n in names {
                let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width().max(180.0), 22.0), Sense::click());
                if resp.hovered() {
                    ui.painter().rect_filled(rect, 2.0, t.control_hover);
                }
                let label = crate::i18n::t(&n).to_string();
                linetype_sample(
                    ui.painter(),
                    rect.shrink2(vec2(4.0, 0.0)),
                    &resolve(&n),
                    &label,
                    data.patterns.get(&resolve(&n).to_lowercase()).map(Vec::as_slice),
                );
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
                if resp.clicked() {
                    out.push(Change::Linetype(n.clone()));
                    ui.close();
                }
            }
            ui.separator();
            // Loads more (DASHED, HIDDEN, CENTER...) in the Linetype Manager.
            if ui.button(crate::i18n::t("Other...")).clicked() {
                out.push(Change::Start("linetype"));
                ui.close();
            }
        },
    );
}
