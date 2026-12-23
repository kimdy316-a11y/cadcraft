//! Find and Replace (FIND), laid out as AutoCAD LT's: Find what and Replace with (each keeping
//! what was typed before in its list), Find where (Entire drawing, Current space/layout or
//! Selected objects, with the button that picks them), List results, and Replace, Replace All,
//! Find (Find Next once a match is shown), Done and Help. The round button below opens the
//! Search Options and Text Types; List results opens the list of what was found, with Location,
//! Object Type and Text, and the buttons that zoom to a result or select results.
//!
//! The engine's `find` command does the searching and replacing. Search xrefs, Search blocks,
//! Ignore hidden items, Match diacritics, Match half or full width forms and the two hyperlink
//! types are shown as AutoCAD has them but don't narrow or widen the search yet.

use egui::{Align2, Color32, FontId, Rect, Sense, Stroke, pos2, vec2};
use serde_json::{Value, json};

use crate::CadApp;
use crate::win32::{self, Dlg};

/// One object the search hit, as the engine reports it.
#[derive(Clone, Default)]
struct Row {
    handle: String,
    kind: String,
    /// The text around the first hit, and where the hit sits inside it (characters, not bytes).
    snippet: String,
    hit: usize,
    hit_len: usize,
}

/// A `u64` from the reply as a `usize`, or 0 when it does not fit: an offset past the end of a
/// snippet is a bad reply, not a reason to fail the search that produced it.
fn as_index(v: Option<&Value>) -> usize {
    v.and_then(Value::as_u64).and_then(|n| usize::try_from(n).ok()).unwrap_or(0)
}

impl Row {
    /// Read one `matches` entry; anything missing keeps its default so a partially understood
    /// reply still lists something.
    fn from_json(v: &Value) -> Self {
        Self {
            handle: v.get("handle").and_then(Value::as_str).unwrap_or_default().to_string(),
            kind: v.get("type").and_then(Value::as_str).unwrap_or_default().to_string(),
            snippet: v.get("snippet").and_then(Value::as_str).unwrap_or_default().to_string(),
            hit: as_index(v.get("hit")),
            hit_len: as_index(v.get("hitLen")),
        }
    }

    /// The snippet in three pieces: before the hit, the hit, after it. Every slice is by
    /// character and every range is clamped, so a reply with a nonsensical offset still draws.
    fn pieces(&self) -> (String, String, String) {
        let n = self.snippet.chars().count();
        let at = self.hit.min(n);
        let end = at.saturating_add(self.hit_len).min(n);
        let before: String = self.snippet.chars().take(at).collect();
        let hit: String = self.snippet.chars().skip(at).take(end.saturating_sub(at)).collect();
        let after: String = self.snippet.chars().skip(end).collect();
        (before, hit, after)
    }
}

/// The window's state between frames, kept while it is open.
#[derive(Clone)]
struct State {
    find: String,
    replace: String,
    /// What was found and replaced before, newest first (the two lists).
    find_history: Vec<String>,
    replace_history: Vec<String>,
    /// Find where: 0 Entire drawing, 1 Current space/layout, 2 Selected objects.
    place: usize,
    /// The objects Selected objects searches.
    picked: Vec<String>,
    list: bool,
    more: bool,
    match_case: bool,
    whole_word: bool,
    wildcards: bool,
    xrefs: bool,
    blocks: bool,
    hidden: bool,
    diacritics: bool,
    widths: bool,
    attributes: bool,
    dimensions: bool,
    texts: bool,
    tables: bool,
    hyperlink_text: bool,
    hyperlinks: bool,
    /// The drawing state the rows were found in; a handle means nothing in another.
    epoch: u64,
    rows: Vec<Row>,
    /// What the rows answer: change any of it and they are found again.
    asked: Option<String>,
    /// The row shown (Find Next steps through them).
    current: Option<usize>,
}

impl Default for State {
    fn default() -> Self {
        State {
            find: String::new(),
            replace: String::new(),
            find_history: Vec::new(),
            replace_history: Vec::new(),
            place: 0,
            picked: Vec::new(),
            list: false,
            more: false,
            match_case: false,
            whole_word: false,
            wildcards: true,
            xrefs: true,
            blocks: true,
            hidden: true,
            diacritics: true,
            widths: false,
            attributes: true,
            dimensions: true,
            texts: true,
            tables: true,
            hyperlink_text: true,
            hyperlinks: true,
            epoch: 0,
            rows: Vec::new(),
            asked: None,
            current: None,
        }
    }
}

impl State {
    /// The question the rows answer, as text: compared to tell when they are stale.
    fn question(&self) -> String {
        format!(
            "{}|{}|{}|{}|{}|{:?}|{}{}{}{}",
            self.find,
            self.place,
            self.match_case,
            self.whole_word,
            self.wildcards,
            self.picked,
            self.attributes,
            self.dimensions,
            self.texts,
            self.tables
        )
    }
    /// The object types the Text Types boxes keep.
    fn types(&self) -> Vec<&'static str> {
        let mut t = Vec::new();
        if self.attributes {
            t.push("Insert");
        }
        if self.dimensions {
            t.extend(["Dimension", "MLeader", "Leader"]);
        }
        if self.texts {
            t.extend(["Text", "MText"]);
        }
        if self.tables {
            t.push("Table");
        }
        t
    }
}

thread_local! {
    /// The dialog is hidden while objects are picked for Selected objects.
    static PICKING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Bring Find and Replace back once its objects are picked. Called every frame.
pub fn reopen_after_pick(app: &mut CadApp) {
    if PICKING.with(std::cell::Cell::get) && !app.session.prompting() {
        PICKING.with(|p| p.set(false));
        let picked: Vec<String> = app.session.selection().iter().map(|h| h.hex()).collect();
        app.ui.find_picked = Some(picked);
        app.ui.dialog = Some("find".into());
    }
}

/// The objects Find where names.
fn scope(app: &CadApp, st: &State) -> Vec<String> {
    let Ok(d) = app.session.doc() else { return Vec::new() };
    match st.place {
        2 => st.picked.clone(),
        1 => d.space(&app.session.space()).map(|s| s.handles().iter().map(|h| h.hex()).collect()).unwrap_or_default(),
        _ => {
            let mut hs: Vec<String> = d.model.handles().iter().map(|h| h.hex()).collect();
            for l in d.layouts.iter() {
                hs.extend(l.entities.handles().iter().map(|h| h.hex()));
            }
            hs
        }
    }
}

/// Where an object is: Model or its layout's name.
fn location(app: &CadApp, handle: &str) -> String {
    let (Ok(d), Some(h)) = (app.session.doc(), cadcraft_doc::Handle::parse_hex(handle)) else { return String::new() };
    if d.model.get(h).is_some() {
        return crate::i18n::t("Model").to_string();
    }
    d.layouts.iter().find(|l| l.entities.get(h).is_some()).map(|l| l.name.clone()).unwrap_or_default()
}

/// Remember `text` at the top of `list` (at most 10, each once).
fn remember(list: &mut Vec<String>, text: &str) {
    if text.is_empty() {
        return;
    }
    list.retain(|t| t != text);
    list.insert(0, text.to_string());
    list.truncate(10);
}

/// Find what the dialog asks in the objects of Find where.
fn search(app: &mut CadApp, st: &mut State) {
    let params = json!({
        "find": st.find,
        "matchCase": st.match_case,
        "wholeWord": st.whole_word && !st.wildcards,
        "wildcards": st.wildcards,
        "types": st.types(),
        "handles": scope(app, st),
    });
    match app.run("find", params) {
        Ok(v) => {
            st.rows = v.get("matches").and_then(Value::as_array).map(|a| a.iter().map(Row::from_json).collect()).unwrap_or_default();
            if st.rows.is_empty() {
                app.session.echo(crate::i18n::t("No matching text was found."));
            }
        }
        Err(e) => {
            st.rows.clear();
            app.session.echo(e);
        }
    }
    st.asked = Some(st.question());
    st.epoch = app.session.doc_epoch;
    st.current = None;
    remember(&mut st.find_history, &st.find.clone());
}

/// Select `row` in the drawing and zoom to it.
fn reveal(app: &mut CadApp, st: &State, index: usize) {
    let Some(row) = st.rows.get(index) else { return };
    let Some(h) = cadcraft_doc::Handle::parse_hex(&row.handle) else { return };
    app.session.set_selection(vec![h]);
    let _ = app.run("zoom", json!({ "mode": "object" }));
}

/// Replace in one row's object, or in all of them.
fn replace(app: &mut CadApp, st: &mut State, only: Option<usize>) {
    let handles: Vec<String> = match only {
        Some(i) => st.rows.get(i).map(|r| r.handle.clone()).into_iter().collect(),
        None => st.rows.iter().map(|r| r.handle.clone()).collect(),
    };
    if handles.is_empty() {
        return;
    }
    let params = json!({
        "find": st.find,
        "replace": st.replace,
        "matchCase": st.match_case,
        "wholeWord": st.whole_word && !st.wildcards,
        "wildcards": st.wildcards,
        "handles": handles,
    });
    match app.run("find", params) {
        Ok(v) => {
            if let Some(m) = v.get("message").and_then(Value::as_str) {
                app.session.echo(m);
            }
        }
        Err(e) => app.session.echo(e),
    }
    remember(&mut st.replace_history, &st.replace.clone());
}

/// A text box with a list of what was typed in it before (Find what, Replace with).
fn history_box(d: &mut Dlg<'_>, r: [f32; 4], text: &mut String, name: &str, history: &[String]) -> egui::Response {
    let resp = d.edit([r[0], r[1], r[2] - 26.0, r[3]], text, name, true);
    let arrow = d.r(r[2] - 26.0, r[1], r[2], r[3]);
    let full = d.r(r[0], r[1], r[2], r[3]);
    let p = d.ui.painter().clone();
    p.rect_filled(arrow.shrink(1.0), 0.0, Color32::WHITE);
    p.rect_stroke(full, 3.0, Stroke::new(1.0, win32::EDGE), egui::StrokeKind::Inside);
    let a = d.ui.interact(arrow, d.id(("history", name)), Sense::click());
    a.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{} {}", win32::plain(name).0, crate::i18n::t("history"))));
    let c = arrow.center();
    let col = Color32::from_rgb(0x60, 0x60, 0x60);
    p.line_segment([c + vec2(-4.0, -2.0), c + vec2(0.0, 2.0)], Stroke::new(1.0, col));
    p.line_segment([c + vec2(0.0, 2.0), c + vec2(4.0, -2.0)], Stroke::new(1.0, col));
    egui::Popup::menu(&a).anchor(full).width(full.width()).gap(0.0).show(|ui| {
        ui.set_min_width(full.width() - 8.0);
        for item in history {
            let (row, rr) = ui.allocate_exact_size(vec2(ui.available_width(), 17.0), Sense::click());
            rr.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ListBoxOption, true, item));
            if rr.hovered() {
                ui.painter().rect_filled(row, 2.0, Color32::from_rgb(0xE5, 0xF1, 0xFB));
            }
            ui.painter().text(pos2(row.left() + 4.0, row.center().y), Align2::LEFT_CENTER, item, FontId::proportional(win32::FONT), win32::TEXT);
            if rr.clicked() {
                text.clone_from(item);
                ui.close();
            }
        }
    });
    resp
}

/// The round button that opens and closes the options (an arrow down, or up when open).
fn more_button(d: &mut Dlg<'_>, c: (f32, f32), open: bool) -> bool {
    let rect = Rect::from_center_size(d.p(c.0, c.1), vec2(21.0, 21.0));
    let resp = d.ui.interact(rect, d.id("more"), Sense::click());
    let name = if open { crate::tl!("Less Options") } else { crate::tl!("More Options") };
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    let p = d.ui.painter();
    let ink = Color32::from_rgb(0x60, 0x60, 0x60);
    if resp.hovered() {
        p.circle_filled(rect.center(), 10.0, Color32::from_rgb(0xE5, 0xF1, 0xFB));
    }
    p.circle_stroke(rect.center(), 10.0, Stroke::new(1.0, ink));
    let k = rect.center();
    let s = if open { -1.0 } else { 1.0 };
    p.line(vec![k + vec2(-4.5, -2.0 * s), k + vec2(0.0, 2.5 * s), k + vec2(4.5, -2.0 * s)], Stroke::new(1.3, ink));
    resp.on_hover_text(name).clicked()
}

/// The List results list: Location, Object Type and Text, a row for each object found.
fn result_list(app: &CadApp, d: &mut Dlg<'_>, st: &mut State, top: f32) -> Option<usize> {
    let r = d.r(18.0, top, 856.0, top + 282.0);
    let p = d.ui.painter().clone();
    p.rect_filled(r, 0.0, Color32::WHITE);
    p.rect_stroke(r, 0.0, Stroke::new(1.0, Color32::from_rgb(0x82, 0x87, 0x90)), egui::StrokeKind::Inside);
    let cols = [(26.0, "Location"), (146.0, "Object Type"), (266.0, "Text")];
    for (x, label) in cols {
        d.text(x, top + 15.0, label, true);
    }
    for x in [138.0, 258.0, 458.0] {
        let a = d.p(x, top + 3.0);
        p.line_segment([a, a + vec2(0.0, 14.0)], Stroke::new(1.0, win32::EDGE));
    }
    let mut picked = None;
    let row_h = 20.0;
    for (i, row) in st.rows.iter().enumerate().take(12) {
        let y = top + 30.0 + i as f32 * row_h;
        let rr = Rect::from_min_max(d.p(19.0, y), d.p(855.0, y + row_h));
        let resp = d.ui.interact(rr, d.id(("row", i)), Sense::click());
        let on = st.current == Some(i);
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::ListBoxOption, true, on, &row.snippet));
        if on {
            p.rect_filled(rr, 0.0, Color32::from_rgb(0xCC, 0xE8, 0xFF));
        } else if resp.hovered() {
            p.rect_filled(rr, 0.0, Color32::from_rgb(0xE5, 0xF3, 0xFF));
        }
        let cy = rr.center().y;
        let font = FontId::proportional(win32::FONT);
        p.text(pos2(d.p(26.0, 0.0).x, cy), Align2::LEFT_CENTER, location(app, &row.handle), font.clone(), win32::TEXT);
        p.text(pos2(d.p(146.0, 0.0).x, cy), Align2::LEFT_CENTER, crate::i18n::t(&row.kind), font.clone(), win32::TEXT);
        // The text with the part found in bold blue.
        let (before, hit, after) = row.pieces();
        let mut job = egui::text::LayoutJob::default();
        let plain = egui::TextFormat { font_id: font.clone(), color: win32::TEXT, ..Default::default() };
        job.append(&before, 0.0, plain.clone());
        job.append(&hit, 0.0, egui::TextFormat { font_id: font, color: win32::THUMB, ..Default::default() });
        job.append(&after, 0.0, plain);
        let g = d.ui.fonts_mut(|f| f.layout_job(job));
        p.galley(pos2(d.p(266.0, 0.0).x, cy - g.size().y / 2.0), g, win32::TEXT);
        if resp.clicked() {
            st.current = Some(i);
            picked = Some(i);
        }
    }
    picked
}

/// Search Options and Text Types, under the buttons when the round button opened them.
fn options(d: &mut Dlg<'_>, st: &mut State, top: f32) {
    d.text(27.0, top + 15.0, "Search Options", true);
    let ys = [43.0, 81.0, 117.0, 152.0, 185.0, 219.0, 252.0, 290.0];
    let wild = st.wildcards;
    let boxes: [(&str, &mut bool, bool); 8] = [
        ("&Match case", &mut st.match_case, true),
        ("Find &whole words only", &mut st.whole_word, !wild),
        ("&Use wildcards", &mut st.wildcards, true),
        ("Search &xrefs", &mut st.xrefs, true),
        ("Search &blocks", &mut st.blocks, true),
        ("&Ignore hidden items", &mut st.hidden, true),
        ("Match dia&critics", &mut st.diacritics, true),
        ("Match &half or full width forms", &mut st.widths, true),
    ];
    for ((label, on, enabled), y) in boxes.into_iter().zip(ys) {
        d.check(43.0, top + y, label, on, enabled);
    }
    d.text(506.0, top + 15.0, "Text Types", true);
    let ys = [50.0, 86.0, 122.0, 155.0, 188.0, 221.0];
    let boxes: [(&str, &mut bool); 6] = [
        ("Block attribute &value", &mut st.attributes),
        ("&Dimension or leader text", &mut st.dimensions),
        ("&Single-line or multiline text", &mut st.texts),
        ("&Table text", &mut st.tables),
        ("Hyperlink descri&ption", &mut st.hyperlink_text),
        ("Hyperlin&k", &mut st.hyperlinks),
    ];
    for ((label, on), y) in boxes.into_iter().zip(ys) {
        d.check(524.0, top + y, label, on, true);
    }
}

/// The Find and Replace window.
pub fn dialog(app: &mut CadApp, ctx: &egui::Context, open: &mut bool) {
    let sid = egui::Id::unique("find_state");
    let mut st: State = ctx.data_mut(|d| d.get_temp(sid)).unwrap_or_default();
    if let Some(picked) = app.ui.find_picked.take() {
        st.picked = picked;
        st.place = 2;
    }
    // Rows found in another state of the drawing name other objects now.
    if st.epoch != app.session.doc_epoch || st.asked.as_ref() != Some(&st.question()) {
        st.rows.clear();
        st.current = None;
        st.asked = None;
    }
    let list_h = if st.list { 295.0 } else { 0.0 };
    let more_h = if st.more { 320.0 } else { 0.0 };
    let size = egui::vec2(923.0, 285.0 + list_h + more_h);
    let mut act: Option<&str> = None;
    let mut chosen = None;
    win32::with_light(ctx, || {
        let shown = win32::window(ctx, "find", crate::tl!("Find and Replace"), size, |d| {
            d.text(18.0, 72.0, "Find &what:", true);
            let r = history_box(d, [18.0, 88.0, 533.0, 114.0], &mut st.find, "Find &what:", &st.find_history.clone());
            if r.lost_focus() && d.ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                act = Some("find");
            }
            d.text(18.0, 148.0, "Replace wi&th:", true);
            history_box(d, [18.0, 164.0, 533.0, 190.0], &mut st.replace, "Replace wi&th:", &st.replace_history.clone());
            d.text(581.0, 72.0, "Find w&here:", true);
            let places = [
                crate::tl!("Entire drawing").to_string(),
                crate::tl!("Current space/layout").to_string(),
                crate::tl!("Selected objects").to_string(),
            ];
            if let Some(i) = d.combo([581.0, 88.0, 792.0, 114.0], "Find w&here:", &places[st.place.min(2)].clone(), &places, true, None) {
                st.place = i;
                if i == 2 {
                    st.picked = app.session.selection().iter().map(|h| h.hex()).collect();
                }
            }
            if d.icon_button([811.0, 86.0, 844.0, 118.0], crate::tl!("Select objects"), crate::icons::Icon::QuickSelect, true) {
                act = Some("pick");
            }
            d.check(18.0, 223.0, "&List results", &mut st.list, true);
            let line_y = d.p(0.0, 221.0).y;
            d.ui.painter().hline(d.p(254.0, 0.0).x..=d.p(911.0, 0.0).x, line_y, Stroke::new(1.0, Color32::from_rgb(0xA0, 0xA0, 0xA0)));
            if st.list {
                if let Some(i) = result_list(app, d, &mut st, 245.0) {
                    chosen = Some(i);
                }
                let has = st.current.is_some();
                if d.icon_button([867.0, 250.0, 900.0, 282.0], crate::tl!("Zoom to highlighted result"), crate::icons::Icon::ZoomWindow, has) {
                    act = Some("zoom");
                }
                if d.icon_button(
                    [867.0, 342.0, 900.0, 374.0],
                    crate::tl!("Create selection set (all)"),
                    crate::icons::Icon::SelectAll,
                    !st.rows.is_empty(),
                ) {
                    act = Some("select_all");
                }
                if d.icon_button([867.0, 397.0, 900.0, 429.0], crate::tl!("Create selection set (highlighted)"), crate::icons::Icon::QuickSelect, has)
                {
                    act = Some("select_one");
                }
            }
            let by = 249.0 + list_h;
            if more_button(d, (41.0, by + 14.0), st.more) {
                st.more = !st.more;
            }
            let typed = !st.find.is_empty();
            let next = !st.list && st.current.is_some();
            let buttons: [(f32, &str, bool, &str); 5] = [
                (225.0, "&Replace", typed && st.current.is_some(), "replace"),
                (374.0, "Replace &All", typed, "replace_all"),
                (520.0, if next { "&Find Next" } else { "&Find" }, typed, "find"),
                (655.0, "Done", true, "done"),
                (798.0, "Help", true, "help"),
            ];
            for (x, label, enabled, name) in buttons {
                if d.button([x, by, x + 113.0, by + 27.0], label, enabled, name == "find" && typed) {
                    act = Some(name);
                }
            }
            if st.more {
                options(d, &mut st, by + 25.0);
            }
        });
        if let Some((_, true)) = shown {
            act = Some("done");
        }
    });
    if let Some(i) = chosen {
        reveal(app, &st, i);
    }
    match act {
        Some("find") => {
            if st.asked.is_none() {
                search(app, &mut st);
            }
            if !st.rows.is_empty() {
                // Without the list each Find steps to the next object found, from the first.
                let n = if st.list { st.current.unwrap_or(0) } else { st.current.map_or(0, |i| (i + 1) % st.rows.len()) };
                st.current = Some(n);
                reveal(app, &st, n);
            }
        }
        Some("replace") => {
            let at = st.current;
            replace(app, &mut st, at);
            search(app, &mut st);
            if !st.rows.is_empty() {
                let n = at.unwrap_or(0).min(st.rows.len() - 1);
                st.current = Some(n);
                reveal(app, &st, n);
            }
        }
        Some("replace_all") => {
            if st.asked.is_none() {
                search(app, &mut st);
            }
            replace(app, &mut st, None);
            search(app, &mut st);
        }
        Some("zoom") => {
            if let Some(i) = st.current {
                reveal(app, &st, i);
            }
        }
        Some("select_all") => {
            let hs: Vec<cadcraft_doc::Handle> = st.rows.iter().filter_map(|r| cadcraft_doc::Handle::parse_hex(&r.handle)).collect();
            app.session.set_selection(hs);
        }
        Some("select_one") => {
            if let Some(h) = st.current.and_then(|i| st.rows.get(i)).and_then(|r| cadcraft_doc::Handle::parse_hex(&r.handle)) {
                app.session.set_selection(vec![h]);
            }
        }
        Some("pick") => {
            PICKING.with(|p| p.set(true));
            app.session.set_selection(Vec::new());
            app.start("select");
            *open = false;
        }
        Some("done") => *open = false,
        _ => {}
    }
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) && act != Some("pick") {
        *open = false;
    }
    // The typed text and the switches are kept for the next FIND in this session, as AutoCAD
    // keeps them; the rows go with the window.
    if !*open {
        st.rows.clear();
        st.current = None;
        st.asked = None;
    }
    ctx.data_mut(|d| d.insert_temp(sid, st));
}
