//! Block Definition dialog (BLOCK typed, or Draw > Block > Make...): name, base point, objects
//! and what becomes of them, behaviour, insertion units and description in one window, then the
//! engine `block` command. `-BLOCK` and JSON calls keep the command-line prompts.

use egui::vec2;
use serde_json::json;

use crate::CadApp;
use crate::theme::Tokens;

const DIALOG: &str = "block";

/// Which canvas pick the hidden dialog is waiting for.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Pending {
    Objects,
    Base,
    /// The Quick Select window is open; its selection comes back as the objects.
    QuickSelect,
}

/// What becomes of the selected objects once the block is defined.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Keep {
    Retain,
    #[default]
    Convert,
    Delete,
}

impl Keep {
    fn param(self) -> &'static str {
        match self {
            Keep::Retain => "retain",
            Keep::Convert => "convert",
            Keep::Delete => "delete",
        }
    }
}

/// Dialog state while BLOCK is open.
pub struct State {
    pub name: String,
    /// Base point: asked for on the drawing after OK.
    pub base_on_screen: bool,
    pub base: [String; 3],
    /// Objects: selected on the drawing after OK.
    pub objects_on_screen: bool,
    pub handles: Vec<String>,
    pub keep: Keep,
    pub annotative: bool,
    pub scale_uniformly: bool,
    pub explodable: bool,
    /// INSUNITS code of the block.
    pub units: i64,
    pub description: String,
    pub open_in_editor: bool,
    pub error: Option<String>,
    /// The name is already a block: asking whether to redefine it.
    asking_redefine: bool,
    show_help: bool,
    pending: Option<Pending>,
    /// After OK with "Specify on-screen": the picks run one after the other, then the block is made.
    finishing: bool,
    pick_uid: Option<u64>,
    /// The drawing the dialog was opened on (`DocState::uid`).
    uid: Option<u64>,
}

impl Default for State {
    fn default() -> Self {
        State {
            name: String::new(),
            base_on_screen: false,
            base: ["0".into(), "0".into(), "0".into()],
            objects_on_screen: false,
            handles: Vec::new(),
            keep: Keep::Convert,
            annotative: false,
            scale_uniformly: false,
            explodable: true,
            units: 0,
            description: String::new(),
            open_in_editor: false,
            error: None,
            asking_redefine: false,
            show_help: false,
            pending: None,
            finishing: false,
            pick_uid: None,
            uid: None,
        }
    }
}

/// BLOCK (or B, BMAKE) typed alone or chosen from a menu or toolbar: open the window, with the
/// objects already selected as its objects. A JSON call runs the engine command as before.
pub fn route(app: &mut CadApp, id: &str, params: &serde_json::Value) -> Option<Result<serde_json::Value, String>> {
    if !matches!(id, "block" | "b" | "bmake") || !params.is_null() {
        return None;
    }
    let st = app.session.state().ok()?;
    let handles = st.shown_selection().iter().map(|h| h.hex()).collect();
    let units = st.doc.header.i64("INSUNITS", 0);
    app.block = State { handles, units, uid: Some(st.uid), ..State::default() };
    app.ui.dialog = Some(DIALOG.into());
    Some(Ok(serde_json::Value::Null))
}

/// Called every frame: when a canvas pick (or Quick Select) the dialog was hidden for ends,
/// take what it gave and show the dialog again, or go on making the block after OK.
pub fn resume(app: &mut CadApp) {
    let Some(pending) = app.block.pending else { return };
    if pending == Pending::QuickSelect {
        if app.ui.dialog.as_deref() == Some("qselect") {
            return;
        }
        app.block.pending = None;
        if let Ok(st) = app.session.state()
            && Some(st.uid) == app.block.uid
        {
            app.block.handles = st.shown_selection().iter().map(|h| h.hex()).collect();
            app.ui.dialog = Some(DIALOG.into());
        }
        return;
    }
    if app.session.running.is_some() {
        return;
    }
    let picks = app.session.wblock_picks.take();
    let same_drawing = app.session.state().ok().map(|s| s.uid) == app.block.pick_uid;
    app.block.pending = None;
    app.block.pick_uid = None;
    if !same_drawing {
        return;
    }
    let got = match (pending, picks) {
        (Pending::Objects, Some(p)) => {
            app.block.handles = p.handles.iter().map(|h| h.hex()).collect();
            true
        }
        (Pending::Base, Some(p)) => match p.base {
            Some(b) => {
                app.block.base = [fmt(b.x), fmt(b.y), app.block.base[2].clone()];
                true
            }
            None => false,
        },
        _ => false,
    };
    if app.block.finishing {
        // Esc during the on-screen picks after OK: nothing is made, the dialog comes back.
        if !got {
            app.block.finishing = false;
            app.ui.dialog = Some(DIALOG.into());
            return;
        }
        if pending == Pending::Base && app.block.objects_on_screen {
            start_pick(app, Pending::Objects);
            return;
        }
        app.block.finishing = false;
        if !make(app) {
            app.ui.dialog = Some(DIALOG.into());
        }
        return;
    }
    // A pick from the dialog's buttons: back to the dialog, whether or not it gave anything.
    app.ui.dialog = Some(DIALOG.into());
}

fn fmt(v: f64) -> String {
    let s = format!("{v:.8}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.into() }
}

/// Hide the dialog and run a canvas pick (WBLOCKPICK: base point or objects).
fn start_pick(app: &mut CadApp, mode: Pending) {
    app.block.pending = Some(mode);
    app.block.error = None;
    app.block.pick_uid = app.session.state().ok().map(|s| s.uid);
    app.session.wblock_picks = None;
    app.ui.dialog = None;
    app.start("wblockpick");
    if app.session.running.is_none() {
        app.block.pending = None;
        app.block.pick_uid = None;
        app.block.finishing = false;
        app.ui.dialog = Some(DIALOG.into());
        return;
    }
    let kw = if mode == Pending::Objects { "Objects" } else { "Base" };
    if let Err(e) = app.session.input(cadcraft_engine::Input::Keyword(kw.into())) {
        app.session.echo(e.to_string());
    }
}

fn on_its_drawing(app: &CadApp) -> bool {
    app.block.uid.is_some() && app.session.state().ok().map(|s| s.uid) == app.block.uid
}

fn block_names(app: &CadApp) -> Vec<String> {
    app.session
        .doc()
        .map(|d| {
            let mut v: Vec<String> = d
                .blocks
                .values()
                .filter(|b| !b.anonymous && !b.name.starts_with('*') && b.xref_path.is_none())
                .map(|b| b.name.clone())
                .collect();
            v.sort_by_key(|n| n.to_ascii_lowercase());
            v
        })
        .unwrap_or_default()
}

fn exists(app: &CadApp, name: &str) -> bool {
    app.session.doc().is_ok_and(|d| d.blocks.keys().any(|k| k.eq_ignore_ascii_case(name)))
}

/// A titled group box of a fixed width, as the window's sections are drawn.
fn section(ui: &mut egui::Ui, title: &str, width: f32, height: f32, add: impl FnOnce(&mut egui::Ui, egui::Id)) {
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.vertical(|ui| {
            ui.set_width(width);
            ui.set_min_height(height);
            let heading = ui.strong(title);
            ui.add_space(4.0);
            add(ui, heading.id);
        });
    });
}

/// The Block Definition window.
pub fn dialog(app: &mut CadApp, ctx: &egui::Context, open: &mut bool) {
    if app.block.uid.is_none() {
        app.block.uid = app.session.state().ok().map(|s| s.uid);
    }
    if !on_its_drawing(app) {
        app.block = State::default();
        *open = false;
        return;
    }
    let t = Tokens::get();
    let names = block_names(app);
    let (mut ok, mut cancel) = (false, false);
    let mut pick: Option<Pending> = None;
    let mut redefine: Option<bool> = None;

    egui::Window::new(crate::tl!("Block Definition"))
        .id(egui::Id::unique("Block Definition"))
        .open(open)
        .collapsible(false)
        .resizable(false)
        .pivot(egui::Align2::CENTER_CENTER)
        .default_pos(ctx.content_rect().center())
        .show(ctx, |ui| {
            let b = &mut app.block;
            let col = 200.0;
            let sec_h = 180.0;

            // ── Name ───────────────────────────────────────────────────────────
            let name_label = ui.label(crate::tl!("Name:"));
            ui.horizontal(|ui| {
                let edit = ui
                    .add(egui::TextEdit::singleline(&mut b.name).desired_width(380.0).hint_text(crate::tl!("Block name")))
                    .labelled_by(name_label.id);
                if edit.changed() {
                    b.asking_redefine = false;
                }
                egui::ComboBox::from_id_salt("block_dialog_names")
                    .selected_text("")
                    .width(24.0)
                    .show_ui(ui, |ui| {
                        for n in &names {
                            if ui.selectable_label(b.name.eq_ignore_ascii_case(n), n).clicked() {
                                b.name = n.clone();
                                b.asking_redefine = false;
                            }
                        }
                    })
                    .response
                    .labelled_by(name_label.id)
                    .on_hover_text(crate::tl!("Blocks in this drawing"));
            });
            ui.add_space(6.0);

            ui.horizontal_top(|ui| {
                // ── Base point ─────────────────────────────────────────────────
                section(ui, crate::tl!("Base point"), col, sec_h, |ui, _| {
                    ui.checkbox(&mut b.base_on_screen, crate::tl!("Specify On-screen"));
                    ui.add_enabled_ui(!b.base_on_screen, |ui| {
                        if ui.button(crate::tl!("Pick point")).on_hover_text(crate::tl!("Pick the base point on the drawing")).clicked() {
                            pick = Some(Pending::Base);
                        }
                        ui.add_space(4.0);
                        egui::Grid::new("block_dialog_base").num_columns(2).spacing(vec2(6.0, 6.0)).show(ui, |ui| {
                            for (axis, v) in ["X:", "Y:", "Z:"].iter().zip(b.base.iter_mut()) {
                                let l = ui.label(*axis);
                                ui.add(egui::TextEdit::singleline(v).desired_width(140.0)).labelled_by(l.id);
                                ui.end_row();
                            }
                        });
                    });
                });

                // ── Objects ────────────────────────────────────────────────────
                section(ui, crate::tl!("Objects"), col, sec_h, |ui, _| {
                    ui.checkbox(&mut b.objects_on_screen, crate::tl!("Specify On-screen"));
                    ui.add_enabled_ui(!b.objects_on_screen, |ui| {
                        ui.horizontal(|ui| {
                            if ui.button(crate::tl!("Select objects")).on_hover_text(crate::tl!("Select the objects on the drawing")).clicked() {
                                pick = Some(Pending::Objects);
                            }
                            if crate::icons::button(ui, crate::icons::Icon::QuickSelect, 22.0, "Quick Select", false).clicked() {
                                pick = Some(Pending::QuickSelect);
                            }
                        });
                    });
                    ui.add_space(4.0);
                    ui.radio_value(&mut b.keep, Keep::Retain, crate::tl!("Retain"));
                    ui.radio_value(&mut b.keep, Keep::Convert, crate::tl!("Convert to block"));
                    ui.radio_value(&mut b.keep, Keep::Delete, crate::tl!("Delete"));
                    ui.add_space(4.0);
                    if b.objects_on_screen {
                        ui.label(crate::tl!("Objects are selected after OK"));
                    } else if b.handles.is_empty() {
                        ui.colored_label(t.warn, crate::tl!("No objects selected"));
                    } else {
                        ui.label(crate::i18n::count(b.handles.len() as u64, "{n} object selected", "{n} objects selected"));
                    }
                });

                // ── Behavior ───────────────────────────────────────────────────
                section(ui, crate::tl!("Behavior"), col, sec_h, |ui, _| {
                    if ui.checkbox(&mut b.annotative, crate::tl!("Annotative")).changed() && b.annotative {
                        b.scale_uniformly = true;
                    }
                    ui.indent("block_dialog_orient", |ui| {
                        ui.add_enabled(false, egui::Checkbox::new(&mut false, crate::tl!("Match block orientation to layout")))
                            .on_disabled_hover_text(crate::tl!("Not supported yet in this version"));
                    });
                    ui.add_space(4.0);
                    ui.add_enabled(!b.annotative, egui::Checkbox::new(&mut b.scale_uniformly, crate::tl!("Scale uniformly")))
                        .on_disabled_hover_text(crate::tl!("An annotative block always scales uniformly"));
                    ui.add_space(4.0);
                    ui.checkbox(&mut b.explodable, crate::tl!("Allow exploding"));
                });
            });

            ui.add_space(6.0);
            ui.horizontal_top(|ui| {
                // ── Settings ───────────────────────────────────────────────────
                section(ui, crate::tl!("Settings"), col, 110.0, |ui, _| {
                    let unit_label = ui.label(crate::tl!("Block unit:"));
                    let units = crate::dialogs::INSERTION_UNITS;
                    let current = usize::try_from(b.units).ok().and_then(|i| units.get(i)).copied().unwrap_or("Unitless");
                    egui::ComboBox::from_id_salt("block_dialog_units")
                        .selected_text(crate::i18n::t(current))
                        .width(180.0)
                        .show_ui(ui, |ui| {
                            for (i, n) in units.iter().enumerate() {
                                ui.selectable_value(&mut b.units, i as i64, crate::i18n::t(n));
                            }
                        })
                        .response
                        .labelled_by(unit_label.id);
                    ui.add_space(4.0);
                    ui.add_enabled(false, egui::Button::new(crate::tl!("Hyperlink...")).min_size(vec2(180.0, 0.0)))
                        .on_disabled_hover_text(crate::tl!("Not supported yet in this version"));
                });
                // ── Description ────────────────────────────────────────────────
                section(ui, crate::tl!("Description"), col * 2.0 + 14.0, 110.0, |ui, heading| {
                    ui.add(egui::TextEdit::multiline(&mut b.description).desired_width(f32::INFINITY).desired_rows(4).char_limit(255))
                        .labelled_by(heading);
                });
            });

            if b.asking_redefine {
                ui.add_space(6.0);
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    ui.colored_label(t.warn, crate::tf!("Block \"{name}\" is already defined. Redefine it?", name = b.name.trim()));
                    ui.label(crate::tl!("Its references in the drawing will show the new definition."));
                    ui.horizontal(|ui| {
                        if ui.button(crate::tl!("Redefine block")).clicked() {
                            redefine = Some(true);
                        }
                        if ui.button(crate::tl!("Do not redefine")).clicked() {
                            redefine = Some(false);
                        }
                    });
                });
            }

            if let Some(e) = &b.error {
                ui.add_space(4.0);
                ui.colored_label(t.warn, e);
            }

            if b.show_help {
                ui.add_space(6.0);
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    ui.set_width(col * 3.0 + 28.0);
                    ui.label(crate::tl!(
                        "Name the block, give its base point (typed, picked, or on the drawing after OK) and choose its objects. Retain keeps the objects as they are, Convert to block replaces them with a reference to the new block, Delete erases them. Annotative blocks scale with the annotation scale. Scale uniformly keeps X, Y and Z scale the same when inserting. Allow exploding lets EXPLODE break its references apart. Block unit is the unit the block is drawn in."
                    ));
                });
            }

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.checkbox(&mut b.open_in_editor, crate::tl!("Open in block editor"));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let size = vec2(90.0, 0.0);
                    if ui.add(egui::Button::new(crate::tl!("Help")).min_size(size)).clicked() {
                        b.show_help = !b.show_help;
                    }
                    if ui.add(egui::Button::new(crate::tl!("Cancel")).min_size(size)).clicked() {
                        cancel = true;
                    }
                    if ui.add_enabled(!b.asking_redefine, egui::Button::new(crate::tl!("OK")).min_size(size)).clicked() {
                        ok = true;
                    }
                });
            });
        });

    if crate::framework::escape_pressed(ctx) {
        cancel = true;
    }

    if let Some(mode) = pick {
        if mode == Pending::QuickSelect {
            app.block.pending = Some(Pending::QuickSelect);
            app.block.error = None;
            app.ui.dialog = Some("qselect".into());
        } else {
            start_pick(app, mode);
        }
    } else if let Some(yes) = redefine {
        app.block.asking_redefine = false;
        if yes && confirm(app, true) {
            *open = false;
        }
    } else if ok {
        if confirm(app, false) {
            *open = false;
        }
    } else if cancel {
        app.block = State::default();
        *open = false;
    }
}

/// OK: check what was entered, ask about redefining, run the on-screen picks if any, then make
/// the block. `true` when the window should close now.
pub fn confirm(app: &mut CadApp, redefine_ok: bool) -> bool {
    if !on_its_drawing(app) {
        app.block.error = Some(crate::tl!("The Block Definition window was opened on another drawing; open it again.").to_string());
        return false;
    }
    let name = app.block.name.trim().to_string();
    if name.is_empty() {
        app.block.error = Some(crate::tl!("Enter a block name.").to_string());
        return false;
    }
    if !app.block.base_on_screen && coords(app).is_none() {
        app.block.error = Some(crate::tl!("The base point must be numbers.").to_string());
        return false;
    }
    if !app.block.objects_on_screen && app.block.handles.is_empty() {
        app.block.error = Some(crate::tl!("No objects selected. Select the objects for the block.").to_string());
        return false;
    }
    if !redefine_ok && exists(app, &name) {
        app.block.asking_redefine = true;
        app.block.error = None;
        return false;
    }
    app.block.error = None;
    if app.block.base_on_screen || app.block.objects_on_screen {
        app.block.finishing = true;
        start_pick(app, if app.block.base_on_screen { Pending::Base } else { Pending::Objects });
        // The window is hidden now; `resume` makes the block after the picks.
        return app.block.pending.is_some();
    }
    make(app)
}

fn coords(app: &CadApp) -> Option<[f64; 3]> {
    let mut out = [0.0; 3];
    for (o, s) in out.iter_mut().zip(app.block.base.iter()) {
        let s = s.trim();
        *o = if s.is_empty() { 0.0 } else { s.parse::<f64>().ok().filter(|v| v.is_finite())? };
    }
    Some(out)
}

/// Run the engine `block` command with what the window holds. `true` on success.
fn make(app: &mut CadApp) -> bool {
    let Some(base) = coords(app) else {
        app.block.error = Some(crate::tl!("The base point must be numbers.").to_string());
        return false;
    };
    let b = &app.block;
    let name = b.name.trim().to_string();
    let description = b.description.split_whitespace().collect::<Vec<_>>().join(" ");
    let params = json!({
        "name": name,
        "base": base,
        "handles": b.handles,
        "keep": b.keep.param(),
        "description": description,
        "annotative": b.annotative,
        "scaleUniformly": b.scale_uniformly || b.annotative,
        "explodable": b.explodable,
        "units": b.units,
    });
    let open_editor = b.open_in_editor;
    match app.run("block", params) {
        Ok(_) => {
            app.session.echo(crate::tf!("Block \"{name}\" defined.", name = name));
            app.block = State::default();
            if open_editor && let Err(e) = app.run("bedit", json!({ "name": name })) {
                app.session.echo(e);
            }
            true
        }
        Err(e) => {
            app.block.error = Some(e);
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use cadcraft_doc::{EntityKind, Handle};
    use cadcraft_engine::geom::Vec2;
    use cadcraft_engine::{Input, Session};
    use serde_json::{Value, json};

    use super::*;
    use crate::Services;

    fn app_with_line() -> (CadApp, Handle) {
        let mut s = Session::new();
        let r = s.execute("line", &json!({ "points": [[10, 20], [15, 20]] })).unwrap();
        let h = Handle::parse_hex(r["handles"][0].as_str().unwrap()).unwrap();
        s.set_selection(Vec::new());
        (CadApp::new(s, Services::default()), h)
    }

    fn has_insert(app: &CadApp, name: &str) -> bool {
        app.session.doc().unwrap().model.iter().any(|e| matches!(&e.kind, EntityKind::Insert(i) if i.block == name))
    }

    #[test]
    fn typed_block_opens_the_window_with_the_selection_but_json_and_dash_block_do_not() {
        let (mut app, h) = app_with_line();
        assert!(route(&mut app, "block", &json!({ "name": "X" })).is_none());
        assert!(route(&mut app, "-block", &Value::Null).is_none());
        app.session.set_selection(vec![h]);
        assert!(app.cmdline("b").is_none());
        assert_eq!(app.ui.dialog.as_deref(), Some(DIALOG));
        assert_eq!(app.block.handles, vec![h.hex()]);
        assert!(app.block.explodable && app.block.keep == Keep::Convert);
    }

    #[test]
    fn ok_makes_the_block_with_its_options() {
        let (mut app, h) = app_with_line();
        app.session.set_selection(vec![h]);
        route(&mut app, "block", &Value::Null);
        app.block.name = "DOOR".into();
        app.block.base = ["10".into(), "20".into(), "0".into()];
        app.block.explodable = false;
        app.block.units = 4;
        assert!(confirm(&mut app, false));
        let b = app.session.doc().unwrap().block("DOOR").unwrap().clone();
        assert!(!b.explodable && b.units == 4);
        assert!(has_insert(&app, "DOOR"), "converted to a reference");
    }

    #[test]
    fn an_existing_name_asks_before_redefining() {
        let (mut app, h) = app_with_line();
        app.session.set_selection(vec![h]);
        route(&mut app, "block", &Value::Null);
        app.block.name = "A".into();
        app.block.keep = Keep::Retain;
        assert!(confirm(&mut app, false));
        route(&mut app, "block", &Value::Null);
        app.block.name = "a".into();
        app.block.handles = vec![h.hex()];
        assert!(!confirm(&mut app, false));
        assert!(app.block.asking_redefine);
        assert!(confirm(&mut app, true));
    }

    #[test]
    fn pick_point_and_select_objects_come_back_to_the_window() {
        let (mut app, h) = app_with_line();
        route(&mut app, "block", &Value::Null);
        start_pick(&mut app, Pending::Base);
        assert_eq!(app.ui.dialog, None, "hidden while picking");
        app.session.input(Input::Point(Vec2::new(3.0, 4.0))).unwrap();
        resume(&mut app);
        assert_eq!(app.ui.dialog.as_deref(), Some(DIALOG));
        assert_eq!((app.block.base[0].as_str(), app.block.base[1].as_str()), ("3", "4"));
        start_pick(&mut app, Pending::Objects);
        app.session.input(Input::Pick(vec![h])).unwrap();
        app.session.input(Input::Enter).unwrap();
        resume(&mut app);
        assert_eq!(app.ui.dialog.as_deref(), Some(DIALOG));
        assert_eq!(app.block.handles, vec![h.hex()]);
    }

    #[test]
    fn on_screen_picks_after_ok_then_make_the_block() {
        let (mut app, h) = app_with_line();
        route(&mut app, "block", &Value::Null);
        app.block.name = "LATER".into();
        app.block.base_on_screen = true;
        app.block.objects_on_screen = true;
        assert!(confirm(&mut app, false), "the window closes for the picks");
        app.session.input(Input::Point(Vec2::new(10.0, 20.0))).unwrap();
        resume(&mut app);
        assert!(app.session.doc().unwrap().block("LATER").is_none(), "objects still to pick");
        app.session.input(Input::Pick(vec![h])).unwrap();
        app.session.input(Input::Enter).unwrap();
        resume(&mut app);
        assert!(app.session.doc().unwrap().block("LATER").is_some());
        assert_eq!(app.ui.dialog, None);
    }

    #[test]
    fn nothing_selected_is_refused_with_a_message() {
        let (mut app, _) = app_with_line();
        route(&mut app, "block", &Value::Null);
        app.block.name = "EMPTY".into();
        assert!(!confirm(&mut app, false));
        assert!(app.block.error.is_some());
        assert!(app.session.doc().unwrap().block("EMPTY").is_none());
    }
}
