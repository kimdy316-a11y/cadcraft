//! The Hatch Editor tab: with hatches selected and no command running, the ribbon's place holds
//! their settings, as AutoCAD's contextual Hatch Editor tab does: Boundaries (Pick Points, Select,
//! Remove, Recreate), the pattern gallery, Properties (type, colour, background, transparency,
//! angle, scale), Origin (Set Origin), Options (Associative, Annotative, Match Properties) and
//! Close Hatch Editor. A change applies to the selected hatches at once.

use cadcraft_doc::{EntityKind, Hatch};
use cadcraft_engine::Input;
use egui::vec2;
use serde_json::{Value, json};

use crate::CadApp;
use crate::hatchbar::{big, color_combo, gallery, panel, small};
use crate::icons::Icon;
use crate::theme::Tokens;

/// The selected hatches when the selection is hatches only and nothing is running.
fn selected(app: &CadApp) -> Option<(Vec<String>, Hatch, cadcraft_doc::Entity)> {
    if app.session.running.is_some() {
        return None;
    }
    let d = app.session.doc().ok()?;
    let sel = app.session.selection();
    let first = d.entity(*sel.first()?)?;
    let EntityKind::Hatch(h) = &first.kind else { return None };
    sel.iter()
        .all(|s| matches!(d.entity(*s).map(|e| &e.kind), Some(EntityKind::Hatch(_))))
        .then(|| (sel.iter().map(|s| s.hex()).collect(), h.clone(), (**first).clone()))
}

/// Whether the tab takes the ribbon's place now.
pub fn active(app: &CadApp) -> bool {
    selected(app).is_some()
}

/// What a control asks for.
enum Do {
    /// Change the hatches through `properties.set`.
    Set(Value),
    /// Start HATCHEDIT on them and answer its option.
    Edit(&'static str),
    /// Deselect them: the tab closes.
    Close,
}

/// The tab, in the ribbon's place.
pub fn show(app: &mut CadApp, ui: &mut egui::Ui, height: f32) {
    let t = Tokens::get();
    let Some((ids, h, e)) = selected(app) else { return };
    let Ok(d) = app.session.doc() else { return };
    let choices = cadcraft_engine::pattern_choices_in(d);
    let mut todo: Vec<Do> = Vec::new();
    let set = |v: Value| -> Do {
        let mut p = json!({ "handles": ids });
        if let (Some(o), Value::Object(v)) = (p.as_object_mut(), v) {
            o.extend(v);
        }
        Do::Set(p)
    };
    egui::Panel::top("cc_home_bar").exact_size(height).frame(egui::Frame::NONE.fill(t.chrome)).show(ui, |ui| {
        let full = ui.max_rect();
        egui::ScrollArea::horizontal().id_salt("hatch_editor_scroll").show(ui, |ui| {
            ui.set_height(full.height());
            ui.horizontal_top(|ui| {
                panel(ui, "Boundaries", |ui| {
                    if big(ui, Icon::Plus, "Pick Points", false) {
                        todo.push(Do::Edit("add Point"));
                    }
                    ui.vertical(|ui| {
                        if small(ui, Icon::SelectObjects, "Select", false) {
                            todo.push(Do::Edit("add Object"));
                        }
                        if small(ui, Icon::Erase, "Remove", false) {
                            todo.push(Do::Edit("remove Boundary"));
                        }
                        if small(ui, Icon::Polyline, "Recreate", false) {
                            todo.push(Do::Edit("recreate Boundary"));
                        }
                    });
                });
                panel(ui, "Pattern", |ui| {
                    if let Some(name) = gallery(ui, &h.pattern, &choices) {
                        todo.push(set(json!({ "pattern": name })));
                    }
                });
                panel(ui, "Properties", |ui| {
                    egui::Grid::new("hatch_editor_props").num_columns(2).spacing(vec2(6.0, 3.0)).show(ui, |ui| {
                        let l = ui.label(crate::tl!("Hatch type"));
                        let solid = h.pattern.eq_ignore_ascii_case("SOLID");
                        let mut pick = None;
                        egui::ComboBox::from_id_salt("hatch_editor_type")
                            .width(120.0)
                            .selected_text(if solid { crate::tl!("Solid") } else { crate::tl!("Pattern") })
                            .show_ui(ui, |ui| {
                                if ui.selectable_label(!solid, crate::tl!("Pattern")).clicked() && solid {
                                    pick = Some("ANSI31");
                                }
                                if ui.selectable_label(solid, crate::tl!("Solid")).clicked() {
                                    pick = Some("SOLID");
                                }
                            })
                            .response
                            .labelled_by(l.id);
                        if let Some(p) = pick {
                            todo.push(set(json!({ "pattern": p })));
                        }
                        ui.end_row();
                        let l = ui.label(crate::tl!("Hatch color"));
                        let color = e.common.color.name();
                        if let Some(c) = color_combo(ui, "hatch_editor_color", &color, crate::tl!("ByLayer"), l.id) {
                            let c = if c == "." { "ByLayer".to_string() } else { c };
                            todo.push(set(json!({ "color": c })));
                        }
                        ui.end_row();
                        let l = ui.label(crate::tl!("Background color"));
                        let bg = h.background.map(|c| c.name()).unwrap_or_default();
                        if let Some(c) = color_combo(ui, "hatch_editor_bg", &bg, crate::tl!("None"), l.id) {
                            let c = if c == "." { "None".to_string() } else { c };
                            todo.push(set(json!({ "background": c })));
                        }
                        ui.end_row();
                    });
                    egui::Grid::new("hatch_editor_numbers").num_columns(2).spacing(vec2(6.0, 3.0)).show(ui, |ui| {
                        let l = ui.label(crate::tl!("Hatch Transparency"));
                        let mut tr = match e.common.transparency {
                            cadcraft_doc::Transparency::Percent(p) => i64::from(p),
                            _ => 0,
                        };
                        let resp = ui.add(egui::DragValue::new(&mut tr).range(0..=90)).labelled_by(l.id);
                        if resp.changed() {
                            todo.push(set(json!({ "transparency": tr })));
                        }
                        ui.end_row();
                        let l = ui.label(crate::tl!("Angle"));
                        let mut a = h.angle.to_degrees();
                        if ui.add(egui::DragValue::new(&mut a).speed(1.0).range(0.0..=359.0).suffix("°")).labelled_by(l.id).changed() {
                            todo.push(set(json!({ "angle": a })));
                        }
                        ui.end_row();
                        let l = ui.label(crate::tl!("Scale"));
                        let mut sc = h.scale;
                        if ui.add(egui::DragValue::new(&mut sc).speed(0.05).range(0.0001..=1.0e6)).labelled_by(l.id).changed() && sc > 0.0 {
                            todo.push(set(json!({ "scale": sc })));
                        }
                        ui.end_row();
                    });
                });
                panel(ui, "Origin", |ui| {
                    if big(ui, Icon::Move, "Set Origin", false) {
                        todo.push(Do::Edit("Origin"));
                    }
                });
                panel(ui, "Options", |ui| {
                    if big(ui, Icon::Coincident, "Associative", h.associative) {
                        todo.push(set(json!({ "associative": !h.associative })));
                    }
                    ui.add_enabled_ui(false, |ui| {
                        big(ui, Icon::Annotative, "Annotative", false);
                        big(ui, Icon::MatchProp, "Match Properties", false);
                    });
                });
                panel(ui, "Close", |ui| {
                    if big(ui, Icon::Close, "Close Hatch Editor", false) {
                        todo.push(Do::Close);
                    }
                });
            });
        });
    });
    for d in todo {
        let r = match d {
            Do::Set(p) => app.run("properties.set", p).map(|_| ()),
            Do::Edit(k) => {
                app.start("hatchedit");
                app.session.input(Input::Keyword(k.into())).map(|_| ()).map_err(|e| e.to_string())
            }
            Do::Close => app.run("select", json!({ "handles": [] })).map(|_| ()),
        };
        if let Err(e) = r {
            app.session.echo(e);
        }
    }
}
