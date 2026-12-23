//! The Hatch Creation bar: while HATCH or GRADIENT runs at the command line with the Home bar
//! shown, the bar's place holds the hatch's settings instead (boundaries, a pattern gallery, its
//! colour, angle and scale, origin and options), as the drafting program's contextual tab does,
//! so nothing covers the drawing. Each control acts through a command or the running prompt.

use cadcraft_doc::color::Color;
use cadcraft_engine::Input;
use egui::{Align2, FontId, Rect, Sense, Stroke, pos2, vec2};
use serde_json::json;

use crate::CadApp;
use crate::icons::{self, Icon};
use crate::theme::Tokens;

/// Whether the bar takes the Home bar's place now: HATCH or GRADIENT is running and asks for
/// boundaries.
pub fn active(app: &CadApp) -> bool {
    app.session.running.as_ref().is_some_and(|r| matches!(r.id.as_str(), "hatch" | "gradient"))
}

/// What a control asks for.
enum Do {
    /// Answer the running prompt with a keyword.
    Keyword(&'static str),
    /// Set a system variable.
    Set(&'static str, serde_json::Value),
    /// End boundary picking (Enter): the hatch is made and the bar closes.
    Close,
}

const PANEL_PAD: f32 = 6.0;
const SWATCH: f32 = 40.0;

/// The bar, in the Home bar's place.
pub fn show(app: &mut CadApp, ui: &mut egui::Ui, height: f32) {
    let t = Tokens::get();
    let mut todo: Vec<Do> = Vec::new();
    let Ok(d) = app.session.doc() else { return };
    let h = &d.header;
    let pattern = h.str("HPNAME", "ANSI31");
    let scale = h.f64("HPSCALE", 1.0);
    let angle = h.f64("HPANG", 0.0).to_degrees();
    let assoc = h.i64("HPASSOC", 1) != 0;
    let separate = h.i64("HPSEPARATE", 0) != 0;
    let color = h.str("HPCOLOR", "");
    let background = h.str("HPBACKGROUNDCOLOR", "");
    let selecting = app.session.prompt_text().starts_with("HATCH Select objects") || app.session.prompt_text().contains("Select objects:");
    let choices = cadcraft_engine::pattern_choices_in(d);
    let gradient = app.session.running.as_ref().is_some_and(|r| r.id == "gradient");
    egui::Panel::top("cc_home_bar").exact_size(height).frame(egui::Frame::NONE.fill(t.chrome)).show(ui, |ui| {
        let full = ui.max_rect();
        egui::ScrollArea::horizontal().id_salt("hatch_bar_scroll").show(ui, |ui| {
            ui.set_height(full.height());
            ui.horizontal_top(|ui| {
                panel(ui, "Boundaries", |ui| {
                    if big(ui, Icon::Plus, "Pick Points", !selecting) {
                        todo.push(Do::Keyword("picK internal point"));
                    }
                    ui.vertical(|ui| {
                        if small(ui, Icon::SelectObjects, "Select", selecting) {
                            todo.push(Do::Keyword("Select objects"));
                        }
                        if small(ui, Icon::Undo, "Undo", false) {
                            todo.push(Do::Keyword("Undo"));
                        }
                    });
                });
                if !gradient {
                    panel(ui, "Pattern", |ui| {
                        if let Some(name) = gallery(ui, &pattern, &choices) {
                            todo.push(Do::Set("HPNAME", json!(name)));
                        }
                    });
                }
                panel(ui, "Properties", |ui| {
                    egui::Grid::new("hatch_bar_props").num_columns(2).spacing(vec2(6.0, 3.0)).show(ui, |ui| {
                        if !gradient {
                            let l = ui.label(crate::tl!("Hatch type"));
                            let solid = pattern.eq_ignore_ascii_case("SOLID");
                            let mut pick = None;
                            egui::ComboBox::from_id_salt("hatch_bar_type")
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
                                todo.push(Do::Set("HPNAME", json!(p)));
                            }
                            ui.end_row();
                        }
                        let l = ui.label(crate::tl!("Hatch color"));
                        if let Some(c) = color_combo(ui, "hatch_bar_color", &color, crate::tl!("Use Current"), l.id) {
                            todo.push(Do::Set("HPCOLOR", json!(c)));
                        }
                        ui.end_row();
                        let l = ui.label(crate::tl!("Background color"));
                        if let Some(c) = color_combo(ui, "hatch_bar_bg", &background, crate::tl!("None"), l.id) {
                            todo.push(Do::Set("HPBACKGROUNDCOLOR", json!(c)));
                        }
                        ui.end_row();
                    });
                    egui::Grid::new("hatch_bar_numbers").num_columns(2).spacing(vec2(6.0, 3.0)).show(ui, |ui| {
                        let l = ui.label(crate::tl!("Angle"));
                        let mut a = angle;
                        if ui.add(egui::DragValue::new(&mut a).speed(1.0).range(0.0..=359.0).suffix("°")).labelled_by(l.id).changed() {
                            todo.push(Do::Set("HPANG", json!(a)));
                        }
                        ui.end_row();
                        let l = ui.label(crate::tl!("Scale"));
                        let mut sc = scale;
                        if ui.add(egui::DragValue::new(&mut sc).speed(0.05).range(0.0001..=1.0e6)).labelled_by(l.id).changed() && sc > 0.0 {
                            todo.push(Do::Set("HPSCALE", json!(sc)));
                        }
                        ui.end_row();
                    });
                });
                panel(ui, "Origin", |ui| {
                    if big(ui, Icon::Move, "Set Origin", false) {
                        todo.push(Do::Keyword("Origin"));
                    }
                });
                panel(ui, "Options", |ui| {
                    if big(ui, Icon::Coincident, "Associative", assoc) {
                        todo.push(Do::Set("HPASSOC", json!(i64::from(!assoc))));
                    }
                    if big(ui, Icon::Copy, "Separate Hatches", separate) {
                        todo.push(Do::Keyword("sEparate"));
                    }
                });
                panel(ui, "Close", |ui| {
                    if big(ui, Icon::Close, "Close Hatch Creation", false) {
                        todo.push(Do::Close);
                    }
                });
            });
        });
    });
    for d in todo {
        let r = match d {
            Do::Keyword(k) => app.session.input(Input::Keyword(k.into())).map(|_| ()),
            Do::Set(name, value) => {
                app.run("setvar", json!({ "name": name, "value": value })).map(|_| ()).map_err(cadcraft_engine::EngineError::Other)
            }
            Do::Close => app.session.input(Input::Enter).map(|_| ()),
        };
        if let Err(e) = r {
            app.session.echo(e.to_string());
        }
    }
}

/// A titled panel: its controls, its name along the bottom, a divider after it.
pub(crate) fn panel(ui: &mut egui::Ui, name: &str, add: impl FnOnce(&mut egui::Ui)) {
    let t = Tokens::get();
    let top = ui.cursor().min;
    let full_h = ui.available_height();
    let r = ui
        .vertical(|ui| {
            ui.add_space(4.0);
            ui.horizontal_top(|ui| {
                ui.add_space(PANEL_PAD);
                add(ui);
                ui.add_space(PANEL_PAD);
            });
        })
        .response
        .rect;
    let rect = Rect::from_min_max(top, pos2(r.right().max(top.x + 60.0), top.y + full_h));
    let title = Rect::from_min_max(pos2(rect.left(), rect.bottom() - 20.0), rect.max);
    ui.painter().rect_filled(title, 0.0, t.chrome_dark);
    ui.painter().text(title.center(), Align2::CENTER_CENTER, crate::i18n::t(name), FontId::proportional(12.5), t.text_dim);
    ui.painter()
        .line_segment([pos2(rect.right() - 0.5, rect.top() + 4.0), pos2(rect.right() - 0.5, rect.bottom() - 4.0)], Stroke::new(1.0, t.border));
}

/// A tall button (icon over its name), filled while `on`; true when clicked.
pub(crate) fn big(ui: &mut egui::Ui, icon: Icon, label: &str, on: bool) -> bool {
    let t = Tokens::get();
    let text = crate::i18n::t(label);
    let galley = ui.painter().layout(text.to_string(), FontId::proportional(12.0), t.text, 78.0);
    let w = galley.size().x.max(36.0) + 8.0;
    let (r, resp) = ui.allocate_exact_size(vec2(w, 70.0), Sense::click());
    if on {
        ui.painter().rect_filled(r, 3.0, t.tab_active);
    } else if resp.hovered() || resp.has_focus() {
        ui.painter().rect_filled(r, 3.0, t.control_hover.gamma_multiply(0.6));
    }
    let ir = Rect::from_center_size(pos2(r.center().x, r.top() + 20.0), vec2(28.0, 28.0));
    icons::paint(ui.painter(), ir, icon, false);
    ui.painter().galley(pos2(r.center().x - galley.size().x / 2.0, ir.bottom() + 3.0), galley, t.text);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, text));
    resp.clicked()
}

/// A small button (icon, name beside), filled while `on`; true when clicked.
pub(crate) fn small(ui: &mut egui::Ui, icon: Icon, label: &str, on: bool) -> bool {
    let t = Tokens::get();
    let text = crate::i18n::t(label);
    let tw = ui.painter().layout_no_wrap(text.to_string(), FontId::proportional(12.0), t.text).size().x;
    let (r, resp) = ui.allocate_exact_size(vec2(tw + 30.0, 24.0), Sense::click());
    if on {
        ui.painter().rect_filled(r, 3.0, t.tab_active);
    } else if resp.hovered() || resp.has_focus() {
        ui.painter().rect_filled(r, 3.0, t.control_hover.gamma_multiply(0.6));
    }
    let ir = Rect::from_center_size(pos2(r.left() + 12.0, r.center().y), vec2(18.0, 18.0));
    icons::paint(ui.painter(), ir, icon, false);
    ui.painter().text(pos2(ir.right() + 5.0, r.center().y), Align2::LEFT_CENTER, text, FontId::proportional(12.0), t.text);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, text));
    resp.clicked()
}

/// The pattern gallery: a row of swatches that scrolls, and an arrow that opens every pattern;
/// the pattern clicked.
pub(crate) fn gallery(ui: &mut egui::Ui, current: &str, choices: &[cadcraft_engine::PatternChoice]) -> Option<String> {
    let mut chosen = None;
    let rows_h = SWATCH + 16.0 + 4.0;
    ui.vertical(|ui| {
        ui.set_width(7.0 * (SWATCH + 6.0) + 16.0);
        egui::ScrollArea::vertical().id_salt("hatch_bar_gallery").max_height(rows_h).show(ui, |ui| {
            chosen = crate::palettes::patterns::sized_grid(ui, current, choices, SWATCH);
        });
    });
    let arrow = ui.add(egui::Button::new("▾").min_size(vec2(16.0, rows_h))).on_hover_text(crate::tl!("All patterns"));
    arrow.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, crate::tl!("All patterns")));
    egui::Popup::from_toggle_button_response(&arrow).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        ui.set_width(7.0 * (SWATCH + 6.0) + 12.0);
        egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
            if let Some(n) = crate::palettes::patterns::sized_grid(ui, current, choices, SWATCH) {
                chosen = Some(n);
                ui.close();
            }
        });
    });
    chosen
}

/// The colours a hatch or its background can take: `none` (use the current colour, or no
/// background), ByLayer, ByBlock and the standard colours. The value picked, as SETVAR takes it.
pub(crate) fn color_combo(ui: &mut egui::Ui, id: &str, cur: &str, none: &str, label: egui::Id) -> Option<String> {
    let colors: Vec<(String, String, Option<Color>)> = std::iter::once((".".to_string(), none.to_string(), None))
        .chain(["ByLayer", "ByBlock", "1", "2", "3", "4", "5", "6", "7", "8", "9"].into_iter().filter_map(|v| {
            let c = Color::parse(v)?;
            Some((v.to_string(), crate::i18n::t(&c.name()).to_string(), Some(c)))
        }))
        .collect();
    let shown = colors
        .iter()
        .find(|(v, _, _)| (cur.is_empty() && v == ".") || v.eq_ignore_ascii_case(cur))
        .map_or_else(|| cur.to_string(), |(_, l, _)| l.clone());
    let mut out = None;
    egui::ComboBox::from_id_salt(id)
        .width(120.0)
        .selected_text(shown)
        .show_ui(ui, |ui| {
            for (v, label, c) in colors {
                let resp = ui
                    .horizontal(|ui| {
                        let (r, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
                        if let Some(c) = c {
                            crate::layers::swatch(ui.painter(), r, c);
                        }
                        ui.selectable_label(v.eq_ignore_ascii_case(cur) || (cur.is_empty() && v == "."), label)
                    })
                    .inner;
                if resp.clicked() {
                    out = Some(v);
                }
            }
        })
        .response
        .labelled_by(label);
    out
}
