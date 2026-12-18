//! The drawing area's shortcut menu with objects selected and no command running (AutoCAD's Edit
//! mode menu), in AutoCAD's order:
//!
//! Repeat and Recent Input; the selected type's own submenu (Polyline ▸ …); Clipboard ▸ and
//! Isolate ▸; Erase, Move, Copy Selection, Scale, Rotate and Draw Order ▸; Group ▸; Add Selected;
//! Select Similar and Deselect All; Quick Select..., QuickCalc, Count Selection, Find...,
//! Properties and Quick Properties.
//!
//! The menu is drawn as a light Windows menu with the commands' pictures and access keys, like
//! AutoCAD's ([`groups_ui`]).

use cadcraft_doc::EntityKind;
use cadcraft_engine::{Input, find_command};
use serde_json::{Value, json};

use crate::CadApp;
use crate::icons::Icon;
use crate::menus::Entry;

/// Add Selected: starts the drawing command of the selected object's type with its properties.
pub const ADD_SELECTED: &str = "ui.addselected";
/// Quick Properties for the selection.
pub const QUICK_PROPERTIES: &str = "ui.quickproperties";
/// A PEDIT option on the selected polyline (`pedit:Close`).
pub const PEDIT: &str = "pedit:";
/// Count Selection: COUNT on the selected objects.
pub const COUNT_SELECTION: &str = "ui.countselection";

fn item(id: &str, label: Option<&str>, shortcut: Option<&str>) -> Option<Entry> {
    let spec = find_command(id)?;
    Some(Entry::Item {
        label: label.unwrap_or(spec.label).to_string(),
        id: id.to_string(),
        shortcut: shortcut.map(str::to_string).or_else(|| spec.shortcut.map(str::to_string)),
        enabled: true,
    })
}

/// An item that is always there, greyed out when CADCraft has no command for it.
fn fixed(id: &str, label: &str, shortcut: Option<&str>, app: &CadApp) -> Entry {
    let spec = find_command(id);
    Entry::Item {
        label: label.to_string(),
        id: id.to_string(),
        shortcut: shortcut.map(str::to_string),
        enabled: spec.is_some_and(|s| crate::clipboard::offered(&app.session, s)),
    }
}

fn own(id: &str, label: &str) -> Entry {
    Entry::Item { label: label.to_string(), id: id.to_string(), shortcut: None, enabled: true }
}

/// The selected objects' type when they are all of one, with its menu name.
fn one_type(app: &CadApp) -> Option<(&'static str, EntityKind)> {
    let d = app.session.doc().ok()?;
    let sel = app.session.selection();
    let ents: Vec<_> = sel.iter().filter_map(|h| d.entity(*h)).collect();
    let first = ents.first()?;
    let ty = first.kind.type_name();
    if ents.iter().any(|e| e.kind.type_name() != ty) {
        return None;
    }
    let name = match &first.kind {
        EntityKind::LwPolyline(_) | EntityKind::Polyline3d(_) => "Polyline",
        _ => return None,
    };
    Some((name, first.kind.clone()))
}

/// The type's own submenu: Polyline ▸ Edit Polyline, Close/Open, Join, Reverse, Width, Curve
/// Fit, Spline Fit, Decurve (PEDIT's options).
fn type_menu(app: &CadApp) -> Option<Entry> {
    let (name, kind) = one_type(app)?;
    let closed = matches!(&kind, EntityKind::LwPolyline(p) if p.closed);
    let opt = |label: &str, kw: &str| own(&format!("{PEDIT}{kw}"), label);
    let children = vec![
        own("pedit", "Edit Polyline"),
        if closed { opt("Open", "Open") } else { opt("Close", "Close") },
        opt("Join", "Join"),
        opt("Reverse", "Reverse"),
        opt("Width", "Width"),
        opt("Curve Fit", "Fit"),
        opt("Spline Fit", "Spline"),
        opt("Decurve", "Decurve"),
    ];
    Some(Entry::Sub { label: name.into(), children })
}

fn push(groups: &mut Vec<Vec<Entry>>, g: Vec<Entry>) {
    if !g.is_empty() {
        groups.push(g);
    }
}

/// The Edit mode menu.
pub fn entries(app: &CadApp) -> Vec<Vec<Entry>> {
    let mut groups = Vec::new();
    let mut first = Vec::new();
    if let Some(last) = app.session.last_command.as_deref().and_then(find_command) {
        let label = crate::tf!("&Repeat {command}", command = last.id.to_ascii_uppercase());
        first.push(Entry::Item { label, id: last.id.to_string(), shortcut: None, enabled: crate::clipboard::offered(&app.session, last) });
    }
    let recent: Vec<Entry> = app
        .session
        .recent_commands(crate::context_menu::RECENT)
        .iter()
        .filter_map(|id| find_command(id))
        .map(|c| Entry::Item { label: c.id.to_ascii_uppercase(), id: c.id.to_string(), shortcut: None, enabled: true })
        .collect();
    first.push(Entry::Sub { label: "Recent Input".into(), children: recent });
    push(&mut groups, first);
    // The selected type's own commands: its submenu, or the edit commands beside the menu.
    match type_menu(app) {
        Some(m) => push(&mut groups, vec![m]),
        None => push(&mut groups, crate::context_menu::object_entries(app)),
    }
    push(&mut groups, crate::context_menu::visibility_group(app));
    let clipboard = vec![
        fixed("cutclip", "Cu&t", Some("Ctrl+X"), app),
        fixed("cutbase", "Cut with &Base Point", Some("Ctrl+Shift+X"), app),
        fixed("copyclip", "&Copy", Some("Ctrl+C"), app),
        fixed("copybase", "Copy with Base &Point", Some("Ctrl+Shift+C"), app),
        fixed("pasteclip", "&Paste", Some("Ctrl+V"), app),
        fixed("pasteblock", "Paste as Bloc&k", Some("Ctrl+Shift+V"), app),
        fixed("pasteashyperlink", "Paste as &Hyperlink", None, app),
        fixed("pasteorig", "Paste to Original Coor&dinates", None, app),
        fixed("pastespec", "Paste &Special...", None, app),
    ];
    push(&mut groups, vec![Entry::Sub { label: "Clipboard".into(), children: clipboard }]);
    let isolate = vec![
        fixed("isolateobjects", "&Isolate Objects", None, app),
        fixed("hideobjects", "&Hide Objects", None, app),
        fixed("unisolateobjects", "&End Object Isolation", None, app),
    ];
    push(&mut groups, vec![Entry::Sub { label: "&Isolate".into(), children: isolate }]);
    let mut edit: Vec<Entry> = [("erase", "&Erase"), ("move", "&Move"), ("copy", "Cop&y Selection"), ("scale", "Sca&le"), ("rotate", "R&otate")]
        .iter()
        .filter_map(|(id, l)| item(id, Some(l), None))
        .collect();
    let order = vec![
        fixed("draworder.front", "Bring to &Front", None, app),
        fixed("draworder.back", "Send to &Back", None, app),
        fixed("draworder.above", "Bring &Above Objects", None, app),
        fixed("draworder.under", "Send &Under Objects", None, app),
    ];
    edit.push(Entry::Sub { label: "Dra&w Order".into(), children: order });
    push(&mut groups, edit);
    let group = vec![
        fixed("group", "&Group", None, app),
        fixed("ungroup", "&Ungroup", None, app),
        fixed("groupedit.add", "&Add to Group", None, app),
        fixed("groupedit.remove", "&Remove from Group", None, app),
    ];
    push(&mut groups, vec![Entry::Sub { label: "Group".into(), children: group }]);
    push(&mut groups, vec![own(ADD_SELECTED, "A&dd Selected")]);
    push(&mut groups, [("selectsimilar", "Selec&t Similar"), ("ai_deselect", "Deselect &All")].iter().filter_map(|(id, l)| item(id, Some(l), None)).collect());
    let mut tools: Vec<Entry> = item("qselect", Some("&Quick Select..."), None).into_iter().collect();
    tools.push(own("quickcalc", "QuickCalc"));
    if find_command("count").is_some() {
        tools.push(own(COUNT_SELECTION, "&Count Selection"));
    }
    tools.extend(item("find", Some("&Find..."), None));
    tools.extend(item("properties", Some("Propertie&s"), None));
    tools.push(own(QUICK_PROPERTIES, "Quick Properties"));
    push(&mut groups, tools);
    groups
}

/// The picture a menu item shows, by its id.
fn icon(id: &str) -> Option<Icon> {
    Some(match id {
        "erase" => Icon::Erase,
        "move" => Icon::Move,
        "copy" => Icon::Copy,
        "scale" => Icon::Scale,
        "rotate" => Icon::Rotate,
        ADD_SELECTED => Icon::Plus,
        "selectsimilar" => Icon::SelectObjects,
        "ai_deselect" => Icon::SelectAll,
        "qselect" => Icon::QuickSelect,
        "quickcalc" => Icon::Calculator,
        COUNT_SELECTION => Icon::List,
        "find" => Icon::Search,
        "properties" => Icon::Properties,
        "cutclip" => Icon::Cut,
        "copyclip" => Icon::ClipCopy,
        "pasteclip" => Icon::Paste,
        "isolateobjects" => Icon::LayerIso,
        "group" => Icon::Group,
        "ungroup" => Icon::Ungroup,
        "pedit" => Icon::Polyline,
        _ => return None,
    })
}

/// The menu as a light Windows menu: a picture column, labels with access keys underlined,
/// shortcuts on the right, lines between groups.
pub fn groups_ui(ui: &mut egui::Ui, groups: &[Vec<Entry>], clicked: &mut Option<String>) {
    ui.spacing_mut().button_padding = egui::vec2(26.0, 3.0);
    ui.spacing_mut().item_spacing.y = 0.0;
    // AutoCAD's menu is about 200 points wide.
    ui.set_width(200.0);
    for (i, group) in groups.iter().enumerate() {
        if i > 0 {
            ui.separator();
        }
        for e in group {
            entry(ui, e, clicked);
        }
    }
}

fn label(text: &str, enabled: bool) -> egui::WidgetText {
    let (plain, key) = crate::win32::plain(crate::i18n::t(text));
    let color = if enabled { crate::win32::TEXT } else { crate::win32::GREY };
    let font = egui::FontId::proportional(crate::win32::FONT + 0.5);
    let mut job = egui::text::LayoutJob::default();
    let fmt = egui::TextFormat { font_id: font, color, ..Default::default() };
    match key {
        Some(k) => {
            let split = |n: usize| plain.char_indices().nth(n).map_or(plain.len(), |(i, _)| i);
            let (a, b) = (split(k), split(k + 1));
            job.append(&plain[..a], 0.0, fmt.clone());
            job.append(&plain[a..b], 0.0, egui::TextFormat { underline: egui::Stroke::new(1.0, color), ..fmt.clone() });
            job.append(&plain[b..], 0.0, fmt);
        }
        None => job.append(&plain, 0.0, fmt),
    }
    job.into()
}

fn entry(ui: &mut egui::Ui, e: &Entry, clicked: &mut Option<String>) {
    match e {
        Entry::Item { label: text, id, shortcut, enabled } => {
            let mut b = egui::Button::new(label(text, *enabled)).min_size(egui::vec2(ui.available_width(), 20.0));
            if let Some(s) = shortcut {
                b = b.shortcut_text(egui::RichText::new(crate::menus::shortcut_label(s, ui.ctx().os().is_mac())).color(crate::win32::TEXT));
            }
            let r = ui.add_enabled(*enabled, b);
            if let Some(ic) = icon(id) {
                let rect = egui::Rect::from_center_size(egui::pos2(r.rect.left() + 13.0, r.rect.center().y), egui::vec2(16.0, 16.0));
                crate::icons::paint_on_light(ui.painter(), rect, ic, !*enabled);
            }
            if r.clicked() {
                *clicked = Some(id.clone());
                ui.close();
            }
        }
        Entry::Sub { label: text, children } => {
            let enabled = children.iter().any(Entry::enabled);
            ui.add_enabled_ui(enabled, |ui| {
                ui.menu_button(label(text, enabled), |ui| {
                    groups_ui(ui, std::slice::from_ref(children), clicked);
                });
            });
        }
    }
}

/// Run an item only this menu has; false when `id` isn't one.
pub fn choose(app: &mut CadApp, id: &str) -> bool {
    if id == ADD_SELECTED {
        add_selected(app);
    } else if id == QUICK_PROPERTIES {
        crate::quick::force_quick_properties(app);
    } else if id == COUNT_SELECTION {
        let hs: Vec<String> = app.session.selection().iter().map(|h| h.hex()).collect();
        match app.run("count", json!({ "handles": hs })) {
            Ok(r) => {
                if let Some(m) = r.get("message").and_then(Value::as_str) {
                    app.session.echo(m.to_string());
                }
            }
            Err(e) => app.set_status(e),
        }
    } else if let Some(kw) = id.strip_prefix(PEDIT) {
        app.start("pedit");
        if let Err(e) = app.session.input(Input::Keyword(kw.to_string())) {
            app.session.echo(e.to_string());
        }
    } else {
        return false;
    }
    true
}

/// The drawing command that makes an object like `kind`.
fn draw_command(kind: &EntityKind) -> Option<&'static str> {
    Some(match kind {
        EntityKind::Line(_) => "line",
        EntityKind::Circle(_) => "circle",
        EntityKind::Arc(_) => "arc",
        EntityKind::LwPolyline(_) | EntityKind::Polyline3d(_) => "pline",
        EntityKind::Ellipse(_) => "ellipse",
        EntityKind::Spline(_) => "spline",
        EntityKind::Point(_) => "point",
        EntityKind::XLine(_) => "xline",
        EntityKind::Ray(_) => "ray",
        EntityKind::Text(_) => "text",
        EntityKind::MText(_) => "mtext",
        EntityKind::Hatch(_) => "hatch",
        EntityKind::MLeader(_) => "mleader",
        EntityKind::Dimension(_) => "dimlinear",
        EntityKind::Insert(_) => "insert",
        EntityKind::Table(_) => "table",
        _ => return None,
    })
}

/// What Add Selected changed, to put back when the command ends.
#[derive(Clone, Default)]
struct Saved(Vec<(&'static str, Value)>);

thread_local! {
    static SAVED: std::cell::RefCell<Option<Saved>> = const { std::cell::RefCell::new(None) };
}

/// The current-property variables Add Selected sets from the object.
const CURRENT: [&str; 4] = ["CLAYER", "CECOLOR", "CELTYPE", "CELWEIGHT"];

/// Add Selected: make the object's layer, colour, linetype and lineweight current, start the
/// drawing command of its type, and put the settings back when that command ends ([`tick`]).
fn add_selected(app: &mut CadApp) {
    let Some(h) = app.session.selection().first().copied() else { return };
    let Ok(d) = app.session.doc() else { return };
    let Some(e) = d.entity(h) else { return };
    let Some(cmd) = draw_command(&e.kind) else {
        app.set_status(crate::tl!("Add Selected can't make this kind of object yet.").to_string());
        return;
    };
    let wanted = [
        json!(e.common.layer),
        json!(e.common.color.name()),
        json!(e.common.linetype),
        json!(e.common.lineweight.to_dxf()),
    ];
    let mut saved = Saved::default();
    for (name, value) in CURRENT.iter().zip(wanted) {
        if let Some(before) = cadcraft_engine::sysvars::get(&app.session, name)
            && before != value
            && app.run("setvar", json!({ "name": name, "value": value })).is_ok()
        {
            saved.0.push((name, before));
        }
    }
    app.session.set_selection(Vec::new());
    app.start(cmd);
    SAVED.with(|s| *s.borrow_mut() = Some(saved));
}

/// Put back what Add Selected changed once its command has ended. Called every frame.
pub fn tick(app: &mut CadApp) {
    if app.session.prompting() {
        return;
    }
    let Some(saved) = SAVED.with(|s| s.borrow_mut().take()) else { return };
    for (name, value) in saved.0 {
        let _ = app.run("setvar", json!({ "name": name, "value": value }));
    }
}

/// Select Similar Settings: typed SELECTSIMILAR ▸ SEttings asks which properties must match;
/// this dialog answers it with check boxes (SELECTSIMILARMODE). Called every frame.
pub fn select_similar_settings(app: &mut CadApp, ctx: &egui::Context) {
    let asking = app.session.current_prompt().is_some_and(|p| p.message.starts_with("Enter properties to match"));
    let id = egui::Id::unique("select_similar_settings");
    if !asking {
        ctx.data_mut(|d| d.remove::<u32>(id));
        return;
    }
    let mut mode = ctx.data(|d| d.get_temp::<u32>(id)).unwrap_or(app.session.settings.selectsimilarmode);
    let mut answer: Option<Option<u32>> = None;
    crate::win32::with_light(ctx, || {
        let shown = crate::win32::window(ctx, "select_similar_settings", crate::tl!("Select Similar Settings"), egui::vec2(520.0, 460.0), |d| {
            d.group(24.0, 62.0, 496.0, 372.0, crate::tl!("Similar Based On"));
            for (i, (bit, label)) in [
                (1u32, crate::tl!("&Color")),
                (2, crate::tl!("&Layer")),
                (4, crate::tl!("Line&type")),
                (8, crate::tl!("Linetype &scale")),
                (16, crate::tl!("Line&weight")),
                (32, crate::tl!("&Plot style")),
                (64, crate::tl!("&Object style")),
                (128, crate::tl!("&Name")),
            ]
            .into_iter()
            .enumerate()
            {
                let mut on = mode & bit != 0;
                if d.check(48.0, 97.0 + i as f32 * 34.0, label, &mut on, true) {
                    mode = if on { mode | bit } else { mode & !bit };
                }
            }
            if d.button([150.0, 400.0, 260.0, 432.0], "OK", true, true) {
                answer = Some(Some(mode));
            }
            if d.button([270.0, 400.0, 380.0, 432.0], crate::tl!("Cancel"), true, false) {
                answer = Some(None);
            }
            d.button([390.0, 400.0, 500.0, 432.0], crate::tl!("&Help"), false, false);
        });
        if shown.is_some_and(|(_, x)| x) {
            answer = Some(None);
        }
    });
    match answer {
        Some(Some(m)) => {
            ctx.data_mut(|d| d.remove::<u32>(id));
            let _ = app.session.input(Input::Text(m.to_string()));
        }
        Some(None) => {
            ctx.data_mut(|d| d.remove::<u32>(id));
            let _ = app.session.input(Input::Enter);
        }
        None => {
            ctx.data_mut(|d| d.insert_temp(id, mode));
        }
    }
}
