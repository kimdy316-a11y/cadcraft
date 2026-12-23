//! RENAME as AutoCAD's dialog: Named Objects on the left, the objects of that kind under Items,
//! Old Name and Rename To, the Rename To: button that renames and stays, and OK, Cancel and Help.
//! A name already taken is refused with a message, as AutoCAD refuses it; the renaming goes
//! through the registered RENAME command.
use crate::CadApp;
use crate::win32;
use cadcraft_doc::Drawing;
use egui::{Color32, FontId, Rect, Sense, Stroke, pos2, vec2};
use serde_json::json;

/// The Named Objects list, as AutoCAD LT's: the label, the RENAME table and its noun in the
/// "already exists" message. Kinds this drawing format has no table for list no items.
const TABLES: &[(&str, &str, &str)] = &[
    ("Blocks", "block", "block"),
    ("Detail view styles", "", "detail view style"),
    ("Dimension styles", "dimstyle", "dimension style"),
    ("Layers", "layer", "layer"),
    ("Linetypes", "linetype", "linetype"),
    ("Materials", "", "material"),
    ("Multileader styles", "mleaderstyle", "multileader style"),
    ("Section view styles", "", "section view style"),
    ("Table styles", "tablestyle", "table style"),
    ("Text styles", "style", "text style"),
    ("UCSs", "ucs", "ucs"),
    ("Viewports", "vport", "viewport configuration"),
    ("Views", "view", "view"),
];

pub(super) struct State {
    uid: u64,
    /// The Named Objects row.
    kind: usize,
    selected: String,
    new_name: String,
    /// The message a refused name gets, while it is shown.
    message: Option<String>,
    table: &'static str,
    error: Option<String>,
}

fn names<'a>(d: &'a Drawing, table: &str, filter: &str) -> Vec<&'a str> {
    let mut names: Vec<&str> = match table {
        "block" => d.blocks.values().filter(|b| !b.anonymous && !b.name.starts_with('*')).map(|b| b.name.as_str()).collect(),
        "layer" => d.layers.iter().map(|x| x.name.as_str()).filter(|n| *n != "0" && !n.eq_ignore_ascii_case("Defpoints")).collect(),
        "linetype" => d
            .linetypes
            .iter()
            .map(|x| x.name.as_str())
            .filter(|n| !["ByLayer", "ByBlock", "Continuous"].iter().any(|p| n.eq_ignore_ascii_case(p)))
            .collect(),
        "style" => d.text_styles.iter().map(|x| x.name.as_str()).collect(),
        "dimstyle" => d.dim_styles.iter().map(|x| x.name.as_str()).collect(),
        "mleaderstyle" => d.mleader_styles.iter().map(|x| x.name.as_str()).collect(),
        "tablestyle" => d.table_styles.iter().map(|x| x.name.as_str()).collect(),
        "ucs" => d.ucss.iter().map(|x| x.name.as_str()).collect(),
        "view" => d.views.iter().map(|x| x.name.as_str()).collect(),
        "vport" => d.vports.iter().filter(|v| !v.is_active()).map(|v| v.name.as_str()).collect(),
        _ => Vec::new(),
    };
    let filter = filter.trim().to_lowercase();
    let styles = matches!(table, "style" | "dimstyle" | "mleaderstyle" | "tablestyle");
    names.retain(|n| !(styles && n.eq_ignore_ascii_case("Standard")) && n.to_lowercase().contains(&filter));
    names.sort_by_cached_key(|n| n.to_lowercase());
    names.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
    names
}

pub(super) fn open(app: &mut CadApp) {
    let Ok(doc) = app.session.state() else { return };
    // Layers, as AutoCAD opens it.
    let kind = TABLES.iter().position(|t| t.1 == "layer").unwrap_or(0);
    app.rename_dlg = Some(State { uid: doc.uid, kind, selected: String::new(), new_name: String::new(), message: None, table: "layer", error: None });
    app.ui.dialog = Some("rename".into());
}

impl State {
    /// Rename the chosen object to the Rename To name. A name already in use is refused with
    /// AutoCAD's message and nothing changes; `false` then.
    fn apply(&mut self, app: &mut CadApp) -> bool {
        let to = self.new_name.trim().to_string();
        if self.selected.is_empty() || to.is_empty() || to == self.selected {
            return true;
        }
        let noun = TABLES.iter().find(|t| t.1 == self.table).map_or("object", |t| t.2);
        let taken = app.session.doc().ok().is_some_and(|d| {
            names(d, self.table, "").iter().any(|n| n.eq_ignore_ascii_case(&to) && !n.eq_ignore_ascii_case(&self.selected))
                || (matches!(self.table, "style" | "dimstyle" | "mleaderstyle" | "tablestyle") && to.eq_ignore_ascii_case("Standard"))
                || (self.table == "layer" && (to == "0" || to.eq_ignore_ascii_case("Defpoints")))
        });
        if taken {
            let msg = format!("A {noun} named \"{to}\" already exists.");
            self.error = Some(msg.clone());
            self.message = Some(msg);
            return false;
        }
        match app.run("rename", json!({"table": self.table, "from": self.selected, "to": to})) {
            Ok(_) => {
                self.selected = to;
                self.error = None;
                true
            }
            Err(e) => {
                self.error = Some(e.clone());
                self.message = Some(e);
                false
            }
        }
    }
}

/// A list box of the dialog: `rows`, the `selected` one marked, in `r` (capture pixels).
/// Returns the clicked row.
fn list(d: &mut win32::Dlg<'_>, r: [f32; 4], name: &str, rows: &[&str], selected: Option<usize>) -> Option<usize> {
    let rect = d.r(r[0], r[1], r[2], r[3]);
    let p = d.ui.painter().clone();
    p.rect_filled(rect, 0.0, Color32::WHITE);
    p.rect_stroke(rect, 0.0, Stroke::new(1.0, Color32::from_gray(0x82)), egui::StrokeKind::Inside);
    let row_h = 20.0;
    let mut clicked = None;
    let inner = rect.shrink(1.5);
    d.ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
        ui.set_clip_rect(inner);
        egui::ScrollArea::vertical().id_salt(name).max_height(inner.height()).auto_shrink([false, false]).show(ui, |ui| {
            for (i, row) in rows.iter().enumerate() {
                let (rr, resp) = ui.allocate_exact_size(vec2(inner.width() - 12.0, row_h), Sense::click());
                let on = selected == Some(i);
                resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::ListBoxOption, true, on, *row));
                if on {
                    ui.painter().rect_filled(rr, 0.0, Color32::from_rgb(0x00, 0x78, 0xD7));
                } else if resp.hovered() {
                    ui.painter().rect_filled(rr, 0.0, Color32::from_rgb(0xE5, 0xF1, 0xFB));
                }
                let color = if on { Color32::WHITE } else { win32::TEXT };
                ui.painter().text(pos2(rr.left() + 2.0, rr.center().y), egui::Align2::LEFT_CENTER, *row, FontId::proportional(win32::FONT), color);
                if resp.clicked() {
                    clicked = Some(i);
                }
            }
        });
    });
    clicked
}

pub(super) fn dialog(app: &mut CadApp, ctx: &egui::Context, open: &mut bool) {
    let Some(mut st) = app.rename_dlg.take() else {
        *open = false;
        return;
    };
    if app.session.state().ok().map(|d| d.uid) != Some(st.uid) {
        *open = false;
        return;
    }
    let Ok(d) = app.session.doc() else {
        *open = false;
        return;
    };
    st.table = TABLES.get(st.kind).map_or("", |t| t.1);
    let items: Vec<String> = names(d, st.table, "").into_iter().map(str::to_string).collect();
    if !st.selected.is_empty() && !items.contains(&st.selected) {
        st.selected.clear();
    }
    let mut pressed = None;
    let mut rename_to = false;
    let asking = st.message.is_some();
    win32::with_light(ctx, || {
        let shown = win32::window(ctx, "rename", crate::tl!("Rename"), vec2(900.0, 776.0), |w| {
            w.text(27.0, 87.0, "&Named Objects", true);
            let kinds: Vec<&str> = TABLES.iter().map(|t| crate::i18n::t(t.0)).collect();
            if let Some(k) = list(w, [27.0, 111.0, 326.0, 558.0], "rename_kinds", &kinds, Some(st.kind))
                && k != st.kind
            {
                st.kind = k;
                st.selected.clear();
                st.new_name.clear();
            }
            w.text(368.0, 87.0, "&Items", true);
            let rows: Vec<&str> = items.iter().map(String::as_str).collect();
            let at = items.iter().position(|n| *n == st.selected);
            if let Some(i) = list(w, [368.0, 111.0, 864.0, 558.0], "rename_items", &rows, at) {
                st.selected = items[i].clone();
                st.new_name.clear();
            }
            w.text(27.0, 603.0, "&Old Name:", true);
            let mut old = st.selected.clone();
            w.edit([368.0, 578.0, 863.0, 629.0], &mut old, "Old Name", true);
            let ready = !st.selected.is_empty() && !st.new_name.trim().is_empty();
            rename_to = w.button([27.0, 648.0, 266.0, 696.0], "&Rename To:", ready, false);
            let edit = w.edit([368.0, 648.0, 863.0, 698.0], &mut st.new_name, "Rename To", !st.selected.is_empty());
            if ready && edit.lost_focus() && w.ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                pressed = Some("OK");
            }
            if w.button([377.0, 716.0, 515.0, 764.0], "OK", true, true) {
                pressed = Some("OK");
            }
            if w.button([549.0, 716.0, 687.0, 764.0], "Cancel", true, false) {
                pressed = Some("Cancel");
            }
            w.button([717.0, 716.0, 855.0, 764.0], "&Help", false, false);
        });
        if let Some((_, true)) = shown
            && !asking
        {
            pressed = Some("Cancel");
        }
        if let Some(msg) = st.message.clone() {
            // The refusal, as AutoCAD's message box: the dialog waits until it is closed.
            let r = win32::window_in(ctx, "rename_message", crate::tl!("Rename"), vec2(520.0, 200.0), egui::Order::Foreground, |w| {
                let c = w.p(46.0, 90.0);
                w.ui.painter().circle_filled(c, 13.0, Color32::from_rgb(0xD1, 0x34, 0x38));
                w.ui.painter().text(c, egui::Align2::CENTER_CENTER, "!", FontId::proportional(15.0), Color32::WHITE);
                let at = w.p(80.0, 90.0);
                let resp = w.ui.interact(Rect::from_min_size(at - vec2(0.0, 8.0), vec2(300.0, 16.0)), w.id("message"), Sense::hover());
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &msg));
                w.ui.painter().text(at, egui::Align2::LEFT_CENTER, &msg, FontId::proportional(win32::FONT), win32::TEXT);
                w.button([380.0, 146.0, 498.0, 186.0], "OK", true, true)
            });
            if r.is_some_and(|(ok, close)| ok || close) || ctx.input(|i| i.key_pressed(egui::Key::Enter)) {
                st.message = None;
            }
        }
    });
    if asking {
        app.rename_dlg = Some(st);
        return;
    }
    match pressed {
        Some("OK") => {
            if st.apply(app) {
                *open = false;
                return;
            }
        }
        Some(_) => {
            *open = false;
            return;
        }
        None if rename_to && st.apply(app) => st.new_name.clear(),
        None => {}
    }
    app.rename_dlg = Some(st);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Services;
    use cadcraft_engine::Session;
    #[test]
    fn rename_with_inline_inputs_renames_block_without_opening_dialog() {
        let mut app = CadApp::new(Session::new(), Services::default());
        let circle = app.run("circle", json!({"center": [0, 0], "radius": 1})).unwrap();
        app.run(
            "block",
            json!({
                "name": "Old",
                "base": [0, 0],
                "handles": [circle["handle"]],
                "keep": "convert"
            }),
        )
        .unwrap();

        app.cmdline("RENAME block Old New");

        assert!(app.ui.dialog.is_none());
        let drawing = app.session.doc().unwrap();
        assert!(names(drawing, "block", "Old").is_empty());
        assert_eq!(names(drawing, "block", "New"), ["New"]);
    }
    #[test]
    fn rename_dialog_uses_the_active_drawing_and_keeps_prompt_and_json_forms() {
        let mut app = CadApp::new(Session::new(), Services::default());
        for name in ["Zulu", "alpha"] {
            app.run("layer.new", json!({"name":name})).unwrap();
        }
        app.cmdline("RENAME");
        assert_eq!(app.ui.dialog.as_deref(), Some("rename"));
        let mut st = app.rename_dlg.take().unwrap();
        st.table = "block";
        let circle = app.run("circle", json!({"center":[0,0], "radius":1})).unwrap();
        app.run("block", json!({"name":"Window 01","base":[0,0],"handles":[circle["handle"]],"keep":"convert"})).unwrap();
        assert_eq!(names(app.session.doc().unwrap(), st.table, "WINDOW"), ["Window 01"]);
        st.selected = "Window 01".into();
        st.new_name = "Window A".into();
        st.apply(&mut app);
        assert!(st.error.is_none());
        assert!(app.session.doc().unwrap().model.iter().any(|e| matches!(&e.kind,cadcraft_doc::EntityKind::Insert(i) if i.block == "Window A")));
        st.table = "layer";
        assert_eq!(names(app.session.doc().unwrap(), st.table, "ALP"), ["alpha"]);
        st.selected = "alpha".into();
        st.new_name = "Zulu".into();
        st.apply(&mut app);
        assert!(st.error.is_some());
        st.new_name = "Atelier".into();
        st.apply(&mut app);
        assert!(st.error.is_none());
        assert!(app.session.doc().unwrap().layer("Atelier").is_some());
        app.ui.dialog = None;
        app.cmdline("-RENAME");
        assert!(app.session.prompting());
        assert!(app.ui.dialog.is_none());
    }
}
