//! The small dialogs the Options tabs open: Drawing Window Colors, Command Line Window Font,
//! Grip Colors, Visual Effect Settings, Ribbon Contextual Tab State Options, the digital ID notice
//! and Right-Click Customization.
//!
//! Like the tabs, a change shows at once; the sub-dialog's Cancel puts back what was set when it
//! opened.

use egui::{Align2, Color32, FontId, Rect, Sense, Stroke, pos2, vec2};
use serde_json::{Map, Value, json};

use super::acad::{Edits, State, Sub, aci_combo, extra, extra_num, extra_str, field};
use crate::CadApp;
use crate::win32::{self, Dlg};

fn snapshot_id() -> egui::Id {
    egui::Id::unique("autocad_options_sub_snapshot")
}

/// Show the open sub-dialog, if any.
pub(super) fn show(app: &mut CadApp, ctx: &egui::Context, st: &mut State, e: &mut Edits) {
    let Some(sub) = st.sub else {
        ctx.data_mut(|d| d.remove::<(Value, std::collections::BTreeMap<String, Value>)>(snapshot_id()));
        return;
    };
    if ctx.data(|d| d.get_temp::<(Value, std::collections::BTreeMap<String, Value>)>(snapshot_id())).is_none() {
        let snap = (super::report(app), app.ui.autocad_options.clone());
        ctx.data_mut(|d| d.insert_temp(snapshot_id(), snap));
    }
    let outcome = match sub {
        Sub::Colors => colors(app, ctx, st, e),
        Sub::Fonts => fonts(app, ctx, e),
        Sub::GripColors => grip_colors(app, ctx, e),
        Sub::VisualEffects => visual_effects(app, ctx, e),
        Sub::ContextualTabs => contextual_tabs(app, ctx, e),
        Sub::DigitalSignatures => signatures(ctx),
        Sub::RightClick => right_click(app, ctx, e),
    };
    match outcome {
        Some(true) => st.sub = None,
        Some(false) => {
            if let Some((report, extras)) = ctx.data(|d| d.get_temp::<(Value, std::collections::BTreeMap<String, Value>)>(snapshot_id())) {
                e.changes.clear();
                e.extras.clear();
                if super::report(app) != report {
                    let _ = app.run("options", report);
                }
                app.ui.autocad_options = extras;
            }
            st.sub = None;
        }
        None => {}
    }
}

/// OK/Cancel/Help (or Apply & Close/Cancel/Help) at the given places: `Some(true)` keeps,
/// `Some(false)` cancels.
fn buttons(d: &mut Dlg<'_>, ok: (&str, [f32; 4]), cancel: [f32; 4], help: [f32; 4]) -> Option<bool> {
    let mut out = None;
    if d.button(ok.1, ok.0, true, true) {
        out = Some(true);
    }
    if d.button(cancel, crate::tl!("Cancel"), true, false) {
        out = Some(false);
    }
    d.button(help, crate::tl!("Help"), false, false);
    out
}

/// Drawing Window Colors: (context, its elements).
const CONTEXTS: [(&str, &[&str]); 6] = [
    ("2D model space", &MODEL),
    ("Sheet / layout", &SHEET),
    ("Hidden", &MODEL),
    ("Block editor", &BLOCK),
    ("Command line", &COMMAND),
    ("Plot preview", &["Background"]),
];

const MODEL: [&str; 15] = [
    "Background",
    "Crosshairs",
    "Grid major lines",
    "Grid minor lines",
    "Grid axis lines",
    "Autotrack vector",
    "2d Autosnap marker",
    "Dynamic dimension lines",
    "Rubber-band line",
    "Drafting tool tip",
    "Drafting tool tip contour",
    "Drafting tool tip background",
    "Control vertices hull",
    "Light Web",
    "Light Web (missing file)",
];

const SHEET: [&str; 15] = [
    "Background",
    "Paper background",
    "Crosshairs",
    "Grid major lines",
    "Grid minor lines",
    "Grid axis lines",
    "Autotrack vector",
    "2d Autosnap marker",
    "Dynamic dimension lines",
    "Rubber-band line",
    "Drafting tool tip",
    "Drafting tool tip contour",
    "Drafting tool tip background",
    "Light Web",
    "Light Web (missing file)",
];

const BLOCK: [&str; 15] = [
    "Background",
    "Crosshairs",
    "Grid major lines",
    "Grid minor lines",
    "Grid axis lines",
    "Autotrack vector",
    "2d Autosnap marker",
    "Dynamic dimension lines",
    "Rubber-band line",
    "Drafting tool tip",
    "Drafting tool tip contour",
    "Drafting tool tip background",
    "Light Web",
    "Light Web (missing file)",
    "Light shape (extended source)",
];

const COMMAND: [&str; 9] = [
    "Command history background",
    "Command history text",
    "Active prompt background",
    "Active prompt text",
    "Temporary prompt background",
    "Temporary prompt text",
    "Command option keyword",
    "Command option background",
    "Command option highlighted",
];

/// Where a drawing-window colour is kept: OPTIONS (`modelBackground`, `paperBackground`) or the
/// interface state.
fn color_key(context: usize, element: &str) -> Option<&'static str> {
    match (context, element) {
        (0, "Background") => Some("modelBackground"),
        (1, "Paper background") => Some("paperBackground"),
        _ => None,
    }
}

/// The colour an element has now: what the drawing area draws, or what was chosen.
fn element_color(app: &CadApp, context: usize, element: &str) -> Color32 {
    let t = crate::theme::Tokens::get();
    match (context, element) {
        (0, "Background") => app.options.model_background.unwrap_or(t.canvas),
        (1, "Paper background") => app.options.paper_background.unwrap_or(t.paper),
        _ => {
            let key = format!("WINCOLOR:{context}:{element}");
            if let Some(c) = extra(app, &key).and_then(Value::as_str).and_then(super::parse_hex) {
                return c;
            }
            default_color(context, element, &t)
        }
    }
}

/// The colour an element starts with.
fn default_color(context: usize, element: &str, t: &crate::theme::Tokens) -> Color32 {
    match (context, element) {
        (1 | 5, "Background") => Color32::WHITE,
        (2, "Background") => Color32::from_rgb(33, 40, 48),
        (3, "Background") => Color32::from_rgb(158, 158, 158),
        (4, "Command history background") => Color32::from_rgb(200, 200, 200),
        (_, "Crosshairs") => t.crosshair,
        (_, "2d Autosnap marker") => t.snap,
        (_, "Drafting tool tip background") => Color32::from_gray(170),
        (_, "Drafting tool tip") => Color32::BLACK,
        (_, e) if e.contains("background") => Color32::WHITE,
        (_, e) if e.contains("text") || e.contains("keyword") => Color32::BLACK,
        _ => Color32::WHITE,
    }
}

/// "33,40,48" or a colour's name.
fn color_text(c: Color32) -> String {
    for (label, aci) in super::acad::NAMED_ACI {
        if win32::aci(aci) == c {
            return crate::i18n::t(label).to_string();
        }
    }
    format!("{},{},{}", c.r(), c.g(), c.b())
}

/// Drawing Window Colors.
fn colors(app: &CadApp, ctx: &egui::Context, st: &mut State, e: &mut Edits) -> Option<bool> {
    let mut out = None;
    let ctxi = st.color_context.min(CONTEXTS.len() - 1);
    let elements = CONTEXTS[ctxi].1;
    let eli = st.color_element.min(elements.len() - 1);
    let element = elements[eli];
    let current = element_color(app, ctxi, element);
    let mut set: Option<Option<Color32>> = None;
    let shown = win32::window(ctx, "window_colors", crate::tl!("Drawing Window Colors"), vec2(840.0, 785.0), |d| {
        d.offset(41.0, 7.0);
        d.text(58.0, 67.0, crate::tl!("Context:"), true);
        let names: Vec<&str> = CONTEXTS.iter().map(|(n, _)| *n).collect();
        if let Some(i) = list(d, [58.0, 81.0, 301.0, 232.0], "Context", &names, ctxi) {
            st.color_context = i;
            st.color_element = 0;
        }
        d.text(321.0, 67.0, crate::tl!("Interface element:"), true);
        if let Some(i) = list(d, [321.0, 81.0, 600.0, 372.0], "Interface element", elements, eli) {
            st.color_element = i;
        }
        d.text(621.0, 67.0, crate::tl!("Color:"), true);
        let mut items = vec![color_text(current)];
        let named = super::acad::NAMED_ACI;
        items.extend(named.iter().map(|(l, _)| crate::i18n::t(l).to_string()));
        items.push(crate::tl!("Select Color...").to_string());
        let paint = |p: &egui::Painter, s: Rect, i: usize| {
            if i + 1 == items.len() {
                return;
            }
            let c = if i == 0 { current } else { win32::aci(named[i - 1].1) };
            p.rect_filled(s, 0.0, c);
            p.rect_stroke(s, 0.0, Stroke::new(1.0, Color32::from_gray(70)), egui::StrokeKind::Inside);
        };
        match d.combo([621.0, 81.0, 863.0, 111.0], crate::tl!("Color"), &items[0], &items, true, Some(&paint)) {
            Some(i) if i + 1 == items.len() => st.color_pick = Some([current.r(), current.g(), current.b()]),
            Some(i) if i > 0 => set = Some(Some(win32::aci(named[i - 1].1))),
            _ => {}
        }
        d.check(623.0, 129.0, crate::tl!("Tint for X, Y"), &mut false, false);
        if d.button([621.0, 160.0, 862.0, 193.0], crate::tl!("Restore current element"), true, false) {
            set = Some(None);
        }
        if d.button([621.0, 208.0, 864.0, 241.0], crate::tl!("Restore current context"), true, false) {
            restore(app, e, Some(ctxi));
        }
        if d.button([621.0, 255.0, 864.0, 288.0], crate::tl!("Restore all contexts"), true, false) {
            restore(app, e, None);
        }
        if d.button([621.0, 338.0, 864.0, 371.0], crate::tl!("Restore classic colors"), true, false) {
            restore(app, e, None);
            e.changes.insert("modelBackground".into(), json!("#000000"));
        }
        d.text(60.0, 381.0, crate::tl!("Preview:"), true);
        let r = d.r(58.0, 394.0, 600.0, 723.0);
        colors_preview(app, d.ui, r, ctxi);
        buttons(d, (crate::tl!("Apply && Close"), [450.0, 747.0, 601.0, 778.0]), [615.0, 747.0, 735.0, 778.0], [746.0, 747.0, 865.0, 778.0])
    });
    if let Some((b, closed)) = shown {
        out = if closed { Some(false) } else { b };
    }
    if let Some(rgb) = st.color_pick.as_mut() {
        let mut keep = None;
        let mut c = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
        let shown = win32::window(ctx, "select_color", crate::tl!("Select Color"), vec2(420.0, 470.0), |d| {
            let r = d.r(20.0, 60.0, 400.0, 400.0);
            let mut child = d.ui.new_child(egui::UiBuilder::new().max_rect(r));
            egui::color_picker::color_picker_color32(&mut child, &mut c, egui::color_picker::Alpha::Opaque);
            if d.button([180.0, 420.0, 290.0, 452.0], "OK", true, true) {
                keep = Some(true);
            }
            if d.button([300.0, 420.0, 410.0, 452.0], crate::tl!("Cancel"), true, false) {
                keep = Some(false);
            }
        });
        *rgb = [c.r(), c.g(), c.b()];
        let closed = shown.is_some_and(|(_, x)| x);
        match keep {
            Some(true) => {
                set = Some(Some(c));
                st.color_pick = None;
            }
            Some(false) => st.color_pick = None,
            None if closed => st.color_pick = None,
            None => {}
        }
    }
    if let Some(c) = set {
        match color_key(ctxi, element) {
            Some(key) => {
                e.changes.insert(key.into(), c.map_or(Value::Null, |c| json!(super::hex(c))));
            }
            None => e.extras.push((format!("WINCOLOR:{ctxi}:{element}"), c.map_or(Value::Null, |c| json!(super::hex(c))))),
        }
    }
    out
}

/// Restore one context's colours (or every context's).
fn restore(app: &CadApp, e: &mut Edits, only: Option<usize>) {
    for (i, (_, elements)) in CONTEXTS.iter().enumerate() {
        if only.is_some_and(|o| o != i) {
            continue;
        }
        for el in *elements {
            match color_key(i, el) {
                Some(key) => {
                    e.changes.insert(key.into(), Value::Null);
                }
                None => {
                    let key = format!("WINCOLOR:{i}:{el}");
                    if extra(app, &key).is_some() {
                        e.extras.push((key, Value::Null));
                    }
                }
            }
        }
    }
}

/// The preview under Drawing Window Colors: the drawing area (or command line) in the chosen
/// context's colours.
fn colors_preview(app: &CadApp, ui: &egui::Ui, r: Rect, context: usize) {
    let p = ui.painter();
    if context == 4 {
        let split = r.top() + r.height() * 0.7;
        let top = Rect::from_min_max(r.min, pos2(r.right(), split));
        let bottom = Rect::from_min_max(pos2(r.left(), split), r.max);
        p.rect_filled(top, 0.0, element_color(app, 4, "Command history background"));
        p.rect_filled(bottom, 0.0, element_color(app, 4, "Active prompt background"));
        p.text(top.center(), Align2::CENTER_CENTER, "Command:", FontId::monospace(13.0), element_color(app, 4, "Command history text"));
        p.text(bottom.center(), Align2::CENTER_CENTER, "Command:", FontId::monospace(13.0), element_color(app, 4, "Active prompt text"));
        return;
    }
    let bg = element_color(app, context, "Background");
    p.rect_filled(r, 0.0, bg);
    if context == 5 {
        return;
    }
    let grid = element_color(app, context, "Grid minor lines").gamma_multiply(0.35);
    for i in 1..12 {
        let y = r.top() + r.height() * (0.3 + 0.7 * (i as f32 / 12.0).powf(1.6));
        p.line_segment([pos2(r.left(), y), pos2(r.right(), y)], Stroke::new(1.0, grid));
    }
    let c = pos2(r.left() + r.width() * 0.2, r.top() + r.height() * 0.75);
    let cross = element_color(app, context, "Crosshairs");
    p.line_segment([c - vec2(30.0, 0.0), c + vec2(30.0, 0.0)], Stroke::new(1.0, cross));
    p.line_segment([c - vec2(0.0, 30.0), c + vec2(0.0, 30.0)], Stroke::new(1.0, cross));
    p.rect_stroke(Rect::from_center_size(c, vec2(5.0, 5.0)), 0.0, Stroke::new(1.0, cross), egui::StrokeKind::Middle);
    let marker = Rect::from_center_size(pos2(r.left() + r.width() * 0.2, r.top() + r.height() * 0.2), vec2(9.0, 9.0));
    p.rect_stroke(marker, 0.0, Stroke::new(2.0, element_color(app, context, "2d Autosnap marker")), egui::StrokeKind::Middle);
    let cube = Rect::from_center_size(pos2(r.left() + r.width() * 0.62, r.top() + r.height() * 0.6), vec2(44.0, 40.0));
    p.rect_filled(cube, 0.0, if context == 1 || context == 3 { Color32::BLACK } else { Color32::from_gray(225) });
    let tip = Rect::from_center_size(pos2(r.left() + r.width() * 0.2, r.bottom() - 14.0), vec2(48.0, 16.0));
    p.rect_filled(tip, 0.0, element_color(app, context, "Drafting tool tip background"));
    p.text(tip.center(), Align2::CENTER_CENTER, "28.2280", FontId::proportional(11.0), element_color(app, context, "Drafting tool tip"));
}

/// A white list box with `items`, `selected` highlighted; returns the clicked item.
fn list(d: &mut Dlg<'_>, r: [f32; 4], name: &str, items: &[&str], selected: usize) -> Option<usize> {
    let rect = d.r(r[0], r[1], r[2], r[3]);
    let p = d.ui.painter().clone();
    p.rect_filled(rect, 0.0, Color32::WHITE);
    p.rect_stroke(rect, 0.0, Stroke::new(1.0, Color32::from_rgb(0x82, 0x87, 0x90)), egui::StrokeKind::Inside);
    let mut out = None;
    let mut y = rect.top() + 2.0;
    for (i, item) in items.iter().enumerate() {
        let row = Rect::from_min_size(pos2(rect.left() + 2.0, y), vec2(rect.width() - 4.0, 12.7));
        if row.bottom() > rect.bottom() {
            break;
        }
        let resp = d.ui.interact(row, d.id((name, "item", i)), Sense::click());
        let text = crate::i18n::t(item);
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::ListBoxOption, true, i == selected, text));
        let color = if i == selected {
            p.rect_filled(row, 0.0, win32::SELECT);
            Color32::WHITE
        } else {
            Color32::BLACK
        };
        p.text(pos2(row.left() + 1.0, row.center().y), Align2::LEFT_CENTER, text, FontId::proportional(win32::FONT), color);
        if resp.clicked() {
            out = Some(i);
        }
        y += 12.7;
    }
    out
}

/// Command Line Window Font (Options ▸ Display ▸ Fonts...).
fn fonts(app: &CadApp, ctx: &egui::Context, e: &mut Edits) -> Option<bool> {
    let font = extra_str(app, "CMDFONT", "Consolas");
    let style = extra_num(app, "CMDFONTSTYLE", 0.0) as usize;
    let size = extra_num(app, "CMDFONTSIZE", 10.0);
    let shown = win32::window(ctx, "cmdline_font", crate::tl!("Command Line Window Font"), vec2(680.0, 355.0), |d| {
        d.offset(10.0, 25.0);
        d.text(27.0, 87.0, crate::tl!("Font:"), true);
        d.text(282.0, 87.0, crate::tl!("Font Style:"), true);
        d.text(460.0, 87.0, crate::tl!("Size:"), true);
        let families = ["Consolas", "Courier New", "Lucida Console", "Monospace"];
        let mut f = font.clone();
        d.edit([27.0, 99.0, 261.0, 126.0], &mut f, "Font", false);
        if let Some(i) = list(d, [27.0, 128.0, 261.0, 230.0], "Font list", &families, families.iter().position(|x| *x == font).unwrap_or(usize::MAX))
        {
            e.extras.push(("CMDFONT".into(), json!(families[i])));
        }
        let styles = ["Regular", "Italic", "Bold", "Bold Italic"];
        let mut s = crate::i18n::t(styles[style.min(3)]).to_string();
        d.edit([282.0, 99.0, 440.0, 126.0], &mut s, "Font Style", false);
        if let Some(i) = list(d, [282.0, 128.0, 440.0, 230.0], "Font style list", &styles, style) {
            e.extras.push(("CMDFONTSTYLE".into(), json!(i)));
        }
        if let Some(t) = field(d, [460.0, 99.0, 538.0, 126.0], "Size", &format!("{size}"), true)
            && let Ok(v) = t.parse::<f64>()
            && (6.0..=72.0).contains(&v)
        {
            e.extras.push(("CMDFONTSIZE".into(), json!(v)));
        }
        let sizes = ["8", "9", "10", "11", "12", "14", "16", "18", "20", "22", "24", "26", "28", "36", "48", "72"];
        let at = sizes.iter().position(|x| x.parse::<f64>().ok() == Some(size)).unwrap_or(usize::MAX);
        if let Some(i) = list(d, [460.0, 128.0, 538.0, 230.0], "Size list", &sizes, at) {
            e.extras.push(("CMDFONTSIZE".into(), json!(sizes[i].parse::<f64>().unwrap_or(10.0))));
        }
        d.group(27.0, 259.0, 448.0, 372.0, crate::tl!("Sample Command Line Font"));
        let r = d.r(27.0, 280.0, 448.0, 360.0);
        d.ui.painter().text(r.center(), Align2::CENTER_CENTER, "AaBbYyZz", FontId::monospace((size as f32) * 1.3), Color32::BLACK);
        let mut out = None;
        if d.button([487.0, 284.0, 647.0, 315.0], crate::tl!("Apply && Close"), true, true) {
            out = Some(true);
        }
        if d.button([487.0, 334.0, 647.0, 365.0], crate::tl!("Cancel"), true, false) {
            out = Some(false);
        }
        out
    });
    shown.and_then(|(b, closed)| if closed { Some(false) } else { b })
}

/// Grip Colors (Options ▸ Selection).
fn grip_colors(app: &CadApp, ctx: &egui::Context, e: &mut Edits) -> Option<bool> {
    let shown = win32::window(ctx, "grip_colors", crate::tl!("Grip Colors"), vec2(602.0, 382.0), |d| {
        d.offset(81.0, 8.0);
        d.group(111.0, 82.0, 646.0, 296.0, crate::tl!("Settings"));
        for (x, y, r, label, key, default) in [
            (151.0, 120.0, [146.0, 141.0, 360.0, 170.0], crate::tl!("Unselected grip color:"), "GRIPCOLOR", 150.0),
            (401.0, 120.0, [396.0, 141.0, 610.0, 170.0], crate::tl!("Hover grip color:"), "GRIPHOVER", 11.0),
            (151.0, 220.0, [146.0, 236.0, 360.0, 265.0], crate::tl!("Selected grip color:"), "GRIPHOT", 12.0),
            (401.0, 220.0, [396.0, 236.0, 610.0, 265.0], crate::tl!("Grip contour color:"), "GRIPCONTOUR", 251.0),
        ] {
            d.text(x, y, label, true);
            if let Some(a) = aci_combo(d, r, label, extra_num(app, key, default) as u8) {
                e.extras.push((key.into(), json!(a)));
            }
        }
        buttons(d, ("OK", [228.0, 332.0, 339.0, 363.0]), [379.0, 332.0, 490.0, 363.0], [532.0, 332.0, 643.0, 363.0])
    });
    shown.and_then(|(b, closed)| if closed { Some(false) } else { b })
}

/// Visual Effect Settings (Options ▸ Selection).
fn visual_effects(app: &CadApp, ctx: &egui::Context, e: &mut Edits) -> Option<bool> {
    let s = &app.session.settings;
    let mut ch = Map::new();
    let shown = win32::window(ctx, "visual_effects", crate::tl!("Visual Effect Settings"), vec2(860.0, 648.0), |d| {
        d.offset(1.0, 15.0);
        d.group(21.0, 87.0, 418.0, 325.0, crate::tl!("Selection Area Effect"));
        let img = d.r(51.0, 107.0, 281.0, 253.0);
        area_picture(d.ui.painter(), img, s);
        let mut area = s.selectionarea;
        if d.check(42.0, 301.0, crate::tl!("Indicate selection area"), &mut area, true) {
            ch.insert("SELECTIONAREA".into(), json!(i32::from(area)));
        }
        d.text(42.0, 347.0, crate::tl!("Window selection color:"), area);
        if let Some(a) = aci_combo(d, [42.0, 367.0, 276.0, 397.0], crate::tl!("Window selection color"), s.windowareacolor) {
            ch.insert("WINDOWAREACOLOR".into(), json!(a));
        }
        d.text(42.0, 429.0, crate::tl!("Crossing selection color:"), area);
        if let Some(a) = aci_combo(d, [42.0, 447.0, 276.0, 477.0], crate::tl!("Crossing selection color"), s.crossingareacolor) {
            ch.insert("CROSSINGAREACOLOR".into(), json!(a));
        }
        d.text(42.0, 514.0, crate::tl!("Selection area opacity:"), area);
        let op = f64::from(s.selectionareaopacity);
        if let Some(v) = super::acad::number(d, [42.0, 537.0, 105.0, 571.0], "Selection area opacity", op, 0, 0.0..=100.0, area) {
            ch.insert("SELECTIONAREAOPACITY".into(), json!(v));
        }
        let mut o = op as f32;
        if d.slider(138.0, 397.0, 555.0, crate::tl!("Selection area opacity"), &mut o, 0.0..=100.0) {
            ch.insert("SELECTIONAREAOPACITY".into(), json!(o));
        }
        d.group(453.0, 87.0, 823.0, 376.0, crate::tl!("Selection Preview Filter"));
        d.text(480.0, 127.0, crate::tl!("Exclude:"), true);
        for (y, bit, label) in [
            (165.0, 1u8, crate::tl!("Objects on locked layers")),
            (201.0, 2, crate::tl!("Xrefs")),
            (236.0, 4, crate::tl!("Tables")),
            (271.0, 32, crate::tl!("Groups")),
            (306.0, 8, crate::tl!("Multiline text")),
            (341.0, 16, crate::tl!("Hatches")),
        ] {
            let mut on = s.previewfilter & bit != 0;
            if d.check(480.0, y, label, &mut on, true) {
                let v = if on { s.previewfilter | bit } else { s.previewfilter & !bit };
                ch.insert("PREVIEWFILTER".into(), json!(v));
            }
        }
        buttons(d, ("OK", [430.0, 613.0, 541.0, 645.0]), [589.0, 613.0, 700.0, 645.0], [736.0, 613.0, 847.0, 645.0])
    });
    e.changes.extend(ch);
    shown.and_then(|(b, closed)| if closed { Some(false) } else { b })
}

/// The Selection Area Effect picture: a window selection and a crossing selection over a few
/// shapes, in the chosen colours.
fn area_picture(p: &egui::Painter, r: Rect, s: &cadcraft_engine::Settings) {
    p.rect_filled(r, 0.0, Color32::BLACK);
    let alpha = (f32::from(s.selectionareaopacity) / 100.0 * 255.0) as u8;
    let fill = |aci: u8| {
        let c = win32::aci(aci);
        Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), alpha.max(40))
    };
    let green = Color32::from_rgb(0x30, 0xE0, 0x30);
    let yellow = Color32::from_rgb(0xE0, 0xE0, 0x30);
    p.line_segment([pos2(r.left(), r.top() + r.height() * 0.8), pos2(r.right(), r.top() + r.height() * 0.8)], Stroke::new(1.0, green));
    p.line_segment(
        [pos2(r.left() + r.width() * 0.2, r.top()), pos2(r.left() + r.width() * 0.2, r.bottom())],
        Stroke::new(1.0, Color32::from_gray(200)),
    );
    let frame = Rect::from_min_max(pos2(r.left() + r.width() * 0.43, r.top() + 6.0), pos2(r.right() - 4.0, r.bottom() - 20.0));
    p.rect_stroke(frame, 0.0, Stroke::new(1.0, Color32::from_rgb(0xD0, 0x20, 0x30)), egui::StrokeKind::Middle);
    for (fx, fy) in [(0.6, 0.25), (0.92, 0.25), (0.6, 0.65), (0.92, 0.65)] {
        p.circle_stroke(pos2(r.left() + r.width() * fx, r.top() + r.height() * fy), r.height() * 0.15, Stroke::new(1.0, yellow));
    }
    let window =
        Rect::from_min_max(pos2(r.left() + 9.0, r.top() + r.height() * 0.23), pos2(r.left() + r.width() * 0.36, r.top() + r.height() * 0.77));
    if s.selectionarea {
        p.rect_filled(window, 0.0, fill(s.windowareacolor));
    }
    p.extend(egui::Shape::dashed_line(
        &[window.left_top(), window.right_top(), window.right_bottom(), window.left_bottom(), window.left_top()],
        Stroke::new(1.0, Color32::WHITE),
        3.0,
        2.0,
    ));
    let crossing =
        Rect::from_min_max(pos2(r.left() + r.width() * 0.59, r.top() + 10.0), pos2(r.left() + r.width() * 0.9, r.top() + r.height() * 0.65));
    if s.selectionarea {
        p.rect_filled(crossing, 0.0, fill(s.crossingareacolor));
    }
    p.rect_stroke(crossing, 0.0, Stroke::new(1.0, Color32::WHITE), egui::StrokeKind::Middle);
}

/// Ribbon Contextual Tab State Options (Options ▸ Selection ▸ Contextual Tab States...).
fn contextual_tabs(app: &CadApp, ctx: &egui::Context, e: &mut Edits) -> Option<bool> {
    let shown = win32::window(ctx, "contextual_tabs", crate::tl!("Ribbon Contextual Tab State Options"), vec2(753.0, 224.0), |d| {
        d.offset(55.0, 148.0);
        super::acad::extra_check(
            app,
            d,
            e,
            (80.0, 227.0),
            crate::tl!("Retain pickfirst selections when commands are invoked from a contextual tab"),
            "RIBBONRETAINPICK",
            true,
        );
        super::acad::extra_field(app, d, e, [80.0, 253.0, 147.0, 286.0], "RIBBONSELECTLIMIT", "2500");
        d.text(164.0, 270.0, crate::tl!("Object selection maximum for contextual tab display"), true);
        buttons(d, ("OK", [435.0, 307.0, 546.0, 338.0]), [555.0, 307.0, 666.0, 338.0], [674.0, 307.0, 785.0, 338.0])
    });
    shown.and_then(|(b, closed)| if closed { Some(false) } else { b })
}

/// Options ▸ Open and Save ▸ Digital Signatures...: CADCraft has no drawing signing, so it says so.
fn signatures(ctx: &egui::Context) -> Option<bool> {
    let shown = win32::window(ctx, "digital_signatures", crate::tl!("Digital Signatures"), vec2(560.0, 330.0), |d| {
        let head = d.r(30.0, 60.0, 540.0, 110.0);
        d.ui.painter().text(
            head.left_center(),
            Align2::LEFT_CENTER,
            crate::tl!("No digital ID was found on this computer."),
            FontId::proportional(14.0),
            Color32::from_rgb(0x00, 0x33, 0x99),
        );
        let body = d.r(30.0, 120.0, 530.0, 250.0);
        let galley = d.ui.fonts_mut(|f| {
            f.layout(
                crate::tl!("Signing a drawing needs a digital ID: a certificate issued by a certification authority. CADCraft cannot sign drawings or check signatures yet.").to_string(),
                FontId::proportional(win32::FONT),
                Color32::BLACK,
                body.width(),
            )
        });
        d.ui.painter().galley(body.min, galley, Color32::BLACK);
        d.button([420.0, 280.0, 530.0, 312.0], "OK", true, true).then_some(true)
    });
    shown.and_then(|(b, closed)| if closed { Some(true) } else { b })
}

/// Right-Click Customization (Options ▸ User Preferences).
fn right_click(app: &CadApp, ctx: &egui::Context, e: &mut Edits) -> Option<bool> {
    let mut open = true;
    super::settings::right_click_window(&app.options, ctx, &mut open, &mut e.changes);
    (!open).then_some(true)
}
