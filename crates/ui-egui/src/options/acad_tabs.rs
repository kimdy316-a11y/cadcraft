//! Options tabs: Files, Display, Open and Save, Plot and Publish (see [`super::acad`]).

use egui::{Color32, Rect, Sense, Stroke, pos2, vec2};
use serde_json::json;

use super::acad::{Edits, State, Sub, extra_check, extra_combo, extra_field, extra_radios, number};
use crate::CadApp;
use crate::win32::{self, Dlg};

/// What a node of the Files tree shows when expanded.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Value {
    None,
    /// An OPTIONS setting holding a path.
    Setting(&'static str),
}

/// A Files tab node: label, icon, value, children.
struct Node {
    label: &'static str,
    icon: Icon,
    value: Value,
    kids: Vec<Node>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Icon {
    Folders,
    Files,
    FolderPage,
    Page,
}

fn node(label: &'static str, icon: Icon) -> Node {
    Node { label, icon, value: Value::None, kids: Vec::new() }
}

/// The Files tree, as far as the capture shows it.
fn tree() -> Vec<Node> {
    let mut print = node("Print File, Spooler, and Prolog Section Names", Icon::Files);
    print.kids = vec![
        node("Print file name for legacy plotting scripts", Icon::Page),
        node("Print Spool Executable", Icon::Page),
        node("PostScript Prolog Section Name", Icon::Page),
    ];
    let mut save = node("Automatic Save File Location", Icon::FolderPage);
    save.value = Value::Setting("SAVEFILEPATH");
    let mut qnew = node("Default Template File Name for QNEW", Icon::Page);
    qnew.value = Value::Setting("QNEWTEMPLATE");
    let mut template = node("Template Settings", Icon::Files);
    template.kids = vec![qnew];
    vec![
        node("Support File Search Path", Icon::Folders),
        node("Trusted Locations", Icon::Folders),
        node("Customization Files", Icon::Files),
        node("Help and Miscellaneous File Names", Icon::Files),
        node("Text Editor, Dictionary, and Font File Names", Icon::Files),
        print,
        node("Printer Support File Path", Icon::Files),
        save,
        node("Color Book Locations", Icon::Folders),
        node("PDF Import Image Location", Icon::FolderPage),
        template,
        node("Blocks Sync Folder Location", Icon::FolderPage),
        node("Tool Palettes File Locations", Icon::Folders),
        node("Authoring Palette File Locations", Icon::Folders),
        node("Log File Location", Icon::FolderPage),
        node("Plot and Publish Log File Location", Icon::FolderPage),
        node("Xref Backup File Location", Icon::FolderPage),
        node("Temporary Drawing File Location", Icon::FolderPage),
        node("Temporary External Reference File Location", Icon::FolderPage),
    ]
}

/// The text of an OPTIONS path setting.
fn setting(app: &CadApp, key: &str) -> String {
    match key {
        "SAVEFILEPATH" => cadcraft_engine::autosave::savefilepath(),
        "QNEWTEMPLATE" => app.session.settings.qnewtemplate.clone(),
        _ => String::new(),
    }
}

fn paint_icon(p: &egui::Painter, r: Rect, icon: Icon) {
    let yellow = Color32::from_rgb(0xF4, 0xB4, 0x1A);
    let pale = Color32::from_rgb(0xF8, 0xD7, 0x75);
    let folder = |r: Rect, c: Color32| {
        p.rect_filled(Rect::from_min_size(r.min, vec2(r.width() * 0.45, 3.0)), 1.0, c);
        p.rect_filled(Rect::from_min_max(pos2(r.min.x, r.min.y + 2.0), r.max), 1.0, c);
    };
    let page = |r: Rect| {
        p.rect_filled(r, 0.0, Color32::WHITE);
        p.rect_stroke(r, 0.0, Stroke::new(1.0, Color32::from_gray(110)), egui::StrokeKind::Inside);
    };
    match icon {
        Icon::Folders => {
            folder(Rect::from_min_size(r.min + vec2(3.0, 0.0), vec2(11.0, 9.0)), pale);
            folder(Rect::from_min_size(r.min + vec2(0.0, 4.0), vec2(13.0, 10.0)), yellow);
        }
        Icon::Files => {
            page(Rect::from_min_size(r.min + vec2(4.0, 0.0), vec2(9.0, 11.0)));
            page(Rect::from_min_size(r.min + vec2(1.0, 3.0), vec2(9.0, 11.0)));
        }
        Icon::FolderPage => {
            page(Rect::from_min_size(r.min + vec2(2.0, 0.0), vec2(8.0, 9.0)));
            folder(Rect::from_min_size(r.min + vec2(2.0, 5.0), vec2(12.0, 9.0)), yellow);
        }
        Icon::Page => page(Rect::from_min_size(r.min + vec2(2.0, 1.0), vec2(9.0, 12.0))),
    }
}

/// Files tab: the search paths, file names and file locations tree and its buttons.
pub(super) fn files(app: &mut CadApp, d: &mut Dlg<'_>, st: &mut State, e: &mut Edits) {
    d.text(47.0, 136.0, crate::tl!("Search paths, file names, and file locations:"), true);
    let boxr = d.r(47.0, 156.0, 823.0, 725.0);
    let p = d.ui.painter().clone();
    p.rect_filled(boxr, 0.0, Color32::WHITE);
    p.rect_stroke(boxr, 0.0, Stroke::new(1.0, Color32::from_rgb(0x82, 0x87, 0x90)), egui::StrokeKind::Inside);
    let nodes = tree();
    let mut child = d.ui.new_child(egui::UiBuilder::new().max_rect(boxr.shrink(1.0)).layout(egui::Layout::top_down(egui::Align::Min)));
    let mut commit: Option<(&'static str, String)> = None;
    egui::ScrollArea::vertical().id_salt("options_files_tree").auto_shrink([false, false]).show(&mut child, |ui| {
        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
        for (i, n) in nodes.iter().enumerate() {
            tree_rows(app, ui, st, n, &[i], &mut commit);
        }
    });
    if let Some((key, text)) = commit {
        e.changes.insert(key.into(), json!(text));
    }
    // The buttons on the right.
    let sel = find(&nodes, &st.selected);
    let value = sel.map_or(Value::None, |n| n.value);
    let leaf = st.selected.len() > 1 || value != Value::None;
    if d.button([848.0, 157.0, 1015.0, 189.0], "&Browse...", leaf, false) {
        match value {
            Value::Setting("QNEWTEMPLATE") => e.pick = Some("QNEWTEMPLATE"),
            Value::Setting(_) => st.editing = Some(String::new()),
            Value::None => {}
        }
    }
    // Adding, removing and ordering search folders isn't available yet.
    d.button([848.0, 207.0, 1015.0, 239.0], "A&dd...", false, false);
    d.button([848.0, 257.0, 1015.0, 289.0], "&Remove", false, false);
    d.button([848.0, 307.0, 1015.0, 339.0], "Move &Up", false, false);
    d.button([848.0, 357.0, 1015.0, 389.0], "Move Dow&n", false, false);
    d.button([848.0, 407.0, 1015.0, 439.0], "&Set Current", false, false);
}

fn find<'n>(nodes: &'n [Node], path: &[usize]) -> Option<&'n Node> {
    let (first, rest) = path.split_first()?;
    let n = nodes.get(*first)?;
    if rest.is_empty() { Some(n) } else { find(&n.kids, rest) }
}

/// One node and, when expanded, its children (or its value).
fn tree_rows(app: &CadApp, ui: &mut egui::Ui, st: &mut State, n: &Node, path: &[usize], commit: &mut Option<(&'static str, String)>) {
    let depth = path.len() - 1;
    let open = st.expanded.iter().any(|p| p == path);
    let has_kids = !n.kids.is_empty() || n.value != Value::None;
    let clicked_toggle = row(ui, st, n.label, n.icon, depth, path, Some(open && has_kids));
    if clicked_toggle {
        if open {
            st.expanded.retain(|p| p != path);
        } else {
            st.expanded.push(path.to_vec());
        }
    }
    if !open {
        return;
    }
    for (i, k) in n.kids.iter().enumerate() {
        let mut p = path.to_vec();
        p.push(i);
        tree_rows(app, ui, st, k, &p, commit);
    }
    if let Value::Setting(key) = n.value {
        let mut p = path.to_vec();
        p.push(usize::MAX);
        value_row(app, ui, st, key, depth + 1, &p, commit);
    }
}

/// A tree row; returns whether its expander (or a double-click) toggled it.
fn row(ui: &mut egui::Ui, st: &mut State, label: &str, icon: Icon, depth: usize, path: &[usize], open: Option<bool>) -> bool {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 20.0), Sense::click());
    let text = crate::i18n::t(label);
    let selected = st.selected == path;
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::TreeItem, true, selected, text));
    let p = ui.painter();
    let x0 = r.left() + 8.0 + depth as f32 * 19.0;
    let expander = Rect::from_center_size(pos2(x0 + 1.0, r.center().y), vec2(9.0, 9.0));
    let dots = Color32::from_gray(160);
    for k in (0..6).step_by(2) {
        p.line_segment(
            [pos2(expander.right() + k as f32 + 1.0, r.center().y), pos2(expander.right() + k as f32 + 2.0, r.center().y)],
            Stroke::new(1.0, dots),
        );
    }
    let mut toggled = false;
    if let Some(is_open) = open {
        p.rect_filled(expander, 0.0, Color32::WHITE);
        p.rect_stroke(expander, 0.0, Stroke::new(1.0, Color32::from_gray(150)), egui::StrokeKind::Inside);
        let c = expander.center();
        p.line_segment([c - vec2(2.5, 0.0), c + vec2(2.5, 0.0)], Stroke::new(1.0, Color32::from_gray(60)));
        if !is_open {
            p.line_segment([c - vec2(0.0, 2.5), c + vec2(0.0, 2.5)], Stroke::new(1.0, Color32::from_gray(60)));
        }
        if resp.clicked() && resp.interact_pointer_pos().is_some_and(|q| q.x < expander.right() + 2.0) {
            toggled = true;
        }
    }
    let icon_r = Rect::from_min_size(pos2(x0 + 12.0, r.center().y - 7.5), vec2(15.0, 15.0));
    paint_icon(p, icon_r, icon);
    let galley = ui.fonts_mut(|f| f.layout_no_wrap(text.to_string(), egui::FontId::proportional(win32::FONT), Color32::BLACK));
    let tr = Rect::from_min_size(pos2(icon_r.right() + 6.0, r.center().y - galley.size().y / 2.0 - 1.0), galley.size() + vec2(4.0, 2.0));
    let color = if selected {
        p.rect_filled(tr, 0.0, win32::SELECT);
        Color32::WHITE
    } else {
        Color32::BLACK
    };
    p.galley_with_override_text_color(tr.min + vec2(2.0, 1.0), galley, color);
    if resp.clicked() {
        st.selected = path.to_vec();
        st.editing = None;
    }
    if resp.double_clicked() {
        toggled = open.is_some();
    }
    toggled
}

/// The value under a path setting: its text, edited in place after Browse or a double-click.
fn value_row(
    app: &CadApp,
    ui: &mut egui::Ui,
    st: &mut State,
    key: &'static str,
    depth: usize,
    path: &[usize],
    commit: &mut Option<(&'static str, String)>,
) {
    let current = setting(app, key);
    let shown = if current.is_empty() { crate::tl!("None").to_string() } else { current.clone() };
    let parent_selected = st.selected.len() + 1 == path.len() && path.starts_with(&st.selected);
    let editing = st.editing.is_some() && (st.selected == path || parent_selected);
    if editing {
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 20.0), Sense::hover());
        let x0 = r.left() + 8.0 + depth as f32 * 19.0 + 30.0;
        let edit_r = Rect::from_min_max(pos2(x0, r.top() + 1.0), pos2(r.right() - 6.0, r.bottom() - 1.0));
        let buf = st.editing.get_or_insert_with(String::new);
        if buf.is_empty() {
            buf.clone_from(&current);
        }
        let resp = ui.put(edit_r, egui::TextEdit::singleline(buf).font(egui::FontId::proportional(win32::FONT)).text_color(Color32::BLACK));
        resp.request_focus();
        if resp.lost_focus() {
            if buf.trim() != current {
                *commit = Some((key, buf.trim().to_string()));
            }
            st.editing = None;
        }
        return;
    }
    if row(ui, st, &shown, Icon::Page, depth, path, None) {
        st.editing = Some(String::new());
    }
}

/// Display tab.
pub(super) fn display(app: &mut CadApp, d: &mut Dlg<'_>, st: &mut State, e: &mut Edits) {
    window_elements(app, d, st, e);
    layout_elements(app, d, e);
    // Display resolution.
    d.group(543.0, 136.0, 1021.0, 262.0, crate::tl!("Display resolution"));
    d.drawing_mark(561.0, 163.0);
    extra_field(app, d, e, [597.0, 156.0, 669.0, 190.0], "VIEWRES", "1000");
    d.text(694.0, 174.0, crate::tl!("Arc and circle s&moothness"), true);
    d.drawing_mark(561.0, 213.0);
    extra_field(app, d, e, [597.0, 206.0, 669.0, 240.0], "SPLINESEGS", "8");
    d.text(694.0, 224.0, crate::tl!("Segments in a polyline cur&ve"), true);
    // Display performance.
    d.group(543.0, 276.0, 1021.0, 404.0, crate::tl!("Display performance"));
    d.drawing_mark(561.0, 306.0);
    extra_check(app, d, e, (597.0, 316.0), crate::tl!("Appl&y solid fill"), "FILLMODE", true);
    d.drawing_mark(561.0, 356.0);
    extra_check(app, d, e, (597.0, 371.0), crate::tl!("Show te&xt boundary frame only"), "QTEXTMODE", false);
    // Crosshair size (CURSORSIZE).
    d.group(546.0, 429.0, 1024.0, 507.0, crate::tl!("Crosshair si&ze"));
    let size = app.session.settings.cursorsize;
    if let Some(v) = number(d, [564.0, 454.0, 635.0, 488.0], "Crosshair size", size, 0, 1.0..=100.0, true) {
        e.changes.insert("CURSORSIZE".into(), json!(v));
    }
    let mut s = size as f32;
    if d.slider(665.0, 995.0, 472.0, crate::tl!("Crosshair size"), &mut s, 1.0..=100.0) {
        e.changes.insert("CURSORSIZE".into(), json!(s));
    }
    // Fade control.
    d.group(543.0, 539.0, 1021.0, 637.0, crate::tl!("Fade control"));
    d.text(561.0, 569.0, crate::tl!("&External references"), true);
    let fade = super::acad::extra_num(app, "XDWGFADECTL", 50.0);
    if let Some(v) = number(d, [561.0, 586.0, 632.0, 616.0], "External references", fade, 0, 0.0..=90.0, true) {
        e.extras.push(("XDWGFADECTL".into(), json!(v)));
    }
    let mut f = fade as f32;
    if d.slider(662.0, 946.0, 600.0, crate::tl!("External references"), &mut f, 0.0..=90.0) {
        e.extras.push(("XDWGFADECTL".into(), json!(f)));
    }
}

fn window_elements(app: &mut CadApp, d: &mut Dlg<'_>, st: &mut State, e: &mut Edits) {
    d.group(47.0, 136.0, 525.0, 572.0, crate::tl!("Window Elements"));
    d.text(68.0, 169.0, crate::tl!("C&olor scheme:"), true);
    let dark = !matches!(app.ui.theme, crate::theme::ThemePref::Light);
    let schemes = vec![crate::tl!("Dark").to_string(), crate::tl!("Light").to_string()];
    if let Some(i) = d.combo([189.0, 155.0, 430.0, 182.0], crate::tl!("Color scheme"), &schemes[usize::from(!dark)], &schemes, true, None) {
        e.changes.insert("theme".into(), json!(if i == 0 { "dark" } else { "light" }));
    }
    extra_check(app, d, e, (65.0, 233.0), crate::tl!("Display &scroll bars in drawing window"), "SCROLLBARS", false);
    extra_check(app, d, e, (65.0, 263.0), crate::tl!("Use large buttons for Toolbars"), "LARGEBUTTONS", false);
    extra_check(app, d, e, (65.0, 293.0), crate::tl!("Resize ribbon icons to standard sizes"), "RIBBONICONRESIZE", true);
    let tips = super::acad::extra_bool(app, "TOOLTIPS", true);
    extra_check(app, d, e, (65.0, 323.0), crate::tl!("Show &ToolTips"), "TOOLTIPS", true);
    let before = super::acad::extra_num(app, "TOOLTIPDELAY", 1.0);
    if let Some(v) = number(d, [92.0, 339.0, 160.0, 368.0], "Number of seconds before display", before, 3, 0.0..=10.0, tips) {
        e.extras.push(("TOOLTIPDELAY".into(), json!(v)));
    }
    d.text(167.0, 352.0, crate::tl!("Number of seconds before display"), tips);
    extra_check(app, d, e, (92.0, 383.0), crate::tl!("Show shortcut keys in ToolTips"), "TOOLTIPKEYS", true);
    let extended = super::acad::extra_bool(app, "TOOLTIPEXTENDED", true);
    extra_check(app, d, e, (92.0, 413.0), crate::tl!("Show extended ToolTips"), "TOOLTIPEXTENDED", true);
    let delay = super::acad::extra_num(app, "TOOLTIPEXTDELAY", 2.0);
    if let Some(v) = number(d, [119.0, 439.0, 187.0, 468.0], "Number of seconds to delay", delay, 3, 0.0..=10.0, tips && extended) {
        e.extras.push(("TOOLTIPEXTDELAY".into(), json!(v)));
    }
    d.text(198.0, 451.0, crate::tl!("Number of seconds to delay"), tips && extended);
    extra_check(app, d, e, (65.0, 481.0), crate::tl!("Show rollover ToolTips"), "ROLLOVERTIPS", true);
    let mut tabs = app.ui.show_file_tabs;
    if d.check(65.0, 511.0, crate::tl!("Display File Ta&bs"), &mut tabs, true) {
        app.ui.show_file_tabs = tabs;
    }
    if d.button([123.0, 535.0, 265.0, 563.0], crate::tl!("&Colors..."), true, false) {
        st.sub = Some(Sub::Colors);
        st.color_context = 0;
        st.color_element = 0;
    }
    if d.button([282.0, 535.0, 406.0, 563.0], crate::tl!("&Fonts..."), true, false) {
        st.sub = Some(Sub::Fonts);
    }
}

fn layout_elements(app: &CadApp, d: &mut Dlg<'_>, e: &mut Edits) {
    d.group(47.0, 599.0, 525.0, 797.0, crate::tl!("Layout elements"));
    extra_check(app, d, e, (65.0, 626.0), crate::tl!("Display &Layout and Model tabs"), "LAYOUTTAB", true);
    extra_check(app, d, e, (65.0, 658.0), crate::tl!("Display printa&ble area"), "PRINTABLEAREA", true);
    let paper = super::acad::extra_bool(app, "PAPERBACKGROUND", true);
    extra_check(app, d, e, (65.0, 688.0), crate::tl!("Display paper bac&kground"), "PAPERBACKGROUND", true);
    let mut shadow = super::acad::extra_bool(app, "PAPERSHADOW", true);
    if d.check(92.0, 718.0, crate::tl!("Display paper s&hadow"), &mut shadow, paper) {
        e.extras.push(("PAPERSHADOW".into(), json!(shadow)));
    }
    extra_check(app, d, e, (65.0, 748.0), crate::tl!("Show Page Setup Manager for new layouts"), "PAGESETUPNEW", false);
    extra_check(app, d, e, (65.0, 778.0), crate::tl!("Create viewport in &new layouts"), "LAYOUTVIEWPORT", true);
}

/// The Save as choices: (label, saveFormat, saveVersion).
fn save_as_choices() -> Vec<(String, crate::SaveFormat, crate::SaveVersion)> {
    let mut v = Vec::new();
    for f in [crate::SaveFormat::Dwg, crate::SaveFormat::Dxf] {
        for ver in crate::SaveVersion::ALL.iter().rev() {
            let label = match f {
                crate::SaveFormat::Dwg => crate::tf!("{year} Drawing (*.dwg)", year = ver.year()),
                crate::SaveFormat::Dxf => crate::tf!("{year} DXF (*.dxf)", year = ver.year()),
            };
            v.push((label, f, *ver));
        }
    }
    v
}

/// Open and Save tab.
pub(super) fn open_save(app: &CadApp, d: &mut Dlg<'_>, st: &mut State, e: &mut Edits) {
    d.group(47.0, 136.0, 525.0, 384.0, crate::tl!("File Save"));
    d.text(65.0, 166.0, crate::tl!("&Save as:"), true);
    let choices = save_as_choices();
    let version = crate::SaveVersion::parse(&app.ui.save_version).unwrap_or_default();
    let current = choices.iter().position(|(_, f, v)| *f == app.ui.save_format && *v == version).unwrap_or(0);
    let labels: Vec<String> = choices.iter().map(|c| c.0.clone()).collect();
    if let Some(i) = d.combo([65.0, 184.0, 471.0, 212.0], crate::tl!("Save as"), &labels[current], &labels, true, None) {
        let (_, f, v) = &choices[i];
        e.changes.insert("saveFormat".into(), json!(f.as_str()));
        e.changes.insert("saveVersion".into(), json!(v.year()));
    }
    extra_check(app, d, e, (65.0, 239.0), crate::tl!("Maintain visual fidelity for annotative objects"), "SAVEFIDELITY", true);
    extra_check(app, d, e, (65.0, 274.0), crate::tl!("Maintain drawing size compatibility"), "LARGEOBJECTSUPPORT", true);
    d.button([66.0, 300.0, 312.0, 332.0], crate::tl!("&Thumbnail Preview Settings..."), false, false);
    extra_field(app, d, e, [65.0, 341.0, 137.0, 375.0], "ISAVEPERCENT", "50");
    d.text(155.0, 356.0, crate::tl!("&Incremental save percentage"), true);

    d.group(47.0, 409.0, 525.0, 730.0, crate::tl!("File Safety Precautions"));
    let minutes = cadcraft_engine::autosave::savetime();
    let mut auto = minutes > 0;
    if d.check(65.0, 443.0, crate::tl!("&Automatic save"), &mut auto, true) {
        let last = super::acad::extra_num(app, "SAVETIME_LAST", 10.0);
        e.changes.insert("SAVETIME".into(), json!(if auto { last } else { 0.0 }));
        if !auto {
            e.extras.push(("SAVETIME_LAST".into(), json!(minutes)));
        }
    }
    let shown = if minutes > 0 { f64::from(minutes) } else { super::acad::extra_num(app, "SAVETIME_LAST", 10.0) };
    let max = f64::from(cadcraft_engine::autosave::MAX_SAVETIME);
    if let Some(v) = number(d, [119.0, 459.0, 191.0, 493.0], "Minutes between saves", shown, 0, 1.0..=max, auto) {
        e.changes.insert("SAVETIME".into(), json!(v));
    }
    d.text(209.0, 476.0, crate::tl!("&Minutes between saves"), auto);
    let mut bak = cadcraft_engine::autosave::isavebak();
    if d.check(65.0, 518.0, crate::tl!("Create &backup copy with each save"), &mut bak, true) {
        e.changes.insert("ISAVEBAK".into(), json!(i32::from(bak)));
    }
    extra_check(app, d, e, (65.0, 578.0), crate::tl!("Maintain a lo&g file"), "LOGFILEMODE", false);
    extra_field(app, d, e, [68.0, 599.0, 140.0, 633.0], "TEMPEXT", "ac$");
    d.text(149.0, 619.0, crate::tl!("File extension for tem&porary files"), true);
    if d.button([66.0, 650.0, 267.0, 682.0], crate::tl!("Digital Signatures..."), true, false) {
        st.sub = Some(Sub::DigitalSignatures);
    }
    extra_check(app, d, e, (65.0, 708.0), crate::tl!("Display digital signatur&e information"), "SIGWARN", true);

    d.group(541.0, 136.0, 1019.0, 244.0, crate::tl!("File Open"));
    extra_field(app, d, e, [557.0, 154.0, 620.0, 188.0], "RECENTFILES", "9");
    d.text(631.0, 171.0, crate::tl!("&Number of recently-used files"), true);
    extra_check(app, d, e, (557.0, 216.0), crate::tl!("Display &full path in title"), "FULLPATHTITLE", false);

    d.group(541.0, 266.0, 1019.0, 354.0, crate::tl!("Application Menu"));
    extra_field(app, d, e, [557.0, 294.0, 620.0, 328.0], "MENURECENT", "50");
    d.text(631.0, 311.0, crate::tl!("Number of recently-used &files"), true);

    d.group(541.0, 376.0, 1019.0, 512.0, crate::tl!("External References (Xrefs)"));
    d.text(557.0, 404.0, crate::tl!("Demand load &Xrefs:"), true);
    extra_combo(app, d, e, [559.0, 421.0, 965.0, 449.0], "XLOADCTL", &["Disabled", "Enabled", "Enabled with copy"], 2);
}

/// Plot and Publish tab.
pub(super) fn plot(app: &CadApp, d: &mut Dlg<'_>, e: &mut Edits) {
    d.group(50.0, 136.0, 539.0, 292.0, crate::tl!("Default plot settings for new drawings"));
    let last = super::acad::extra_num(app, "PLOTDEFAULT", 0.0) as usize;
    if d.radio(65.0, 168.0, crate::tl!("Use as default output devi&ce"), last == 0, true) {
        e.extras.push(("PLOTDEFAULT".into(), json!(0)));
    }
    let devices = cadcraft_engine::cmd::plotters::device_names();
    let current = super::acad::extra_str(app, "PLOTDEVICE", devices.first().map_or("", String::as_str));
    let printer = |p: &egui::Painter, s: Rect, _: usize| {
        p.rect_filled(Rect::from_min_size(s.min + vec2(1.0, 5.0), vec2(11.0, 6.0)), 1.0, Color32::from_gray(90));
        p.rect_filled(Rect::from_min_size(s.min + vec2(3.0, 1.0), vec2(7.0, 5.0)), 0.0, Color32::WHITE);
        p.rect_stroke(
            Rect::from_min_size(s.min + vec2(3.0, 1.0), vec2(7.0, 5.0)),
            0.0,
            Stroke::new(1.0, Color32::from_gray(90)),
            egui::StrokeKind::Inside,
        );
    };
    if let Some(i) = d.combo([92.0, 181.0, 498.0, 214.0], crate::tl!("Default output device"), &current, &devices, last == 0, Some(&printer)) {
        e.extras.push(("PLOTDEVICE".into(), json!(devices[i])));
    }
    if d.radio(65.0, 233.0, crate::tl!("Use last successf&ul plot settings"), last == 1, true) {
        e.extras.push(("PLOTDEFAULT".into(), json!(1)));
    }
    d.button([66.0, 252.0, 393.0, 284.0], crate::tl!("Add or Configure Plotters..."), false, false);

    d.group(47.0, 306.0, 539.0, 402.0, crate::tl!("Plot to file"));
    d.text(65.0, 339.0, crate::tl!("&Default location for plot to file operations:"), true);
    extra_field(app, d, e, [62.0, 356.0, 430.0, 390.0], "PLOTTOFILEPATH", "");
    d.button([440.0, 357.0, 467.0, 389.0], "...", false, false);

    d.group(47.0, 416.0, 539.0, 489.0, crate::tl!("Background processing options"));
    d.text(63.0, 441.0, crate::tl!("Enable background plot when:"), true);
    extra_check(app, d, e, (90.0, 469.0), crate::tl!("Plotti&ng"), "BGPLOT_PLOT", false);
    extra_check(app, d, e, (241.0, 469.0), crate::tl!("Publishing"), "BGPLOT_PUBLISH", true);

    d.group(47.0, 506.0, 539.0, 617.0, crate::tl!("Plot and publish log file"));
    let log = super::acad::extra_bool(app, "PLOTLOG", true);
    extra_check(app, d, e, (61.0, 538.0), crate::tl!("Automatically save plot and publish log"), "PLOTLOG", true);
    extra_radios(
        app,
        d,
        e,
        "PLOTLOGKIND",
        0,
        &[(90.0, 568.0, crate::tl!("Save one &continuous plot log")), (90.0, 601.0, crate::tl!("Save one &log per plot"))],
        log,
    );

    d.group(47.0, 636.0, 539.0, 725.0, crate::tl!("Auto publish"));
    extra_check(app, d, e, (65.0, 663.0), crate::tl!("Automatic Publish"), "AUTOPUBLISH", false);
    d.button([66.0, 683.0, 393.0, 715.0], crate::tl!("Aut&omatic Publish Settings..."), false, false);

    d.group(548.0, 136.0, 1026.0, 514.0, crate::tl!("General plot options"));
    d.text(564.0, 166.0, crate::tl!("When changing the plot device:"), true);
    extra_radios(
        app,
        d,
        e,
        "PLOTPAPERSIZE",
        0,
        &[(602.0, 198.0, crate::tl!("&Keep the layout paper size if possible")), (602.0, 233.0, crate::tl!("Use the plot device paper si&ze"))],
        true,
    );
    d.text(566.0, 269.0, crate::tl!("System printer spool a&lert:"), true);
    extra_combo(
        app,
        d,
        e,
        [566.0, 289.0, 972.0, 317.0],
        "SPOOLALERT",
        &[
            "Always alert (and log errors)",
            "Alert first time only (and log errors)",
            "Never alert (and log first error)",
            "Never alert (do not log errors)",
        ],
        0,
    );
    d.text(566.0, 341.0, crate::tl!("OLE plot &quality:"), true);
    extra_combo(app, d, e, [566.0, 361.0, 972.0, 389.0], "OLEQUALITY", &["Monochrome", "Low graphics", "High graphics", "Automatically select"], 3);
    d.drawing_mark(569.0, 412.0);
    extra_check(app, d, e, (604.0, 421.0), crate::tl!("&Use OLE application when plotting OLE objects"), "OLESTARTUP", false);
    extra_check(app, d, e, (568.0, 475.0), crate::tl!("&Hide system printers"), "HIDESYSPRINTERS", false);

    d.group(548.0, 539.0, 1026.0, 617.0, crate::tl!("Specify plot offset relative to"));
    extra_radios(app, d, e, "PLOTOFFSET", 0, &[(561.0, 576.0, crate::tl!("Printa&ble area")), (762.0, 576.0, crate::tl!("Edge of paper"))], true);
    d.button([549.0, 637.0, 864.0, 669.0], crate::tl!("Plot S&tamp Settings..."), false, false);
    d.button([549.0, 692.0, 864.0, 724.0], crate::tl!("Plot &Style Table Settings..."), false, false);
}
