//! The Background Mask dialog, as AutoCAD lays it out: "Use background mask", the border offset
//! factor, and the Fill Color group ("Use drawing background color" and a colour list), with OK
//! and Cancel. Opened from the Properties palette's Background mask row (MTEXT, a multileader's
//! text); OK changes the selected objects through `properties.set`.

use egui::{Color32, Rect, Sense, Stroke, pos2, vec2};
use serde_json::{Value, json};

use crate::CadApp;
use crate::theme::Tokens;

/// The dialog's settings while it is open, and the objects it changes.
#[derive(Clone, Debug)]
pub struct MaskDialog {
    pub handles: Vec<String>,
    pub on: bool,
    pub offset: String,
    pub use_background: bool,
    pub color: String,
}

fn id() -> egui::Id {
    egui::Id::unique("background_mask_dialog")
}

/// Open the dialog for `handles` showing their mask `value` (`properties::mask_value`).
pub fn open(ctx: &egui::Context, handles: Vec<String>, value: &Value) {
    let st = MaskDialog {
        handles,
        on: value["on"].as_bool().unwrap_or(false),
        offset: format!("{:.4}", value["offset"].as_f64().unwrap_or(0.0)),
        use_background: value["useBackground"].as_bool().unwrap_or(false),
        color: value["color"].as_str().unwrap_or("Red").to_string(),
    };
    ctx.data_mut(|d| d.insert_temp(id(), Some(st)));
}

/// Whether the dialog is open.
pub fn is_open(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<Option<MaskDialog>>(id())).flatten().is_some()
}

/// The standard colours the list offers, as AutoCAD's does, with their swatches.
const COLORS: &[(&str, Color32)] = &[
    ("Red", Color32::from_rgb(255, 0, 0)),
    ("Yellow", Color32::from_rgb(255, 255, 0)),
    ("Green", Color32::from_rgb(0, 255, 0)),
    ("Cyan", Color32::from_rgb(0, 255, 255)),
    ("Blue", Color32::from_rgb(0, 0, 255)),
    ("Magenta", Color32::from_rgb(255, 0, 255)),
    ("White", Color32::from_rgb(255, 255, 255)),
];

fn swatch(ui: &egui::Ui, at: egui::Pos2, c: Color32) {
    let r = Rect::from_min_size(at, vec2(14.0, 14.0));
    ui.painter().rect_filled(r, 0.0, c);
    ui.painter().rect_stroke(r, 0.0, Stroke::new(1.0, Color32::from_gray(40)), egui::StrokeKind::Inside);
}

/// Draw the dialog while it is open; OK applies it.
pub fn show(app: &mut CadApp, ctx: &egui::Context) {
    let Some(mut st) = ctx.data(|d| d.get_temp::<Option<MaskDialog>>(id())).flatten() else { return };
    let mut close = false;
    let mut ok = false;
    egui::Modal::new(egui::Id::unique("background_mask_modal")).show(ctx, |ui| {
        ui.set_width(380.0);
        ui.horizontal(|ui| {
            ui.heading(crate::tl!("Background Mask"));
        });
        ui.add_space(6.0);
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(260.0);
                ui.checkbox(&mut st.on, crate::tl!("Use background mask"));
                ui.add_enabled_ui(st.on, |ui| {
                    let label = ui.label(crate::tl!("Border offset factor:"));
                    ui.add_sized([96.0, 20.0], egui::TextEdit::singleline(&mut st.offset)).labelled_by(label.id);
                });
            });
            ui.vertical(|ui| {
                if ui.add_sized([88.0, 24.0], egui::Button::new(crate::tl!("OK"))).clicked() {
                    ok = true;
                }
                if ui.add_sized([88.0, 24.0], egui::Button::new(crate::tl!("Cancel"))).clicked() {
                    close = true;
                }
            });
        });
        ui.add_space(6.0);
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.set_width(360.0);
            ui.label(crate::tl!("Fill Color"));
            ui.add_enabled_ui(st.on, |ui| {
                ui.horizontal(|ui| {
                    ui.checkbox(&mut st.use_background, crate::tl!("Use drawing background color"));
                    ui.add_space(8.0);
                    ui.add_enabled_ui(!st.use_background, |ui| {
                        let current = COLORS.iter().find(|(n, _)| n.eq_ignore_ascii_case(&st.color)).map_or(COLORS[0].1, |(_, c)| *c);
                        let combo = egui::ComboBox::from_id_salt("mask_fill_color")
                            .width(110.0)
                            .selected_text(format!("    {}", crate::i18n::t(&st.color)))
                            .show_ui(ui, |ui| {
                                for (name, c) in COLORS {
                                    let resp = ui.selectable_label(st.color.eq_ignore_ascii_case(name), format!("    {}", crate::i18n::t(name)));
                                    swatch(ui, pos2(resp.rect.left() + 3.0, resp.rect.center().y - 7.0), *c);
                                    if resp.clicked() {
                                        st.color = (*name).to_string();
                                    }
                                }
                            });
                        let r = combo.response.rect;
                        swatch(ui, pos2(r.left() + 5.0, r.center().y - 7.0), current);
                        combo.response.accessible_name(crate::tl!("Fill color"));
                    });
                });
            });
        });
    });
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        close = true;
    }
    if ok {
        let offset = cadcraft_engine::units::parse_distance(&st.offset).unwrap_or(1.5);
        let params = json!({
            "handles": st.handles,
            "backgroundMask": { "on": st.on, "offset": offset, "useBackground": st.use_background, "color": st.color },
        });
        if let Err(e) = app.run("properties.set", params) {
            app.session.echo(e);
        }
        close = true;
    }
    ctx.data_mut(|d| d.insert_temp(id(), if close { None } else { Some(st) }));
}

/// A Properties cell for a background mask: Yes or No, and the "..." button at its end that
/// opens the dialog for `handles`, as AutoCAD's Background mask row has it.
pub fn cell(ui: &mut egui::Ui, value: &Value, handles: &[String]) {
    let t = Tokens::get();
    let shown = crate::i18n::t(if value["on"].as_bool() == Some(true) { "Yes" } else { "No" });
    let w = ui.available_width();
    let (r, _) = ui.allocate_exact_size(vec2(w, ui.spacing().interact_size.y), Sense::hover());
    ui.painter().text(pos2(r.left() + 4.0, r.center().y), egui::Align2::LEFT_CENTER, shown, egui::FontId::proportional(13.5), t.text);
    let br = Rect::from_min_max(pos2(r.right() - 24.0, r.top() + 1.0), pos2(r.right() - 1.0, r.bottom() - 1.0));
    let b = ui.interact(br, ui.scope_id().with("mask_button"), Sense::click());
    ui.painter().rect_filled(br, 2.0, if b.hovered() { t.control_hover } else { t.control });
    ui.painter().text(br.center(), egui::Align2::CENTER_CENTER, "...", egui::FontId::proportional(12.0), t.text);
    b.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, crate::tl!("Background Mask...")));
    if b.clicked() {
        open(ui.ctx(), handles.to_vec(), value);
    }
}
