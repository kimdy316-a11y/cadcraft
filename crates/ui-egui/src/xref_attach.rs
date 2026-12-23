//! The Attach External Reference dialog, as AutoCAD lays it out: Name and Browse..., the
//! drawing's Preview, Scale (Specify On-screen, X, Y, Z, Uniform Scale), Insertion point (Specify
//! On-screen, X, Y, Z), Path type (Full path, Relative path, No path), Rotation (Specify
//! On-screen, Angle), Block Unit (the file's unit and its factor), Reference Type (Attachment,
//! Overlay), Locate using Geographic Data, Show Details, OK, Cancel and Help. Attach DWG...
//! picks the file first, then shows it; OK attaches it through XATTACH (placed on screen when
//! the insertion point is to be specified there). Also the Bind Xrefs dialog (Bind or Insert).

use egui::vec2;
use serde_json::json;

use crate::{CadApp, Pick};

/// The dialog's settings while it is open.
#[derive(Clone, Default)]
pub struct AttachDialog {
    pub path: String,
    pub name: String,
    pub scale: [String; 3],
    pub scale_on_screen: bool,
    pub uniform: bool,
    pub at: [String; 3],
    pub at_on_screen: bool,
    pub path_type: usize,
    pub rotation: String,
    pub rotation_on_screen: bool,
    pub overlay: bool,
    pub details: bool,
    /// The file's unit name and factor to this drawing's units.
    pub unit: (String, f64),
    /// The preview, rendered once (`None` when it can't be).
    preview: Option<Option<egui::TextureHandle>>,
}

impl std::fmt::Debug for AttachDialog {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AttachDialog").field("path", &self.path).field("name", &self.name).finish_non_exhaustive()
    }
}

const PATH_TYPES: [&str; 3] = ["Full path", "Relative path", "No path"];

/// Attach DWG...: the host's file picker, then the dialog for the file picked.
pub fn begin(app: &mut CadApp) {
    if app.services.pick_open.is_none() {
        // No file picker (a test, the web without one): XATTACH asks for the file's name.
        app.start("xattach");
        return;
    }
    let r = app.pick_then(Pick::Open, move |app, picked| {
        open(app, &picked);
        Ok(serde_json::Value::Null)
    });
    if let Some(Err(e)) = r {
        app.set_status(e);
    }
}

/// Show the dialog for file `path`.
pub fn open(app: &mut CadApp, path: &str) {
    let name = std::path::Path::new(path).file_stem().map_or_else(|| path.to_string(), |s| s.to_string_lossy().into_owned());
    let unit = file_unit(app, path);
    app.ui.xref_attach = Some(AttachDialog {
        path: path.to_string(),
        name,
        scale: ["1.00".into(), "1.00".into(), "1.00".into()],
        at: ["0.00".into(), "0.00".into(), "0.00".into()],
        at_on_screen: true,
        path_type: 1,
        rotation: "0".into(),
        unit,
        ..AttachDialog::default()
    });
}

/// A drawing unit's name (INSUNITS) and its length in inches (unitless: none).
fn unit_of(code: i64) -> (&'static str, Option<f64>) {
    match code {
        1 => ("Inches", Some(1.0)),
        2 => ("Feet", Some(12.0)),
        4 => ("Millimeters", Some(1.0 / 25.4)),
        5 => ("Centimeters", Some(1.0 / 2.54)),
        6 => ("Meters", Some(1000.0 / 25.4)),
        10 => ("Yards", Some(36.0)),
        _ => ("Unitless", None),
    }
}

/// The file's unit and the factor that converts it to the drawing's, read from the file.
fn file_unit(app: &CadApp, path: &str) -> (String, f64) {
    let host = app.session.doc().map(|d| d.header.i64("INSUNITS", 1)).unwrap_or(1);
    #[cfg(not(target_arch = "wasm32"))]
    let code = std::fs::read(path).ok().and_then(|b| cadcraft_io::read(&b, path).ok()).map_or(0, |d| d.header.i64("INSUNITS", 0));
    #[cfg(target_arch = "wasm32")]
    let code = 0;
    let (name, inches) = unit_of(code);
    let factor = inches.zip(unit_of(host).1).map_or(1.0, |(f, h)| f / h);
    (name.to_string(), factor)
}

/// The file's model space as a picture for the Preview box.
fn preview(ctx: &egui::Context, path: &str) -> Option<egui::TextureHandle> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let bytes = std::fs::read(path).ok()?;
        let d = cadcraft_io::read(&bytes, path).ok()?;
        let png = cadcraft_io::png(&d, &cadcraft_engine::doc::Space::Model, 300, 140).ok()?;
        let img = cadcraft_io::raster::decode(&png).ok()?;
        let size = [img.width() as usize, img.height() as usize];
        Some(ctx.load_texture("xref-attach-preview", egui::ColorImage::from_rgba_unmultiplied(size, img.rgba()), egui::TextureOptions::LINEAR))
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (ctx, path);
        None
    }
}

/// A group box with its title, as the dialog's Scale, Insertion point, Path type... boxes.
fn group(ui: &mut egui::Ui, title: &str, width: f32, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.set_width(width);
        ui.label(crate::i18n::t(title));
        add(ui);
    });
}

/// An X, Y or Z field.
fn axis(ui: &mut egui::Ui, label: &str, text: &mut String, enabled: bool) {
    ui.horizontal(|ui| {
        let l = ui.label(label);
        ui.add_enabled(enabled, egui::TextEdit::singleline(text).desired_width(110.0)).labelled_by(l.id);
    });
}

/// Draw the dialog while it is open.
pub fn show(app: &mut CadApp, ctx: &egui::Context) {
    bind_show(app, ctx);
    let Some(mut dlg) = app.ui.xref_attach.take() else { return };
    if dlg.preview.is_none() {
        dlg.preview = Some(preview(ctx, &dlg.path));
    }
    let mut close = false;
    let mut ok = false;
    let mut browse = false;
    egui::Modal::new(egui::Id::unique("xref_attach_modal")).show(ctx, |ui| {
        ui.set_width(820.0);
        ui.heading(crate::tl!("Attach External Reference"));
        ui.horizontal(|ui| {
            let l = ui.label(crate::tl!("Name:"));
            ui.add(egui::TextEdit::singleline(&mut dlg.name).desired_width(400.0)).labelled_by(l.id);
            if ui.button(crate::tl!("Browse...")).clicked() {
                browse = true;
            }
        });
        ui.add_space(6.0);
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                group(ui, "Preview", 290.0, |ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(290.0, 140.0), egui::Sense::hover());
                    ui.painter().rect_filled(r, 0.0, egui::Color32::from_rgb(34, 41, 50));
                    match dlg.preview.as_ref().and_then(Option::as_ref) {
                        Some(tex) => {
                            ui.painter().image(
                                tex.id(),
                                r,
                                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                                egui::Color32::WHITE,
                            );
                        }
                        None => {
                            ui.painter().text(
                                r.center(),
                                egui::Align2::CENTER_CENTER,
                                crate::tl!("Preview not available"),
                                egui::FontId::proportional(13.0),
                                egui::Color32::GRAY,
                            );
                        }
                    }
                });
                group(ui, "Reference Type", 290.0, |ui| {
                    ui.horizontal(|ui| {
                        ui.radio_value(&mut dlg.overlay, false, crate::tl!("Attachment"));
                        ui.radio_value(&mut dlg.overlay, true, crate::tl!("Overlay"));
                    });
                });
                ui.add_enabled(false, egui::Checkbox::new(&mut false, crate::tl!("Locate using Geographic Data")));
            });
            ui.vertical(|ui| {
                group(ui, "Scale", 220.0, |ui| {
                    ui.checkbox(&mut dlg.scale_on_screen, crate::tl!("Specify On-screen"));
                    let on = !dlg.scale_on_screen;
                    axis(ui, "X:", &mut dlg.scale[0], on);
                    axis(ui, "Y:", &mut dlg.scale[1], on && !dlg.uniform);
                    axis(ui, "Z:", &mut dlg.scale[2], on && !dlg.uniform);
                    ui.add_enabled(on, egui::Checkbox::new(&mut dlg.uniform, crate::tl!("Uniform Scale")));
                    if dlg.uniform {
                        let x = dlg.scale[0].clone();
                        dlg.scale[1].clone_from(&x);
                        dlg.scale[2] = x;
                    }
                });
                group(ui, "Insertion point", 220.0, |ui| {
                    ui.checkbox(&mut dlg.at_on_screen, crate::tl!("Specify On-screen"));
                    let on = !dlg.at_on_screen;
                    axis(ui, "X:", &mut dlg.at[0], on);
                    axis(ui, "Y:", &mut dlg.at[1], on);
                    axis(ui, "Z:", &mut dlg.at[2], on);
                });
            });
            ui.vertical(|ui| {
                group(ui, "Path type", 220.0, |ui| {
                    egui::ComboBox::from_id_salt("xref_path_type")
                        .width(200.0)
                        .selected_text(crate::i18n::t(PATH_TYPES[dlg.path_type]))
                        .show_ui(ui, |ui| {
                            for (i, n) in PATH_TYPES.iter().enumerate() {
                                ui.selectable_value(&mut dlg.path_type, i, crate::i18n::t(n));
                            }
                        })
                        .response
                        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, crate::tl!("Path type")));
                });
                group(ui, "Rotation", 220.0, |ui| {
                    ui.checkbox(&mut dlg.rotation_on_screen, crate::tl!("Specify On-screen"));
                    let on = !dlg.rotation_on_screen;
                    ui.horizontal(|ui| {
                        let l = ui.label(crate::tl!("Angle:"));
                        ui.add_enabled(on, egui::TextEdit::singleline(&mut dlg.rotation).desired_width(110.0)).labelled_by(l.id);
                    });
                });
                group(ui, "Block Unit", 220.0, |ui| {
                    ui.horizontal(|ui| {
                        let l = ui.label(crate::tl!("Unit:"));
                        ui.add_enabled(false, egui::TextEdit::singleline(&mut crate::i18n::t(&dlg.unit.0).to_string()).desired_width(110.0))
                            .labelled_by(l.id);
                    });
                    ui.horizontal(|ui| {
                        let l = ui.label(crate::tl!("Factor:"));
                        ui.add_enabled(
                            false,
                            egui::TextEdit::singleline(&mut format!("{}", (dlg.unit.1 * 10_000.0).round() / 10_000.0)).desired_width(110.0),
                        )
                        .labelled_by(l.id);
                    });
                });
            });
        });
        if dlg.details {
            ui.add_space(4.0);
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.set_width(800.0);
                ui.label(crate::tf!("Found in: {p}", p = dlg.path));
                ui.label(crate::tf!("Saved path: {p}", p = saved_path(app, &dlg)));
            });
        }
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui.button(crate::i18n::t(if dlg.details { "Hide Details" } else { "Show Details" })).clicked() {
                dlg.details = !dlg.details;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_enabled(false, egui::Button::new(crate::tl!("Help")).min_size(vec2(90.0, 24.0)));
                if ui.add(egui::Button::new(crate::tl!("Cancel")).min_size(vec2(90.0, 24.0))).clicked() {
                    close = true;
                }
                if ui.add(egui::Button::new(crate::tl!("OK")).min_size(vec2(90.0, 24.0))).clicked() {
                    ok = true;
                }
            });
        });
    });
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        close = true;
    }
    if browse {
        begin(app);
        return;
    }
    if ok {
        attach(app, &dlg);
        return;
    }
    if !close {
        app.ui.xref_attach = Some(dlg);
    }
}

/// The path the reference is saved with, as Path type says.
fn saved_path(app: &CadApp, dlg: &AttachDialog) -> String {
    let file = std::path::Path::new(&dlg.path);
    match dlg.path_type {
        0 => dlg.path.clone(),
        2 => file.file_name().map_or_else(|| dlg.path.clone(), |f| f.to_string_lossy().into_owned()),
        _ => {
            let host = app.session.state().ok().and_then(|st| st.path.clone());
            let dir = host.as_deref().and_then(|h| std::path::Path::new(h).parent());
            dir.and_then(|d| file.strip_prefix(d).ok()).map_or_else(|| dlg.path.clone(), |p| p.to_string_lossy().into_owned())
        }
    }
}

/// OK: attach the file as the dialog says. With the insertion point on screen, XATTACH asks for
/// it at the command line with the scale and rotation already given (asked for on screen too when
/// those say so); otherwise the reference is attached at the point typed.
fn attach(app: &mut CadApp, dlg: &AttachDialog) {
    let num = |s: &str, d: f64| cadcraft_engine::units::parse_distance(s).unwrap_or(d);
    let (sx, sy) = (num(&dlg.scale[0], 1.0), num(&dlg.scale[1], 1.0));
    let rot = dlg.rotation.trim().parse::<f64>().unwrap_or(0.0);
    let path = saved_path(app, dlg);
    if !dlg.at_on_screen {
        let at = [num(&dlg.at[0], 0.0), num(&dlg.at[1], 0.0)];
        let mut p = json!({ "path": path, "name": dlg.name, "overlay": dlg.overlay, "at": at, "rotation": rot });
        if !dlg.scale_on_screen {
            p["scale"] = json!([sx, sy]);
        }
        if let Err(e) = app.run("xattach", p) {
            app.set_status(e);
        }
        return;
    }
    let overlay = dlg.overlay;
    let mut inputs: Vec<cadcraft_engine::Input> = vec![cadcraft_engine::Input::Text(path)];
    if !dlg.scale_on_screen {
        for (k, v) in [("X", sx), ("Y", sy), ("Z", num(&dlg.scale[2], 1.0))] {
            inputs.push(cadcraft_engine::Input::Keyword(k.into()));
            inputs.push(cadcraft_engine::Input::Text(format!("{v}")));
        }
    }
    if !dlg.rotation_on_screen {
        inputs.push(cadcraft_engine::Input::Keyword("Rotate".into()));
        inputs.push(cadcraft_engine::Input::Text(format!("{rot}")));
    }
    if overlay {
        app.start("-xref");
        let _ = app.session.input(cadcraft_engine::Input::Keyword("Overlay".into()));
    } else {
        app.start("xattach");
    }
    for i in inputs {
        if let Err(e) = app.session.input(i) {
            app.session.echo(e.to_string());
            break;
        }
    }
}

/// The Bind Xrefs dialog: Bind (layers become NAME$0$LAYER) or Insert (they keep their names).
#[derive(Clone)]
struct BindDialog {
    names: Vec<String>,
    insert: bool,
}

fn bind_id() -> egui::Id {
    egui::Id::unique("xref_bind_dialog")
}

/// Open the Bind Xrefs dialog for `names`.
pub fn bind_dialog(ctx: &egui::Context, names: Vec<String>) {
    ctx.data_mut(|d| d.insert_temp(bind_id(), Some(BindDialog { names, insert: false })));
}

fn bind_show(app: &mut CadApp, ctx: &egui::Context) {
    let Some(mut dlg) = ctx.data(|d| d.get_temp::<Option<BindDialog>>(bind_id())).flatten() else { return };
    let mut done = false;
    egui::Modal::new(egui::Id::unique("xref_bind_modal")).show(ctx, |ui| {
        ui.heading(crate::tl!("Bind Xrefs"));
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.label(crate::tl!("Bind Type"));
            ui.radio_value(&mut dlg.insert, false, crate::tl!("Bind"));
            ui.radio_value(&mut dlg.insert, true, crate::tl!("Insert"));
        });
        ui.horizontal(|ui| {
            if ui.button(crate::tl!("OK")).clicked() {
                let p = json!({ "option": "bind", "names": dlg.names.join(","), "exact": dlg.names.len() == 1, "insert": dlg.insert });
                if let Err(e) = app.run("-xref", p) {
                    app.set_status(e);
                }
                done = true;
            }
            if ui.button(crate::tl!("Cancel")).clicked() {
                done = true;
            }
        });
    });
    ctx.data_mut(|d| d.insert_temp(bind_id(), if done { None } else { Some(dlg) }));
}
