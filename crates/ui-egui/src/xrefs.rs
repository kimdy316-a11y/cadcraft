//! The External References palette: the drawing's xrefs with their status, type and path, and
//! Attach, Reload, Unload, Detach, Bind, Path and Open. A thin view over the engine's XREF
//! commands (`xref`, `-xref`, `xattach`, `xopen`): it reads the drawing and acts through
//! [`CadApp::run`] / [`CadApp::start`].

use serde_json::{Value, json};

use crate::docking::Panel;
use crate::{CadApp, Pick};

/// XREF typed or chosen from a menu opens this palette; XATTACH there asks for the file first
/// (with the host's file picker, where there is one). JSON calls (with parameters) run the
/// engine's commands as they are.
pub fn route(app: &mut CadApp, id: &str, params: &Value) -> Option<Result<Value, String>> {
    if !params.is_null() {
        return None;
    }
    match cadcraft_engine::cmd::resolve_alias(id).as_str() {
        "xref" => Some(open_palette(app)),
        "xattach" => {
            app.services.pick_open.as_ref()?;
            let was_prompting = app.session.prompting();
            app.pick_then(Pick::Open, move |app, picked| {
                let path = relative_to_host(app, &picked);
                app.start_after_pick("xattach", was_prompting)?;
                // Submit the picked filename as literal text, not through the command line: a
                // path is attacker-controlled (the file picker returns whatever the user
                // selected), and `cmdline` interprets command syntax, so a name like `'closeall`
                // would run an engine command instead of naming the file (CWE-74).
                app.session.input(cadcraft_engine::Input::Text(path)).map_err(|e| e.to_string())?;
                Ok(Value::Null)
            })
        }
        _ => None,
    }
}

/// Show the palette. The first time it opens floating over the drawing, as AutoCAD's does (drag
/// it to a side of the window to dock it there); after that it comes back where it was.
fn open_palette(app: &mut CadApp) -> Result<Value, String> {
    let r = crate::docking::command(app, false, &json!({ "operation": "open", "panel": Panel::ExternalRefs.id() }))?;
    if app.ui.xref_floated {
        return Ok(r);
    }
    app.ui.xref_floated = true;
    crate::docking::command(app, false, &json!({ "operation": "float", "panel": Panel::ExternalRefs.id(), "rect": [420.0, 160.0, 560.0, 620.0] }))
}

/// Close the palette: Window ▸ Reference Manager while it is open, as Window ▸ QuickCalc closes
/// QuickCalc (#2273).
pub(crate) fn close_palette(app: &mut CadApp) -> Result<Value, String> {
    crate::docking::command(app, false, &json!({ "operation": "close", "panel": Panel::ExternalRefs.id() }))
}

/// A picked file inside the host drawing's folder is attached by its relative path, so the
/// project folder can move.
fn relative_to_host(app: &CadApp, picked: &str) -> String {
    let host = app.session.state().ok().and_then(|st| st.path.clone());
    let dir = host.as_deref().and_then(|h| std::path::Path::new(h).parent());
    match dir.and_then(|d| std::path::Path::new(picked).strip_prefix(d).ok()) {
        Some(rel) if !rel.as_os_str().is_empty() => rel.to_string_lossy().into_owned(),
        _ => picked.to_string(),
    }
}

/// One file reference as the palette lists it: the current drawing first, then its xrefs.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Row {
    pub name: String,
    pub status: String,
    pub overlay: bool,
    pub path: String,
    pub found: Option<String>,
    /// The file's size in KB and its date (yyyy-mm-dd), where it was found.
    pub size: Option<u64>,
    pub date: Option<String>,
}

impl Row {
    fn missing(&self) -> bool {
        matches!(self.status.as_str(), "Not Found" | "Unresolved")
    }
}

/// A file's size (KB) and modification date.
fn file_facts(path: Option<&str>) -> (Option<u64>, Option<String>) {
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(m) = path.and_then(|p| std::fs::metadata(p).ok()) {
        let date = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| {
            let days = i64::try_from(d.as_secs() / 86_400).unwrap_or(0);
            civil_date(days)
        });
        return (Some(m.len().div_ceil(1024)), date);
    }
    let _ = path;
    (None, None)
}

/// The yyyy-mm-dd of `days` after 1970-01-01 (proleptic Gregorian).
fn civil_date(days: i64) -> String {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

/// The xrefs of the active drawing, from the engine's XREF list (cached per drawing revision).
fn rows(app: &mut CadApp, ctx: &egui::Context) -> Vec<Row> {
    let Ok(st) = app.session.state() else { return Vec::new() };
    let key = (st.uid, st.revision);
    let id = egui::Id::unique("xref-rows");
    if let Some((k, rows)) = ctx.data(|d| d.get_temp::<((u64, u64), Vec<Row>)>(id))
        && k == key
    {
        return rows;
    }
    let listed = app.session.execute("xref", &json!({})).ok();
    let rows: Vec<Row> = listed
        .as_ref()
        .and_then(|r| r["xrefs"].as_array())
        .map(|a| {
            a.iter()
                .map(|x| {
                    let found = x["foundAt"].as_str().map(str::to_string);
                    let (size, date) = file_facts(found.as_deref());
                    Row {
                        name: x["name"].as_str().unwrap_or("").to_string(),
                        status: x["status"].as_str().unwrap_or("").to_string(),
                        overlay: x["type"] == "Overlay",
                        path: x["path"].as_str().unwrap_or("").to_string(),
                        found,
                        size,
                        date,
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    ctx.data_mut(|d| d.insert_temp(id, (key, rows.clone())));
    rows
}

/// What a click in the palette asks for, run once the palette is drawn.
enum Act {
    Start(&'static str),
    Run(&'static str, Value),
    /// Attach a file of this kind: pick it, then the Attach External Reference dialog.
    Attach,
    Bind(Vec<String>),
    /// Change Path Type for the selected references: Make Absolute, Make Relative, Remove Path.
    PathType(&'static str),
    /// Select New Path...: pick the file the reference is now at.
    Relink(String),
    Close,
}

/// The palette's own state: the selected references, the sort, the Missing filter and whether
/// the details show the preview.
#[derive(Clone, Default)]
struct State {
    selected: Vec<String>,
    descending: bool,
    missing_only: bool,
    preview: bool,
    hide_details: bool,
    tree: bool,
}

fn state_id() -> egui::Id {
    egui::Id::unique("xref-palette-state")
}

/// A toolbar button: `paint` draws its picture; true when clicked.
fn tool(ui: &mut egui::Ui, name: &str, enabled: bool, paint: impl FnOnce(&egui::Painter, egui::Rect, bool)) -> egui::Response {
    let t = crate::theme::Tokens::get();
    let (r, resp) = ui.allocate_exact_size(egui::vec2(24.0, 24.0), if enabled { egui::Sense::click() } else { egui::Sense::hover() });
    if enabled && resp.hovered() {
        ui.painter().rect_filled(r, 3.0, t.control_hover.gamma_multiply(0.6));
    }
    paint(ui.painter(), r.shrink(3.0), enabled);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, crate::i18n::t(name)));
    resp.on_hover_text(crate::i18n::t(name))
}

/// A toolbar drop-down's arrow beside its button; the popup lists `items` (label, enabled).
fn arrow_menu(ui: &mut egui::Ui, name: &str, items: &[(&'static str, bool)]) -> Option<&'static str> {
    let t = crate::theme::Tokens::get();
    let (r, resp) = ui.allocate_exact_size(egui::vec2(14.0, 24.0), egui::Sense::click());
    let c = r.center();
    ui.painter().add(egui::Shape::convex_polygon(
        vec![egui::pos2(c.x - 4.0, c.y - 2.0), egui::pos2(c.x + 4.0, c.y - 2.0), egui::pos2(c.x, c.y + 2.5)],
        t.text_dim,
        egui::Stroke::NONE,
    ));
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, crate::i18n::t(name)));
    let mut out = None;
    egui::Popup::menu(&resp).show(|ui| {
        for (label, enabled) in items {
            if ui.add_enabled(*enabled, egui::Button::new(crate::i18n::t(label))).clicked() {
                out = Some(*label);
                ui.close();
            }
        }
    });
    out
}

/// The attach button's picture: a sheet with a paper clip.
fn paint_attach(p: &egui::Painter, r: egui::Rect, enabled: bool) {
    let c = if enabled { egui::Color32::from_rgb(120, 170, 230) } else { egui::Color32::from_gray(110) };
    let sheet = egui::Rect::from_min_max(egui::pos2(r.left() + 3.0, r.top()), egui::pos2(r.right() - 2.0, r.bottom()));
    p.rect_filled(sheet, 1.0, c);
    p.rect_filled(egui::Rect::from_min_max(egui::pos2(sheet.left(), sheet.center().y), sheet.max), 0.0, egui::Color32::from_rgb(240, 190, 60));
    p.line_segment(
        [egui::pos2(r.left() + 2.0, r.top() + 2.0), egui::pos2(r.left() + 2.0, r.bottom() - 4.0)],
        egui::Stroke::new(1.5, egui::Color32::WHITE),
    );
}

/// The reload button's picture: two green arrows in a circle.
fn paint_reload(p: &egui::Painter, r: egui::Rect, enabled: bool) {
    let c = if enabled { egui::Color32::from_rgb(70, 200, 110) } else { egui::Color32::from_gray(110) };
    let ctr = r.center();
    let rad = r.width() * 0.4;
    let arc = |from: f32, to: f32| -> Vec<egui::Pos2> {
        (0..=10).map(|i| from + (to - from) * i as f32 / 10.0).map(|a| ctr + egui::vec2(a.cos(), a.sin()) * rad).collect()
    };
    p.add(egui::Shape::line(arc(0.3, 2.8), egui::Stroke::new(2.2, c)));
    p.add(egui::Shape::line(arc(3.4, 5.9), egui::Stroke::new(2.2, c)));
    let tip = |a: f32| ctr + egui::vec2(a.cos(), a.sin()) * rad;
    p.circle_filled(tip(2.8), 2.2, c);
    p.circle_filled(tip(5.9), 2.2, c);
}

/// The change path button's picture: a folder with a pencil.
fn paint_path(p: &egui::Painter, r: egui::Rect, enabled: bool) {
    let c = if enabled { egui::Color32::from_gray(190) } else { egui::Color32::from_gray(110) };
    p.rect_filled(egui::Rect::from_min_max(egui::pos2(r.left(), r.top() + 5.0), egui::pos2(r.right() - 4.0, r.bottom() - 2.0)), 1.0, c);
    p.rect_filled(egui::Rect::from_min_max(egui::pos2(r.left(), r.top() + 3.0), egui::pos2(r.left() + 7.0, r.top() + 6.0)), 1.0, c);
}

/// The help button's picture: a question mark in a circle.
fn paint_help(p: &egui::Painter, r: egui::Rect, _enabled: bool) {
    p.circle_filled(r.center(), r.width() * 0.45, egui::Color32::from_gray(170));
    p.text(r.center(), egui::Align2::CENTER_CENTER, "?", egui::FontId::proportional(13.0), egui::Color32::from_gray(40));
}

/// The palette body, as AutoCAD's External References palette lays it out: the toolbar (Attach,
/// Refresh/Reload, Change Path and Help, each with its list) and the Missing switch, the File
/// References list (Reference Name, Status, Size, Type, Date, Saved Path; the current drawing
/// first), and the Details pane under its divider.
pub fn section(app: &mut CadApp, ui: &mut egui::Ui) {
    let t = crate::theme::Tokens::get();
    let ctx = ui.ctx().clone();
    let all = rows(app, &ctx);
    let current = app
        .session
        .state()
        .ok()
        .map(|st| std::path::Path::new(&st.title).file_stem().map_or_else(|| st.title.clone(), |s| s.to_string_lossy().into_owned()))
        .unwrap_or_default();
    let mut st = ctx.data(|d| d.get_temp::<State>(state_id())).unwrap_or_default();
    st.selected.retain(|n| all.iter().any(|r| &r.name == n));
    let missing = all.iter().filter(|r| r.missing()).count();
    let mut shown: Vec<&Row> = all.iter().filter(|r| !st.missing_only || r.missing()).collect();
    shown.sort_by_key(|r| r.name.to_lowercase());
    if st.descending {
        shown.reverse();
    }
    ui.add_space(4.0);
    let mut act = toolbar(app, ui, &all, &mut st, missing);
    ui.add_space(4.0);
    // The File References pane.
    file_references_header(ui, &mut st);
    let cols: [(&str, f32); 6] = [("Reference Name", 0.24), ("Status", 0.15), ("Size", 0.12), ("Type", 0.13), ("Date", 0.16), ("Saved Path", 0.20)];
    let w = ui.available_width();
    let x_of = |i: usize, left: f32| left + cols[..i].iter().map(|(_, f)| f * w).sum::<f32>();
    let (hrow, _) = ui.allocate_exact_size(egui::vec2(w, 22.0), egui::Sense::hover());
    ui.painter().rect_filled(hrow, 0.0, t.panel);
    for (i, (name, _)) in cols.iter().enumerate() {
        let x = x_of(i, hrow.left());
        ui.painter().text(
            egui::pos2(x + 8.0, hrow.center().y),
            egui::Align2::LEFT_CENTER,
            crate::i18n::t(name),
            egui::FontId::proportional(13.0),
            t.text,
        );
        if i > 0 {
            ui.painter().line_segment([egui::pos2(x, hrow.top() + 3.0), egui::pos2(x, hrow.bottom() - 3.0)], egui::Stroke::new(1.0, t.border));
        }
    }
    // Reference Name sorts (the arrow shows which way); a click turns it round.
    let sort = ui.interact(
        egui::Rect::from_min_max(hrow.min, egui::pos2(x_of(1, hrow.left()), hrow.bottom())),
        ui.scope_id().with("xref-sort"),
        egui::Sense::click(),
    );
    let ax = x_of(1, hrow.left()) - 14.0;
    let c = egui::pos2(ax, hrow.center().y);
    let tri = if st.descending {
        vec![egui::pos2(c.x - 4.0, c.y - 2.0), egui::pos2(c.x + 4.0, c.y - 2.0), egui::pos2(c.x, c.y + 2.5)]
    } else {
        vec![egui::pos2(c.x - 4.0, c.y + 2.0), egui::pos2(c.x + 4.0, c.y + 2.0), egui::pos2(c.x, c.y - 2.5)]
    };
    ui.painter().add(egui::Shape::convex_polygon(tri, t.text_dim, egui::Stroke::NONE));
    if sort.clicked() {
        st.descending = !st.descending;
    }
    let list_h = (ui.available_height() * 0.5).clamp(120.0, 420.0);
    let (list, list_resp) = ui.allocate_exact_size(egui::vec2(w, list_h), egui::Sense::click());
    ui.painter().rect_filled(list, 0.0, t.panel);
    let row_h = 22.0;
    // The current drawing first (Opened, Current), then the references.
    let mut y = list.top() + 2.0;
    let cell = |ui: &egui::Ui, i: usize, y: f32, text: &str, color: egui::Color32| {
        let x = x_of(i, list.left());
        let max = cols[i].1 * w - 10.0;
        let mut job = egui::text::LayoutJob::simple_singleline(text.to_string(), egui::FontId::proportional(13.0), color);
        job.wrap = egui::text::TextWrapping::truncate_at_width(max);
        let g = ui.painter().layout_job(job);
        ui.painter().galley(egui::pos2(x + 8.0, y + row_h / 2.0 - g.size().y / 2.0), g, color);
    };
    let icon = |ui: &egui::Ui, y: f32, missing: bool| {
        let r = egui::Rect::from_min_size(egui::pos2(list.left() + 4.0, y + 3.0), egui::vec2(16.0, 16.0));
        paint_attach(ui.painter(), r, !missing);
    };
    if !st.missing_only {
        icon(ui, y, false);
        let name_x = 22.0;
        ui.painter().text(
            egui::pos2(list.left() + name_x, y + row_h / 2.0),
            egui::Align2::LEFT_CENTER,
            &current,
            egui::FontId::proportional(13.0),
            t.text,
        );
        cell(ui, 1, y, crate::tl!("Opened"), t.text);
        cell(ui, 3, y, crate::tl!("Current"), t.text);
        y += row_h;
    }
    let mut menu_on: Option<String> = None;
    for r in &shown {
        let rr = egui::Rect::from_min_size(egui::pos2(list.left(), y), egui::vec2(w, row_h));
        let resp = ui.interact(rr, ui.scope_id().with(("xref-row", &r.name)), egui::Sense::click());
        let selected = st.selected.contains(&r.name);
        if selected {
            ui.painter().rect_filled(rr, 0.0, t.accent.gamma_multiply(0.45));
        } else if resp.hovered() {
            ui.painter().rect_filled(rr, 0.0, t.control_hover.gamma_multiply(0.4));
        }
        let indent = if st.tree { 16.0 } else { 0.0 };
        icon(ui, y, r.missing());
        let color = if r.missing() { t.warn } else { t.text };
        ui.painter().text(
            egui::pos2(list.left() + 22.0 + indent, y + row_h / 2.0),
            egui::Align2::LEFT_CENTER,
            &r.name,
            egui::FontId::proportional(13.0),
            color,
        );
        cell(ui, 1, y, crate::i18n::t(&r.status), color);
        cell(ui, 2, y, &r.size.map(|k| format!("{k}KB")).unwrap_or_default(), t.text);
        cell(ui, 3, y, crate::i18n::t(if r.overlay { "Overlay" } else { "Attach" }), t.text);
        cell(ui, 4, y, r.date.as_deref().unwrap_or(""), t.text);
        cell(ui, 5, y, &r.path, t.text);
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::ListItem, true, selected, &r.name));
        if resp.clicked() || resp.secondary_clicked() {
            let ctrl = ui.input(|i| i.modifiers.command || i.modifiers.ctrl);
            if ctrl && resp.clicked() {
                if selected {
                    st.selected.retain(|n| n != &r.name);
                } else {
                    st.selected.push(r.name.clone());
                }
            } else if !(resp.secondary_clicked() && selected) {
                st.selected = vec![r.name.clone()];
            }
        }
        if resp.secondary_clicked() {
            menu_on = Some(r.name.clone());
        }
        resp.context_menu(|ui| {
            if let Some(a) = reference_menu(ui, app_rows(&all, &st.selected)) {
                act = Some(a);
            }
        });
        y += row_h;
    }
    let _ = menu_on;
    // A click on the empty part of the list clears the selection; its menu has the list's items.
    if list_resp.clicked() {
        st.selected.clear();
    }
    list_resp.context_menu(|ui| {
        if ui.add_enabled(!all.is_empty(), egui::Button::new(crate::tl!("Reload All References"))).clicked() {
            act = Some(Act::Run("-xref", json!({ "option": "reload", "names": "*" })));
            ui.close();
        }
        if ui.add_enabled(!st.tree && !all.is_empty(), egui::Button::new(crate::tl!("Select All"))).clicked() {
            st.selected = all.iter().map(|r| r.name.clone()).collect();
            ui.close();
        }
        ui.separator();
        for (label, enabled) in
            [("Attach DWG...", true), ("Attach Image...", true), ("Attach DWF...", false), ("Attach DGN...", false), ("Attach PDF...", true)]
        {
            if ui.add_enabled(enabled, egui::Button::new(crate::i18n::t(label))).clicked() {
                act = Some(match label {
                    "Attach Image..." => Act::Start("imageattach"),
                    "Attach PDF..." => Act::Start("pdfimport"),
                    _ => Act::Attach,
                });
                ui.close();
            }
        }
        ui.separator();
        ui.add_enabled(false, egui::Button::new(crate::tl!("Tooltip Style")));
        let mut on = !st.hide_details;
        if ui.checkbox(&mut on, crate::tl!("Preview/Details Pane")).clicked() {
            st.hide_details = !on;
            ui.close();
        }
        ui.separator();
        if ui.button(crate::tl!("Close")).clicked() {
            act = Some(Act::Close);
            ui.close();
        }
    });
    // The Details pane under its divider.
    if !st.hide_details {
        let (div, _) = ui.allocate_exact_size(egui::vec2(w, 8.0), egui::Sense::hover());
        ui.painter().text(div.center(), egui::Align2::CENTER_CENTER, "·····", egui::FontId::proportional(10.0), t.text_dim);
        let dr = pane_header(ui, "Details");
        let detail_btn = egui::Rect::from_center_size(egui::pos2(dr.right() - 52.0, dr.center().y), egui::vec2(18.0, 18.0));
        let preview_btn = egui::Rect::from_center_size(egui::pos2(dr.right() - 30.0, dr.center().y), egui::vec2(18.0, 18.0));
        for (r, name, preview) in [(detail_btn, "Details", false), (preview_btn, "Preview", true)] {
            let b = ui.interact(r, ui.scope_id().with(("xref-detail-mode", name)), egui::Sense::click());
            if st.preview == preview {
                ui.painter().rect_filled(r, 2.0, t.control_hover);
            }
            ui.painter().rect_stroke(
                r.shrink(3.0),
                1.0,
                egui::Stroke::new(1.2, if preview { egui::Color32::from_rgb(110, 170, 230) } else { t.text }),
                egui::StrokeKind::Inside,
            );
            b.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, st.preview == preview, crate::i18n::t(name)));
            if b.clicked() {
                st.preview = preview;
            }
        }
        let sel: Vec<&Row> = all.iter().filter(|r| st.selected.contains(&r.name)).collect();
        if st.preview {
            let (pr, _) = ui.allocate_exact_size(egui::vec2(w, 140.0), egui::Sense::hover());
            ui.painter().rect_filled(pr, 0.0, egui::Color32::from_gray(90));
            if sel.len() == 1 {
                ui.painter().text(
                    pr.center(),
                    egui::Align2::CENTER_CENTER,
                    crate::tl!("Preview not available"),
                    egui::FontId::proportional(13.0),
                    t.text,
                );
            }
        } else if let Some(a) = details(ui, &sel) {
            act = Some(a);
        }
    }
    ctx.data_mut(|d| d.insert_temp(state_id(), st));
    do_act(app, &ctx, &all, act);
}

/// Carry out what the palette asked for.
fn do_act(app: &mut CadApp, ctx: &egui::Context, all: &[Row], act: Option<Act>) {
    match act {
        Some(Act::Start(id)) => app.start(id),
        Some(Act::Run(id, p)) => {
            if let Err(e) = app.run(id, p) {
                app.set_status(e);
            }
        }
        Some(Act::Attach) => crate::xref_attach::begin(app),
        Some(Act::Bind(names)) => crate::xref_attach::bind_dialog(ctx, names),
        Some(Act::PathType(kind)) => {
            let selected = ctx.data(|d| d.get_temp::<State>(state_id())).unwrap_or_default().selected;
            for name in selected {
                if let Some(Act::Run(id, p)) = path_act(app, all, &[name], kind)
                    && let Err(e) = app.run(id, p)
                {
                    app.set_status(e);
                }
            }
        }
        Some(Act::Relink(name)) => relink(app, name),
        Some(Act::Close) => {
            if let Err(e) = close_palette(app) {
                app.set_status(e);
            }
        }
        None => {}
    }
}

/// Select New Path...: the host's file picker, then the reference's saved path is the file picked.
fn relink(app: &mut CadApp, name: String) {
    if app.services.pick_open.is_none() {
        app.set_status(crate::tl!("No file picker here: type the new path in Details ▸ Saved Path.").to_string());
        return;
    }
    let r = app.pick_then(Pick::Open, move |app, picked| {
        let path = relative_to_host(app, &picked);
        app.run("-xref", json!({ "option": "path", "names": name, "exact": true, "path": path }))
    });
    if let Some(Err(e)) = r {
        app.set_status(e);
    }
}

/// The selected rows.
fn app_rows<'a>(all: &'a [Row], selected: &[String]) -> Vec<&'a Row> {
    all.iter().filter(|r| selected.contains(&r.name)).collect()
}

/// A pane's title bar (File References, Details).
fn pane_header(ui: &mut egui::Ui, title: &str) -> egui::Rect {
    let t = crate::theme::Tokens::get();
    let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 24.0), egui::Sense::hover());
    ui.painter().rect_filled(r, 0.0, t.chrome_dark);
    ui.painter().text(
        egui::pos2(r.left() + 10.0, r.center().y),
        egui::Align2::LEFT_CENTER,
        crate::i18n::t(title),
        egui::FontId::proportional(14.0),
        t.text,
    );
    r
}

/// The File References title with its List and Tree view buttons.
fn file_references_header(ui: &mut egui::Ui, st: &mut State) {
    let t = crate::theme::Tokens::get();
    let hr = pane_header(ui, "File References");
    let list_btn = egui::Rect::from_center_size(egui::pos2(hr.right() - 40.0, hr.center().y), egui::vec2(18.0, 18.0));
    let tree_btn = egui::Rect::from_center_size(egui::pos2(hr.right() - 16.0, hr.center().y), egui::vec2(18.0, 18.0));
    for (r, name, tree) in [(list_btn, "List View", false), (tree_btn, "Tree View", true)] {
        let b = ui.interact(r, ui.scope_id().with(name), egui::Sense::click());
        let on = st.tree == tree;
        if on {
            ui.painter().rect_filled(r, 2.0, t.control_hover);
        }
        for k in 0..3 {
            let y = r.top() + 5.0 + k as f32 * 4.0;
            let x0 = if tree && k > 0 { r.left() + 7.0 } else { r.left() + 3.0 };
            ui.painter().line_segment([egui::pos2(x0, y), egui::pos2(r.right() - 3.0, y)], egui::Stroke::new(1.2, t.text));
        }
        b.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, crate::i18n::t(name)));
        if b.clicked() {
            st.tree = tree;
        }
    }
}

/// The toolbar (Attach, Refresh/Reload, Change Path, Help) and the Missing switch under it.
fn toolbar(app: &CadApp, ui: &mut egui::Ui, all: &[Row], st: &mut State, missing: usize) -> Option<Act> {
    let t = crate::theme::Tokens::get();
    let mut act: Option<Act> = None;
    // The toolbar.
    ui.horizontal(|ui| {
        ui.add_space(6.0);
        ui.spacing_mut().item_spacing.x = 0.0;
        if tool(ui, "Attach DWG...", true, paint_attach).clicked() {
            act = Some(Act::Attach);
        }
        let attach =
            [("Attach DWG...", true), ("Attach Image...", true), ("Attach DWF...", false), ("Attach DGN...", false), ("Attach PDF...", true)];
        match arrow_menu(ui, "Attach", &attach) {
            Some("Attach DWG...") => act = Some(Act::Attach),
            Some("Attach Image...") => act = Some(Act::Start("imageattach")),
            Some("Attach PDF...") => act = Some(Act::Start("pdfimport")),
            _ => {}
        }
        ui.add_space(6.0);
        if tool(ui, "Reload All References", !all.is_empty(), paint_reload).clicked() {
            act = Some(Act::Run("-xref", json!({ "option": "reload", "names": "*" })));
        }
        if arrow_menu(ui, "Refresh/Reload All References", &[("Refresh", false), ("Reload All References", !all.is_empty())])
            == Some("Reload All References")
        {
            act = Some(Act::Run("-xref", json!({ "option": "reload", "names": "*" })));
        }
        ui.add_space(6.0);
        let any = !st.selected.is_empty();
        tool(ui, "Change Path", any, paint_path);
        if let Some(c) = arrow_menu(
            ui,
            "Change Path",
            &[("Make Absolute", any), ("Make Relative", any), ("Remove Path", any), ("Select New Path...", any), ("Find and Replace...", false)],
        ) {
            act = path_act(app, all, &st.selected, c);
        }
        ui.add_space(6.0);
        tool(ui, "Help", false, paint_help);
    });
    ui.add_space(4.0);
    // The Missing switch on its own row at the right: only the references not found.
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_space(8.0);
            let (r, resp) = ui.allocate_exact_size(egui::vec2(30.0, 16.0), egui::Sense::click());
            ui.painter().rect_filled(r, 8.0, if st.missing_only { t.accent } else { t.control });
            ui.painter().rect_stroke(r, 8.0, egui::Stroke::new(1.0, t.text_dim), egui::StrokeKind::Inside);
            let knob = if st.missing_only { r.right() - 8.0 } else { r.left() + 8.0 };
            ui.painter().circle_filled(egui::pos2(knob, r.center().y), 5.5, t.text);
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, st.missing_only, crate::tl!("Missing")));
            if resp.clicked() {
                st.missing_only = !st.missing_only;
            }
            ui.add_space(6.0);
            ui.label(crate::tf!("Missing ({n})", n = missing));
        });
    });
    act
}

/// A Change Path choice for the selected references: the `-xref path` call that does it.
fn path_act(app: &CadApp, all: &[Row], selected: &[String], choice: &str) -> Option<Act> {
    let host_dir =
        app.session.state().ok().and_then(|st| st.path.clone()).and_then(|h| std::path::Path::new(&h).parent().map(std::path::Path::to_path_buf));
    let rows = app_rows(all, selected);
    let r = rows.first()?;
    let found = r.found.clone().unwrap_or_else(|| r.path.clone());
    let new = match choice {
        "Make Absolute" => found,
        "Make Relative" => {
            let dir = host_dir?;
            std::path::Path::new(&found).strip_prefix(&dir).map(|p| p.to_string_lossy().into_owned()).unwrap_or(found)
        }
        "Remove Path" => std::path::Path::new(&found).file_name()?.to_string_lossy().into_owned(),
        "Select New Path..." => return Some(Act::Relink(r.name.clone())),
        _ => return None,
    };
    Some(Act::Run("-xref", json!({ "option": "path", "names": r.name, "exact": true, "path": new })))
}

/// The menu on the selected references, as AutoCAD's: Open, Attach..., Unload, Reload, Detach,
/// Bind..., Xref Type, Change Path Type, Select New Path..., Find and Replace...
fn reference_menu(ui: &mut egui::Ui, rows: Vec<&Row>) -> Option<Act> {
    let names: Vec<String> = rows.iter().map(|r| r.name.clone()).collect();
    let joined = names.join(",");
    let all_loaded = rows.iter().all(|r| r.status == "Loaded" || r.status == "Unreferenced");
    let one = rows.len() == 1;
    let mut out = None;
    let op = |option: &str| json!({ "option": option, "names": joined, "exact": one });
    if ui.add_enabled(one && all_loaded, egui::Button::new(crate::tl!("Open"))).clicked() {
        out = Some(Act::Run("xopen", json!({ "name": names[0] })));
        ui.close();
    }
    if ui.add_enabled(false, egui::Button::new(crate::tl!("Attach..."))).clicked() {
        ui.close();
    }
    ui.add_enabled_ui(false, |ui| {
        ui.menu_button(crate::tl!("Compare"), |_| {});
    });
    ui.separator();
    if ui.button(crate::tl!("Unload")).clicked() {
        out = Some(Act::Run("-xref", op("unload")));
        ui.close();
    }
    if ui.button(crate::tl!("Reload")).clicked() {
        out = Some(Act::Run("-xref", op("reload")));
        ui.close();
    }
    if ui.button(crate::tl!("Detach")).clicked() {
        out = Some(Act::Run("-xref", op("detach")));
        ui.close();
    }
    if ui.add_enabled(all_loaded, egui::Button::new(crate::tl!("Bind..."))).clicked() {
        out = Some(Act::Bind(names.clone()));
        ui.close();
    }
    ui.separator();
    ui.menu_button(crate::tl!("Xref Type"), |ui| {
        for (label, overlay) in [("Attach", false), ("Overlay", true)] {
            if ui.radio(rows.iter().all(|r| r.overlay == overlay), crate::i18n::t(label)).clicked() {
                out = Some(Act::Run("-xref", json!({ "option": "type", "names": joined, "exact": one, "overlay": overlay })));
                ui.close();
            }
        }
    });
    ui.menu_button(crate::tl!("Change Path Type"), |ui| {
        for label in ["Make Absolute", "Make Relative", "Remove Path"] {
            if ui.button(crate::i18n::t(label)).clicked() {
                out = Some(Act::PathType(label));
                ui.close();
            }
        }
    });
    if ui.add_enabled(one, egui::Button::new(crate::tl!("Select New Path..."))).clicked() {
        out = Some(Act::Relink(names[0].clone()));
        ui.close();
    }
    ui.add_enabled(false, egui::Button::new(crate::tl!("Find and Replace...")));
    out
}

/// The Details pane: Reference Name, Status, Size, Type, Date, Found At and Saved Path of the
/// selected reference (Varies across several), Type and Saved Path editable.
fn details(ui: &mut egui::Ui, sel: &[&Row]) -> Option<Act> {
    let t = crate::theme::Tokens::get();
    let mut out = None;
    let one = sel.first().copied().filter(|_| sel.len() == 1);
    let varies = crate::tl!("*VARIES*");
    let val = |f: &dyn Fn(&Row) -> String| -> String {
        match sel {
            [] => String::new(),
            [r] => f(r),
            many => {
                let v = f(many[0]);
                if many.iter().all(|r| f(r) == v) { v } else { varies.to_string() }
            }
        }
    };
    let rows: [(&str, String); 7] = [
        ("Reference Name", val(&|r| r.name.clone())),
        ("Status", val(&|r| crate::i18n::t(&r.status).to_string())),
        ("Size", val(&|r| r.size.map(|k| format!("{k} KB")).unwrap_or_default())),
        ("Type", val(&|r| crate::i18n::t(if r.overlay { "Overlay" } else { "Attach" }).to_string())),
        ("Date", val(&|r| r.date.clone().unwrap_or_default())),
        ("Found At", val(&|r| r.found.clone().unwrap_or_default())),
        ("Saved Path", val(&|r| r.path.clone())),
    ];
    egui::Frame::NONE.inner_margin(egui::Margin { left: 10, right: 6, top: 4, bottom: 4 }).show(ui, |ui| {
        egui::Grid::new("xref-details").num_columns(2).striped(false).spacing([12.0, 6.0]).show(ui, |ui| {
            for (label, value) in rows {
                ui.label(egui::RichText::new(crate::i18n::t(label)).color(t.text));
                match (label, one) {
                    ("Type", Some(r)) => {
                        let mut overlay = r.overlay;
                        egui::ComboBox::from_id_salt("xref-detail-type").selected_text(value.clone()).show_ui(ui, |ui| {
                            ui.selectable_value(&mut overlay, false, crate::tl!("Attach"));
                            ui.selectable_value(&mut overlay, true, crate::tl!("Overlay"));
                        });
                        if overlay != r.overlay {
                            out = Some(Act::Run("-xref", json!({ "option": "type", "names": r.name, "exact": true, "overlay": overlay })));
                        }
                    }
                    ("Saved Path", Some(r)) => {
                        let id = egui::Id::unique(("xref-path-edit", &r.name));
                        let mut text: String = ui.data(|d| d.get_temp(id)).unwrap_or_else(|| r.path.clone());
                        let edit = ui.add(egui::TextEdit::singleline(&mut text).desired_width(220.0));
                        if edit.lost_focus() && text != r.path && !text.trim().is_empty() {
                            out = Some(Act::Run("-xref", json!({ "option": "path", "names": r.name, "exact": true, "path": text.trim() })));
                            ui.data_mut(|d| d.remove::<String>(id));
                        } else if text != r.path {
                            ui.data_mut(|d| d.insert_temp(id, text));
                        } else {
                            ui.data_mut(|d| d.remove::<String>(id));
                        }
                    }
                    _ => {
                        ui.label(egui::RichText::new(value).color(t.text_dim));
                    }
                }
                ui.end_row();
            }
        })
    });
    out
}
