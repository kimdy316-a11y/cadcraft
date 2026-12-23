//! Quick Select (QSELECT dialog → the engine `qselect` command) and the Quick Properties
//! palette shown near the cursor while objects are selected and QPMODE is on.

use cadcraft_doc::{EntityKind, Handle};
use egui::{Pos2, RichText, vec2};
use serde_json::{Value, json};

use crate::CadApp;
use crate::theme::Tokens;

// ---------------- QSELECT ----------------

#[derive(Clone, Debug)]
struct QsState {
    apply_selection: bool,
    ty: String,
    property: String,
    operator: String,
    value: String,
    exclude: bool,
    append: bool,
    /// (doc key, applyTo, type) → info reply.
    info_key: Option<(usize, bool, String)>,
    info: Value,
    /// The dialog has set its starting choices.
    started: bool,
}

impl Default for QsState {
    fn default() -> Self {
        QsState {
            apply_selection: false,
            ty: "Multiple".into(),
            property: "color".into(),
            operator: "=".into(),
            value: "ByLayer".into(),
            exclude: false,
            append: false,
            info_key: None,
            info: Value::Null,
            started: false,
        }
    }
}

/// Operators: (engine operator, label). `all` selects every object of the type.
const OPERATORS: &[(&str, &str)] =
    &[("=", "= Equals"), ("!=", "<> Not Equal"), (">", "> Greater than"), ("<", "< Less than"), ("*", "* Wildcard Match"), ("all", "Select All")];

/// The general properties first, in the Properties palette's order, with their palette names.
const GENERAL: &[(&str, &str)] = &[
    ("color", "Color"),
    ("layer", "Layer"),
    ("linetype", "Linetype"),
    ("ltscale", "Linetype scale"),
    ("plotStyle", "Plot style"),
    ("lineweight", "Lineweight"),
    ("transparency", "Transparency"),
    ("hyperlink", "Hyperlink"),
    ("thickness", "Thickness"),
];

/// Friendly label for a property key (`centerX` → `Center X`).
fn pretty(k: &str) -> String {
    if let Some((_, l)) = GENERAL.iter().find(|(g, _)| *g == k) {
        return (*l).to_string();
    }
    if matches!(k, "const_width" | "constWidth") {
        return "Global width".into();
    }
    let chars: Vec<char> = k.replace('_', " ").chars().collect();
    let mut out = String::new();
    for (i, c) in chars.iter().enumerate() {
        if i == 0 {
            out.extend(c.to_uppercase());
        } else if c.is_uppercase() {
            // "startWidth" → "Start width", but "centerX" → "Center X" (a lone capital stays).
            out.push(' ');
            if chars.get(i + 1).is_some_and(|n| n.is_lowercase()) {
                out.extend(c.to_lowercase());
            } else {
                out.push(*c);
            }
        } else {
            out.push(*c);
        }
    }
    out
}

/// The properties the list shows, general ones first.
fn ordered(props: &[String]) -> Vec<String> {
    let mut out: Vec<String> = GENERAL.iter().filter(|(g, _)| props.iter().any(|p| p == g)).map(|(g, _)| (*g).to_string()).collect();
    for p in props {
        if !out.contains(p) && !matches!(p.as_str(), "type" | "handle" | "visible") {
            out.push(p.clone());
        }
    }
    out
}

/// The operators a property offers: text properties match wildcards, others compare.
fn operators_for(property: &str, sample: Option<&Value>) -> Vec<(&'static str, &'static str)> {
    let text = property != "color" && matches!(sample, Some(Value::String(_)));
    OPERATORS.iter().copied().filter(|(o, _)| if text { !matches!(*o, ">" | "<") } else { *o != "*" }).collect()
}

/// The choices the Value box lists for a property (empty: typed).
fn value_choices(app: &CadApp, property: &str) -> Vec<String> {
    match property {
        "color" => ["ByLayer", "ByBlock", "Red", "Yellow", "Green", "Cyan", "Blue", "Magenta", "White"].iter().map(ToString::to_string).collect(),
        "layer" => app.session.doc().map(|d| d.layers.iter().map(|l| l.name.clone()).collect()).unwrap_or_default(),
        "linetype" => app.session.doc().map(|d| d.linetypes.iter().map(|l| l.name.clone()).collect()).unwrap_or_default(),
        "lineweight" => {
            let mut v: Vec<String> = ["ByLayer", "ByBlock", "Default"].iter().map(ToString::to_string).collect();
            v.extend(
                [0u16, 5, 9, 13, 15, 18, 20, 25, 30, 35, 40, 50, 53, 60, 70, 80, 90, 100, 106, 120, 140, 158, 200, 211]
                    .iter()
                    .map(|n| format!("{:.2} mm", f64::from(*n) / 100.0)),
            );
            v
        }
        _ => Vec::new(),
    }
}

thread_local! {
    /// The dialog is hidden while objects are picked for Apply to.
    static PICKING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Bring Quick Select back once the objects for Apply to are picked. Called every frame.
pub fn reopen_after_pick(app: &mut CadApp) {
    if PICKING.with(std::cell::Cell::get) && !app.session.prompting() {
        PICKING.with(|p| p.set(false));
        app.ui.dialog = Some("qselect".into());
    }
}

/// Quick Select, laid out as AutoCAD's: Apply to (with Select objects), Object type,
/// Properties, Operator, Value, How to apply, Append to current selection set, OK/Cancel/Help.
/// It runs the engine's `qselect` command.
pub fn qselect_dialog(app: &mut CadApp, ctx: &egui::Context, open: &mut bool) {
    use crate::win32;
    let sid = egui::Id::unique("qselect_state");
    let mut st: QsState = ctx.data_mut(|d| d.get_temp(sid)).unwrap_or_default();
    let has_sel = !app.session.selection().is_empty();
    if !st.started {
        st.apply_selection = has_sel;
        st.started = true;
    }
    if !has_sel {
        st.apply_selection = false;
    }
    let key = app.session.state().map(|s| std::sync::Arc::as_ptr(&s.doc) as usize).unwrap_or(0);
    let want = (key, st.apply_selection, st.ty.clone());
    if st.info_key.as_ref() != Some(&want) {
        let ty = if st.ty == "Multiple" { Value::Null } else { json!(st.ty) };
        st.info = app
            .session
            .execute("qselect.info", &json!({ "applyTo": if st.apply_selection { "selection" } else { "drawing" }, "type": ty }))
            .unwrap_or(Value::Null);
        st.info_key = Some(want);
    }
    let types: Vec<String> = st
        .info
        .get("types")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(|v| Some(v.get("type")?.as_str()?.to_string())).collect())
        .unwrap_or_default();
    // With one type, AutoCAD starts on it.
    if st.ty == "Multiple" && types.len() == 1 {
        st.ty.clone_from(&types[0]);
        st.info_key = None;
    }
    let props: Vec<String> = ordered(
        &st.info
            .get("properties")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect::<Vec<String>>())
            .unwrap_or_default(),
    );
    if !props.contains(&st.property)
        && let Some(p) = props.first()
    {
        st.property.clone_from(p);
    }
    let sample = sample_value(app, &st);
    let ops = operators_for(&st.property, sample.as_ref());
    if !ops.iter().any(|(o, _)| *o == st.operator) {
        st.operator = "=".into();
    }
    let mut run: Option<Value> = None;
    let mut close = false;
    let mut pick = false;
    win32::with_light(ctx, || {
        let shown = win32::window(ctx, "qselect", crate::tl!("Quick Select"), vec2(505.0, 735.0), |d| {
            d.offset(10.0, 10.0);
            let right = |d: &mut win32::Dlg<'_>, y: f32, text: &str| {
                let r = d.r(20.0, y - 12.0, 160.0, y + 12.0);
                d.text_in(r, text, egui::Align2::RIGHT_CENTER, win32::TEXT);
            };
            right(d, 104.0, crate::tl!("Apply to:"));
            let mut applies = vec![crate::tl!("Entire drawing").to_string()];
            if has_sel {
                applies.push(crate::tl!("Current selection").to_string());
            }
            if let Some(i) =
                d.combo([177.0, 85.0, 443.0, 112.0], crate::tl!("Apply to"), &applies[usize::from(st.apply_selection)], &applies, true, None)
            {
                st.apply_selection = i == 1;
            }
            if d.icon_button([453.0, 82.0, 487.0, 119.0], crate::tl!("Select objects"), crate::icons::Icon::SelectObjects, true) {
                pick = true;
            }
            right(d, 142.0, crate::tl!("Object type:"));
            let mut type_items = vec![crate::tl!("Multiple").to_string()];
            type_items.extend(types.iter().map(|t| crate::i18n::t(t).to_string()));
            let shown_ty = if st.ty == "Multiple" { type_items[0].clone() } else { crate::i18n::t(&st.ty).to_string() };
            if let Some(i) = d.combo([177.0, 125.0, 443.0, 152.0], crate::tl!("Object type"), &shown_ty, &type_items, true, None) {
                st.ty = if i == 0 { "Multiple".into() } else { types[i - 1].clone() };
            }
            right(d, 180.0, crate::tl!("Properties:"));
            property_list(d, &props, &mut st.property);
            right(d, 452.0, crate::tl!("Operator:"));
            let op_items: Vec<String> = ops.iter().map(|(_, l)| crate::i18n::t(l).to_string()).collect();
            let cur = ops.iter().position(|(o, _)| *o == st.operator).unwrap_or(0);
            if let Some(i) = d.combo([177.0, 434.0, 443.0, 461.0], crate::tl!("Operator"), &op_items[cur], &op_items, true, None) {
                st.operator = ops[i].0.to_string();
            }
            right(d, 494.0, crate::tl!("Value:"));
            value_box(app, d, &mut st);
            d.group(24.0, 530.0, 498.0, 630.0, crate::tl!("How to apply:"));
            if d.radio(49.0, 564.0, crate::tl!("&Include in new selection set"), !st.exclude, true) {
                st.exclude = false;
            }
            if d.radio(49.0, 599.0, crate::tl!("&Exclude from new selection set"), st.exclude, true) {
                st.exclude = true;
            }
            d.check(33.0, 654.0, crate::tl!("&Append to current selection set"), &mut st.append, true);
            if d.button([43.0, 695.0, 164.0, 727.0], "OK", true, true) {
                run = Some(params(&st));
                close = true;
            }
            if d.button([198.0, 695.0, 319.0, 727.0], crate::tl!("Cancel"), true, false) {
                close = true;
            }
            d.button([353.0, 695.0, 474.0, 727.0], crate::tl!("&Help"), false, false);
        });
        if shown.is_some_and(|(_, x)| x) {
            close = true;
        }
    });
    ctx.data_mut(|d| d.insert_temp(sid, st));
    if let Some(p) = run {
        match app.run("qselect", p) {
            Ok(r) => {
                if let Some(m) = r.get("message").and_then(Value::as_str) {
                    app.session.echo(m.to_string());
                }
            }
            Err(e) => app.set_status(e),
        }
    }
    if pick {
        PICKING.with(|p| p.set(true));
        ctx.data_mut(|d| d.remove::<QsState>(sid));
        app.session.set_selection(Vec::new());
        app.start("select");
        *open = false;
        return;
    }
    if close {
        ctx.data_mut(|d| d.remove::<QsState>(sid));
        *open = false;
    }
}

/// One object's value of the chosen property, to tell text from numbers.
fn sample_value(app: &CadApp, st: &QsState) -> Option<Value> {
    let d = app.session.doc().ok()?;
    let sel = app.session.selection();
    let pool: Vec<Handle> = if st.apply_selection && !sel.is_empty() { sel } else { d.model.iter().take(500).map(|e| e.handle).collect() };
    pool.iter()
        .filter_map(|h| d.entity(*h))
        .find_map(|e| cadcraft_engine::cmd::qselect::properties(d, e).into_iter().find(|(k, _)| *k == st.property).map(|(_, v)| v))
}

/// The Properties list box.
fn property_list(d: &mut crate::win32::Dlg<'_>, props: &[String], current: &mut String) {
    let rect = d.r(177.0, 172.0, 443.0, 419.0);
    let p = d.ui.painter().clone();
    p.rect_filled(rect, 0.0, egui::Color32::WHITE);
    p.rect_stroke(rect, 0.0, egui::Stroke::new(1.0, egui::Color32::from_rgb(0x82, 0x87, 0x90)), egui::StrokeKind::Inside);
    let mut child = d.ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink(2.0)).layout(egui::Layout::top_down(egui::Align::Min)));
    egui::ScrollArea::vertical().id_salt("qselect_props").auto_shrink([false, false]).show(&mut child, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        for k in props {
            let (row, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 13.3), egui::Sense::click());
            let label = crate::i18n::t(&pretty(k)).to_string();
            let on = current == k;
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::ListBoxOption, true, on, &label));
            let color = if on {
                ui.painter().rect_filled(row, 0.0, crate::win32::SELECT);
                egui::Color32::WHITE
            } else {
                egui::Color32::BLACK
            };
            ui.painter().text(
                egui::pos2(row.left() + 2.0, row.center().y),
                egui::Align2::LEFT_CENTER,
                label,
                egui::FontId::proportional(crate::win32::FONT),
                color,
            );
            if resp.clicked() {
                current.clone_from(k);
            }
        }
    });
}

/// The Value box: a list for colours, layers, linetypes and lineweights, otherwise typed.
fn value_box(app: &CadApp, d: &mut crate::win32::Dlg<'_>, st: &mut QsState) {
    let enabled = st.operator != "all";
    let choices = value_choices(app, &st.property);
    let r = [177.0, 482.0, 443.0, 512.0];
    if choices.is_empty() {
        d.edit(r, &mut st.value, crate::tl!("Value"), enabled);
        return;
    }
    if !choices.iter().any(|c| c.eq_ignore_ascii_case(&st.value)) {
        st.value.clone_from(&choices[0]);
    }
    let items: Vec<String> = choices.iter().map(|c| if st.property == "color" { crate::i18n::t(c).to_string() } else { c.clone() }).collect();
    let cur = choices.iter().position(|c| c.eq_ignore_ascii_case(&st.value)).unwrap_or(0);
    let color = st.property == "color";
    let paint = |p: &egui::Painter, s: egui::Rect, i: usize| {
        if !color {
            return;
        }
        let fill = match i {
            0 | 1 => egui::Color32::WHITE,
            n => crate::win32::aci(u8::try_from(n - 1).unwrap_or(7)),
        };
        p.rect_filled(s, 0.0, fill);
        p.rect_stroke(s, 0.0, egui::Stroke::new(1.0, egui::Color32::from_gray(80)), egui::StrokeKind::Inside);
    };
    if let Some(i) = d.combo(r, crate::tl!("Value"), &items[cur], &items, enabled, Some(&paint)) {
        st.value.clone_from(&choices[i]);
    }
}

/// The `qselect` command's parameters for the dialog's choices.
fn params(st: &QsState) -> Value {
    let mode = if st.exclude {
        "exclude"
    } else if st.append {
        "append"
    } else {
        "new"
    };
    let mut p = json!({ "applyTo": if st.apply_selection { "selection" } else { "drawing" }, "mode": mode });
    if let Some(o) = p.as_object_mut() {
        if st.ty != "Multiple" {
            o.insert("type".into(), json!(st.ty));
        }
        if st.operator != "all" && !st.property.is_empty() && (!st.value.trim().is_empty() || st.operator == "*") {
            o.insert("property".into(), json!(st.property));
            o.insert("operator".into(), json!(st.operator));
            let v = st.value.trim();
            // Lineweights are compared in hundredths of a millimetre. Anything else goes as shown:
            // the engine reads a number from it for numeric properties, and a name made of digits
            // (layer "0") stays that name.
            let v = v.strip_suffix(" mm").and_then(|n| n.parse::<f64>().ok()).map_or_else(|| json!(v), |mm| json!((mm * 100.0).round()));
            o.insert("value".into(), v);
        }
    }
    p
}

// ---------------- Quick Properties ----------------

thread_local! {
    /// The selection the shortcut menu's Quick Properties showed the palette for, with QPMODE off.
    static FORCED: std::cell::RefCell<Option<Vec<Handle>>> = const { std::cell::RefCell::new(None) };
}

/// Show Quick Properties for the current selection even with QPMODE off, until it changes.
pub fn force_quick_properties(app: &CadApp) {
    let sel = app.session.selection();
    FORCED.with(|f| *f.borrow_mut() = Some(sel));
}

#[derive(Clone, Debug, Default)]
struct QpState {
    sel: Vec<Handle>,
    at: Option<Pos2>,
}

/// Quick Properties numeric row: an expression or distance field labelled by `label`; commits only a finite value under `key` into `set`.
fn num_row(ui: &mut egui::Ui, label: &str, id: egui::Id, v: f64, set: &mut Option<(String, Value)>, key: &str) {
    let label = ui.label(RichText::new(crate::i18n::t(label)).color(Tokens::get().text_dim));
    let s = format!("{v:.4}");
    if let Some(n) = crate::parametric::expr_field(ui, id, &s, Some(label.id))
        && let Some(f) = cadcraft_engine::units::parse_distance(&n).or_else(|| n.parse::<f64>().ok()).filter(|f| f.is_finite())
    {
        *set = Some((key.to_string(), json!(f)));
    }
    ui.end_row();
}

fn ro_row(ui: &mut egui::Ui, label: &str, v: String) {
    ui.label(RichText::new(crate::i18n::t(label)).color(Tokens::get().text_dim));
    ui.label(v);
    ui.end_row();
}

/// The Quick Properties palette, near where the selection was made.
pub fn quick_properties(app: &mut CadApp, ctx: &egui::Context) {
    let sid = egui::Id::unique("qp_state");
    let sel = app.session.selection();
    let forced = FORCED.with(|f| f.borrow().as_ref() == Some(&sel));
    if !forced {
        FORCED.with(|f| *f.borrow_mut() = None);
    }
    let active = (app.session.settings.qpmode || forced)
        && !sel.is_empty()
        && app.session.running.is_none()
        && !app.ui.start_tab
        && app.ui.dialog.as_deref() != Some("qselect");
    let mut st: QpState = ctx.data_mut(|d| d.get_temp(sid)).unwrap_or_default();
    if !active {
        if !st.sel.is_empty() {
            ctx.data_mut(|d| d.insert_temp(sid, QpState::default()));
        }
        return;
    }
    if st.sel != sel || st.at.is_none() {
        let hp = ctx.input(|i| i.pointer.hover_pos());
        let r = app.canvas.rect.unwrap_or(egui::Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0)));
        let p = hp.filter(|p| r.contains(*p)).unwrap_or(r.center()) + vec2(28.0, 28.0);
        // Keep it on the canvas.
        let p = Pos2::new(p.x.min(r.right() - 270.0).max(r.left()), p.y.min(r.bottom() - 200.0).max(r.top()));
        st.sel = sel.clone();
        st.at = Some(p);
    }
    let Some(at) = st.at else { return };
    let Ok(d) = app.session.doc() else { return };
    let ents: Vec<_> = sel.iter().filter_map(|h| d.entity(*h)).collect();
    let Some(first) = ents.first() else { return };
    let ty = first.kind.type_name();
    let same_type = ents.iter().all(|e| e.kind.type_name() == ty);
    let title = if ents.len() == 1 {
        ty.to_string()
    } else if same_type {
        format!("{} ({})", crate::i18n::t(ty), ents.len())
    } else {
        format!("{} ({})", crate::tl!("All"), ents.len())
    };
    let same = |f: &dyn Fn(&cadcraft_doc::Entity) -> String| -> String {
        let v0 = ents.first().map(|e| f(e)).unwrap_or_default();
        if ents.iter().all(|e| f(e) == v0) { v0 } else { "*VARIES*".into() }
    };
    let color = ents.first().map(|e| e.common.color).filter(|c| ents.iter().all(|e| e.common.color == *c));
    let layer = same(&|e| e.common.layer.clone());
    let linetype = same(&|e| e.common.linetype.clone());
    let mut layers: Vec<String> = d.layers.iter().map(|l| l.name.clone()).collect();
    layers.sort_by_key(|name| crate::layers::natural_lower(name));
    let linetypes: Vec<String> = d.linetypes.iter().map(|l| l.name.clone()).collect();
    let kind = if ents.len() == 1 { Some(first.kind.clone()) } else { None };
    let ids: Vec<String> = sel.iter().map(|h| h.hex()).collect();
    // Handles repeat across drawings: the drawing (and the block the Block Editor has open in it)
    // keeps a field's unconfirmed text in its own.
    let drawing = app.session.state().ok().map(|s| (s.uid, s.block_edit.as_ref().map(|be| be.name.clone())));
    let mut set: Option<(String, Value)> = None;
    // Rotations show as the drawing measures directions (ANGBASE, ANGDIR).
    let angles = app.session.angle_settings();
    let mut close = false;
    egui::Window::new(title)
        .id(egui::Id::unique(("quick_properties", &drawing, &st.sel)))
        .default_pos(at)
        .collapsible(false)
        .resizable(false)
        .title_bar(true)
        .default_width(250.0)
        .show(ctx, |ui| {
            egui::Grid::new("qp_grid").num_columns(2).spacing(vec2(10.0, 4.0)).min_col_width(80.0).show(ui, |ui| {
                ui.label(RichText::new(crate::tl!("Color")).color(Tokens::get().text_dim));
                let cur = color.unwrap_or(cadcraft_color::Color::ByLayer);
                if let Some(c) = crate::layers::color_button(ui, egui::Id::unique(("qp_color", &drawing, &ids)), cur, true, 150.0) {
                    set = Some(("color".into(), json!(c.name())));
                }
                ui.end_row();
                ui.label(RichText::new(crate::tl!("Layer")).color(Tokens::get().text_dim));
                egui::ComboBox::from_id_salt("qp_layer").width(150.0).selected_text(layer.clone()).show_ui(ui, |ui| {
                    for l in &layers {
                        if ui.selectable_label(*l == layer, l).clicked() {
                            set = Some(("layer".into(), json!(l)));
                        }
                    }
                });
                ui.end_row();
                ui.label(RichText::new(crate::tl!("Linetype")).color(Tokens::get().text_dim));
                egui::ComboBox::from_id_salt("qp_lt").width(150.0).selected_text(linetype.clone()).show_ui(ui, |ui| {
                    for l in std::iter::once("ByLayer".to_string())
                        .chain(std::iter::once("ByBlock".to_string()))
                        .chain(linetypes.iter().filter(|l| !["ByLayer", "ByBlock"].contains(&l.as_str())).cloned())
                    {
                        if ui.selectable_label(l == linetype, &l).clicked() {
                            set = Some(("linetype".into(), json!(l)));
                        }
                    }
                });
                ui.end_row();
                let id = |k: &str| egui::Id::unique(("qp", &drawing, k, &ids));
                match &kind {
                    Some(EntityKind::Line(l)) => {
                        let dl = l.b.xy() - l.a.xy();
                        num_row(ui, "Length", id("len"), (l.b - l.a).len(), &mut set, "length");
                        num_row(ui, "Angle", id("ang"), dl.angle().to_degrees(), &mut set, "angle");
                    }
                    Some(EntityKind::Circle(c)) => {
                        num_row(ui, "Center X", id("cx"), c.center.x, &mut set, "cx");
                        num_row(ui, "Center Y", id("cy"), c.center.y, &mut set, "cy");
                        num_row(ui, "Radius", id("r"), c.radius, &mut set, "radius");
                        num_row(ui, "Diameter", id("d"), c.radius * 2.0, &mut set, "diameter");
                        ro_row(ui, "Area", format!("{:.4}", c.radius * c.radius * std::f64::consts::PI));
                        if let Some((k, v)) = &set {
                            if k == "cx" {
                                set = Some(("center".into(), json!([v, c.center.y])));
                            } else if k == "cy" {
                                set = Some(("center".into(), json!([c.center.x, v])));
                            }
                        }
                    }
                    Some(EntityKind::Arc(a)) => {
                        num_row(ui, "Radius", id("r"), a.radius, &mut set, "radius");
                        num_row(ui, "Start angle", id("sa"), a.start.to_degrees(), &mut set, "startAngle");
                        num_row(ui, "End angle", id("ea"), a.end.to_degrees(), &mut set, "endAngle");
                    }
                    Some(EntityKind::LwPolyline(p)) => {
                        let g = cadcraft_geom::Polyline { vertices: p.vertices.clone(), closed: p.closed };
                        ro_row(ui, "Length", format!("{:.4}", g.len()));
                        if p.closed {
                            ro_row(ui, "Area", format!("{:.4}", g.area().abs()));
                        }
                        num_row(ui, "Global width", id("w"), p.const_width, &mut set, "width");
                    }
                    Some(EntityKind::Text(tx)) => {
                        let label = ui.label(RichText::new(crate::tl!("Contents")).color(Tokens::get().text_dim));
                        if let Some(v) = crate::parametric::expr_field(ui, id("txt"), &tx.value, Some(label.id)) {
                            set = Some(("text".into(), json!(v)));
                        }
                        ui.end_row();
                        num_row(ui, "Height", id("h"), tx.height, &mut set, "height");
                        num_row(ui, "Rotation", id("rot"), angles.shown(tx.rotation).to_degrees(), &mut set, "rotation");
                    }
                    Some(EntityKind::MText(tx)) => {
                        let label = ui.label(RichText::new(crate::tl!("Contents")).color(Tokens::get().text_dim));
                        if let Some(v) = crate::parametric::expr_field(ui, id("mtxt"), &tx.contents, Some(label.id)) {
                            set = Some(("text".into(), json!(v)));
                        }
                        ui.end_row();
                        num_row(ui, "Text height", id("h"), tx.height, &mut set, "height");
                    }
                    Some(EntityKind::Insert(i)) => {
                        ro_row(ui, "Name", i.block.clone());
                        num_row(ui, "Rotation", id("rot"), angles.shown(i.rotation).to_degrees(), &mut set, "rotation");
                        num_row(ui, "Scale", id("sc"), i.scale.x, &mut set, "scale");
                    }
                    Some(EntityKind::Dimension(dm)) => {
                        let label = ui.label(RichText::new(crate::tl!("Text override")).color(Tokens::get().text_dim));
                        if let Some(v) = crate::parametric::expr_field(ui, id("dt"), &dm.text, Some(label.id)) {
                            set = Some(("textOverride".into(), json!(v)));
                        }
                        ui.end_row();
                    }
                    _ => {}
                }
            });
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button(crate::tl!("Close")).on_hover_text(crate::tl!("Turn Quick Properties off (QPMODE)")).clicked() {
                        close = true;
                    }
                });
            });
        });
    ctx.data_mut(|dd| dd.insert_temp(sid, st));
    if let Some((k, mut v)) = set {
        // A rotation is typed as shown; properties.set takes it from +X counterclockwise.
        if k == "rotation"
            && let Some(f) = v.as_f64()
        {
            v = json!(angles.unshown(f.to_radians()).to_degrees());
        }
        let _ = app.run("properties.set", json!({ "handles": ids, k: v }));
    }
    if close {
        let _ = app.run("qpmode", json!({ "on": false }));
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn pretty_names() {
        assert_eq!(super::pretty("centerX"), "Center X");
        assert_eq!(super::pretty("layer"), "Layer");
    }
}
