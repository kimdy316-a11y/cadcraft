//! The Plot dialog's layout: grouped boxes in the arrangement drafters know from other CAD
//! programs: page setup, printer/plotter with a sketch of the sheet, paper size and copies, plot
//! area, offset and scale on the left; plot style table, shaded viewport options, plot options and
//! drawing orientation on the right; Preview, Apply to Layout, OK and Cancel below.

use egui::{RichText, Sense, Stroke, pos2, vec2};
use serde_json::{Value, json};

use super::{PageChoices, PlotState, apply_page_change, area_label, device_label, num_field, style_label};
use crate::theme::Tokens;

/// What the user asked for this frame.
#[derive(Default)]
pub(super) struct Clicked {
    pub ok: bool,
    pub cancel: bool,
    pub pick: bool,
    pub preview: bool,
    pub apply: bool,
    /// A plot style table menu entry (New... / Edit...).
    pub menu: Option<(&'static str, Value)>,
    /// "Yes" to assigning this table to every layout.
    pub assign_all: Option<String>,
    /// A page setup chosen by name ("<Previous plot>" or one added).
    pub setup: Option<String>,
    /// "Add..." confirmed with this name.
    pub add_setup: Option<String>,
}

/// What the dialog shows besides its settings.
pub(super) struct Facts<'a> {
    pub choices: &'a PageChoices,
    /// The drawing area the plot area names (drawing units), for the fitted scale and the
    /// centred offsets.
    pub area: cadcraft_geom::Bounds2,
    pub model: bool,
    /// The device prints on a system printer (copies apply).
    pub printer: bool,
    pub offset_supported: bool,
    pub unresolved: bool,
    /// Named page setups added in this session.
    pub setups: Vec<String>,
    pub has_previous: bool,
    /// The drawing has layouts (assigning a table to all of them means something).
    pub has_layouts: bool,
}

/// Width of the left and right columns.
const LEFT: f32 = 560.0;
const RIGHT: f32 = 230.0;

/// A titled box.
fn group<R>(ui: &mut egui::Ui, title: &str, width: f32, add: impl FnOnce(&mut egui::Ui, egui::Id) -> R) -> R {
    egui::Frame::group(ui.style())
        .inner_margin(egui::Margin::symmetric(8, 6))
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.set_width(width);
                let title = ui.label(RichText::new(crate::i18n::t(title)).strong());
                add(ui, title.id)
            })
            .inner
        })
        .inner
}

/// Millimetres per paper unit the dialog shows: inches on inch paper, millimetres otherwise,
/// unless the user picked the other unit in Plot scale.
pub(super) fn shown_unit_mm(st: &PlotState) -> f64 {
    match st.inches {
        Some(true) => 25.4,
        Some(false) => 1.0,
        None => native_unit_mm(&st.page),
    }
}

/// Millimetres per paper unit the plot's scale is given in (the paper's own unit for Model).
fn native_unit_mm(page: &cadcraft_doc::PageSetup) -> f64 {
    let mut p = page.clone();
    cadcraft_render::paper::apply_model_paper_units(&mut p);
    if p.paper_mm == Some(true) { 1.0 } else { 25.4 }
}

/// The sheet in its orientation (mm) and its printable area's lower-left corner and size (mm).
fn printable_mm(page: &cadcraft_doc::PageSetup) -> ([f64; 2], [f64; 2]) {
    let s = cadcraft_render::Sheet::from_page(page, 1.0);
    let p = s.printable;
    ([p.min.x, p.min.y], [p.max.x - p.min.x, p.max.y - p.min.y])
}

/// Millimetres of paper per drawing unit: fitted to the printable area, or the page's scale.
pub(super) fn mm_per_unit(st: &PlotState, area: cadcraft_geom::Bounds2) -> f64 {
    if st.page.scale_to_fit {
        let (_, [pw, ph]) = printable_mm(&st.page);
        let (aw, ah) = (area.max.x - area.min.x, area.max.y - area.min.y);
        let k = match (aw > 1e-12, ah > 1e-12) {
            (true, true) => (pw / aw).min(ph / ah),
            (true, false) => pw / aw,
            (false, true) => ph / ah,
            (false, false) => 1.0,
        };
        if k.is_finite() && k > 0.0 { k } else { 1.0 }
    } else {
        st.page.scale * native_unit_mm(&st.page)
    }
}

/// The offset the plot is placed at (mm from the printable area's corner): centred, or the
/// user's.
fn offset_mm(st: &PlotState, area: cadcraft_geom::Bounds2) -> [f64; 2] {
    if !st.center {
        return st.offset_mm;
    }
    let (_, [pw, ph]) = printable_mm(&st.page);
    let k = mm_per_unit(st, area);
    [(pw - (area.max.x - area.min.x) * k) / 2.0, (ph - (area.max.y - area.min.y) * k) / 2.0]
}

/// Standard plot scales: label and drawing units per paper unit; `inch` scales are given in
/// inches.
const SCALES: &[(&str, f64, bool)] = &[
    ("1:1", 1.0, false),
    ("1:2", 2.0, false),
    ("1:4", 4.0, false),
    ("1:5", 5.0, false),
    ("1:8", 8.0, false),
    ("1:10", 10.0, false),
    ("1:16", 16.0, false),
    ("1:20", 20.0, false),
    ("1:30", 30.0, false),
    ("1:40", 40.0, false),
    ("1:50", 50.0, false),
    ("1:100", 100.0, false),
    ("2:1", 0.5, false),
    ("4:1", 0.25, false),
    ("8:1", 0.125, false),
    ("10:1", 0.1, false),
    ("100:1", 0.01, false),
    ("1/128\" = 1'-0\"", 1536.0, true),
    ("1/64\" = 1'-0\"", 768.0, true),
    ("1/32\" = 1'-0\"", 384.0, true),
    ("1/16\" = 1'-0\"", 192.0, true),
    ("3/32\" = 1'-0\"", 128.0, true),
    ("1/8\" = 1'-0\"", 96.0, true),
    ("3/16\" = 1'-0\"", 64.0, true),
    ("1/4\" = 1'-0\"", 48.0, true),
    ("3/8\" = 1'-0\"", 32.0, true),
    ("1/2\" = 1'-0\"", 24.0, true),
    ("3/4\" = 1'-0\"", 16.0, true),
    ("1\" = 1'-0\"", 12.0, true),
    ("1-1/2\" = 1'-0\"", 8.0, true),
    ("3\" = 1'-0\"", 4.0, true),
    ("6\" = 1'-0\"", 2.0, true),
    ("1'-0\" = 1'-0\"", 1.0, true),
];

/// Shade plot choices.
const SHADES: &[&str] = &["As displayed", "Legacy wireframe", "Legacy hidden", "Wireframe", "Hidden", "Realistic", "Conceptual", "Shaded"];
/// Shaded quality choices.
const QUALITIES: &[&str] = &["Draft", "Preview", "Normal", "Presentation", "Maximum", "Custom"];

/// The whole dialog body.
pub(super) fn body(ui: &mut egui::Ui, st: &mut PlotState, f: &Facts) -> Clicked {
    let mut c = Clicked::default();
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| left(ui, st, f, &mut c));
        ui.vertical(|ui| right(ui, st, f, &mut c));
    });
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        c.preview = ui.button(crate::tl!("Preview...")).on_hover_text(crate::tl!("The sheet as these settings plot it")).clicked();
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            c.cancel = ui.button(crate::tl!("Cancel")).clicked();
            let ok = ui.add_enabled(!f.unresolved, egui::Button::new(crate::tl!("OK")).min_size(vec2(80.0, 0.0)));
            c.ok = ok.on_disabled_hover_text(crate::tl!("Looking for the system printers")).clicked();
            c.apply = ui.button(crate::tl!("Apply to Layout")).on_hover_text(crate::tl!("Save these settings in the layout's page setup")).clicked();
        });
    });
    assign_question(ui.ctx(), st, &mut c);
    add_setup_window(ui.ctx(), st, &mut c);
    c
}

fn left(ui: &mut egui::Ui, st: &mut PlotState, f: &Facts, c: &mut Clicked) {
    group(ui, "Page setup", LEFT, |ui, _| {
        ui.horizontal(|ui| {
            let label = ui.label(crate::tl!("Name:"));
            let shown = if st.setup.is_empty() { "<None>".to_string() } else { st.setup.clone() };
            egui::ComboBox::from_id_salt("plot_setup_name")
                .selected_text(shown)
                .width(360.0)
                .show_ui(ui, |ui| {
                    if ui.selectable_label(st.setup.is_empty(), "<None>").clicked() {
                        st.setup.clear();
                    }
                    if f.has_previous && ui.selectable_label(st.setup == PREVIOUS, PREVIOUS).clicked() {
                        c.setup = Some(PREVIOUS.into());
                    }
                    for n in &f.setups {
                        if ui.selectable_label(st.setup == *n, n).clicked() {
                            c.setup = Some(n.clone());
                        }
                    }
                })
                .response
                .labelled_by(label.id);
            if ui.button(crate::tl!("Add...")).on_hover_text(crate::tl!("Keep these settings under a name for later plots")).clicked() {
                st.adding = Some(String::new());
            }
        });
    });
    group(ui, "Printer/plotter", LEFT, |ui, _| printer(ui, st, f));
    ui.horizontal_top(|ui| {
        group(ui, "Paper size", LEFT - 150.0, |ui, title| paper(ui, st, f, title));
        group(ui, "Number of copies", 126.0, |ui, title| {
            ui.add_enabled(f.printer, egui::DragValue::new(&mut st.copies).range(1..=999))
                .labelled_by(title)
                .on_disabled_hover_text(crate::tl!("A file holds one copy"));
        });
    });
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            group(ui, "Plot area", 260.0, |ui, _| plot_area(ui, st, f, c));
            group(ui, "Plot offset (origin set to printable area)", 260.0, |ui, _| offset(ui, st, f));
        });
        group(ui, "Plot scale", LEFT - 284.0, |ui, _| scale(ui, st, f));
    });
}

/// "<Previous plot>": the settings of the last plot from this dialog.
pub(super) const PREVIOUS: &str = "<Previous plot>";

fn printer(ui: &mut egui::Ui, st: &mut PlotState, f: &Facts) {
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_width(LEFT - 150.0);
            egui::Grid::new("plot_printer").num_columns(2).spacing(vec2(10.0, 6.0)).show(ui, |ui| {
                let label = ui.label(crate::tl!("Name:"));
                let mut change = None;
                egui::ComboBox::from_id_salt("plot_device")
                    .selected_text(device_label(&st.page))
                    .width(250.0)
                    .height(420.0)
                    .show_ui(ui, |ui| {
                        if ui.selectable_label(device_label(&st.page) == "None", "None").clicked() {
                            change = Some(json!("None"));
                        }
                        for dev in f.choices.devices.iter() {
                            let on = dev.name.eq_ignore_ascii_case(&st.page.device);
                            if ui.selectable_label(on, &dev.name).clicked() && !on {
                                change = Some(json!(dev.name));
                            }
                        }
                    })
                    .response
                    .labelled_by(label.id);
                if let Some(v) = change {
                    apply_page_change(&mut st.page, "device", &v);
                    st.inches = None;
                }
                ui.end_row();
                let dev = f.choices.devices.iter().find(|d| d.name.eq_ignore_ascii_case(&st.page.device));
                let (plotter, place) = match dev {
                    Some(d) if d.system => (d.description.clone(), d.name.clone()),
                    Some(d) => (d.description.clone(), crate::i18n::t("File").to_string()),
                    None => (crate::i18n::t("None").to_string(), crate::i18n::t("Not applicable").to_string()),
                };
                ui.label(crate::tl!("Plotter:"));
                ui.label(plotter);
                ui.end_row();
                ui.label(crate::tl!("Where:"));
                ui.label(place);
                ui.end_row();
                ui.label(crate::tl!("Description:"));
                ui.label("");
                ui.end_row();
                // PDF Options... for a PDF device, as AutoCAD has it under the description.
                let pdf = dev.is_some_and(|d| d.output == cadcraft_doc::PlotOutput::Pdf && !d.system);
                ui.label("");
                if ui.add_enabled(pdf, egui::Button::new(crate::tl!("PDF Options..."))).clicked() {
                    st.pdf_draft = Some(st.pdf.clone());
                }
                ui.end_row();
                let mut to_file = !f.printer;
                ui.add_enabled(false, egui::Checkbox::new(&mut to_file, crate::tl!("Plot to file")))
                    .on_disabled_hover_text(crate::tl!("PDF, PNG and SVG devices always write a file; printers print"));
                ui.end_row();
            });
        });
        sheet_sketch(ui, st, f.area, f.model);
    });
}

fn paper(ui: &mut egui::Ui, st: &mut PlotState, f: &Facts, title: egui::Id) {
    let device = f.choices.devices.iter().find(|dv| dv.name.eq_ignore_ascii_case(&st.page.device));
    let mut change = None;
    let menu = egui::ComboBox::from_id_salt("plot_paper").selected_text(st.page.paper.as_str()).width(LEFT - 170.0).height(480.0).show_ui(ui, |ui| {
        match device {
            Some(dev) => {
                for p in &dev.papers {
                    if ui.selectable_label(p.name == st.page.paper, &p.name).clicked() && p.name != st.page.paper {
                        change = Some(json!(p.name));
                    }
                }
            }
            None => {
                for p in cadcraft_render::PAPER_SIZES {
                    if ui.selectable_label(p.name == st.page.paper, p.name).clicked() && p.name != st.page.paper {
                        change = Some(json!(p.name));
                    }
                }
            }
        }
    });
    menu.response.labelled_by(title);
    if let Some(v) = change {
        apply_page_change(&mut st.page, "paper", &v);
        st.inches = None;
    }
}

/// Whether the plot is placed on the paper (fitted, centred or offset): model space, and a
/// layout plotted by its extents, display or a window rather than as its whole sheet.
pub(super) fn placed(st: &PlotState, f: &Facts) -> bool {
    f.model || st.page.plot_area != "layout"
}

fn plot_area(ui: &mut egui::Ui, st: &mut PlotState, f: &Facts, c: &mut Clicked) {
    let label = ui.label(crate::tl!("What to plot:"));
    ui.horizontal(|ui| {
        let areas: &[&str] = if f.model { super::MODEL_AREAS } else { super::LAYOUT_AREAS };
        let mut change = None;
        ui.add_enabled_ui(areas.len() > 1, |ui| {
            egui::ComboBox::from_id_salt("plot_what").selected_text(crate::i18n::t(area_label(&st.page.plot_area))).width(120.0).show_ui(ui, |ui| {
                for a in areas {
                    if ui.selectable_label(st.page.plot_area == *a, crate::i18n::t(area_label(a))).clicked() && st.page.plot_area != *a {
                        change = Some(*a);
                    }
                }
            })
        })
        .inner
        .response
        .labelled_by(label.id);
        if let Some(a) = change {
            apply_page_change(&mut st.page, "plotArea", &json!(a));
            // A layout plotted as its sheet is not fitted.
            if a == "layout" {
                apply_page_change(&mut st.page, "scaleToFit", &json!(false));
            }
            // Choosing Window picks it at once, as nothing is picked yet.
            if a == "window" && !st.window_picked {
                c.pick = true;
            }
        }
        if st.page.plot_area == "window" {
            c.pick |= ui.button(crate::tl!("Window<")).on_hover_text(crate::tl!("Pick the window's corners in the drawing")).clicked();
        }
    });
}

fn offset(ui: &mut egui::Ui, st: &mut PlotState, f: &Facts) {
    let unit_mm = shown_unit_mm(st);
    let unit = if unit_mm == 1.0 { "mm" } else { "inch" };
    let shown = offset_mm(st, f.area);
    let editable = placed(st, f) && f.offset_supported && !st.center;
    egui::Grid::new("plot_offset").num_columns(3).spacing(vec2(8.0, 6.0)).show(ui, |ui| {
        for (i, axis) in ["X:", "Y:"].iter().enumerate() {
            let label = ui.label(*axis);
            ui.add_enabled_ui(editable, |ui| {
                if let Some(v) = num_field(ui, ("plot_offset", i), round6(shown[i] / unit_mm), Some(label.id))
                    && let Some(slot) = st.offset_mm.get_mut(i)
                {
                    *slot = (v * unit_mm).clamp(-cadcraft_render::paper::MAX_PLOT_OFFSET_MM, cadcraft_render::paper::MAX_PLOT_OFFSET_MM);
                }
            });
            ui.label(unit);
            if i == 0 {
                let was = st.center;
                ui.add_enabled_ui(placed(st, f) && f.offset_supported, |ui| ui.checkbox(&mut st.center, crate::tl!("Center the plot")));
                // Unchecking keeps the plot where it was, as the offsets now say.
                if was && !st.center {
                    st.offset_mm = shown;
                }
            }
            ui.end_row();
        }
    });
}

fn round6(v: f64) -> f64 {
    (v * 1e6).round() / 1e6
}

fn scale(ui: &mut egui::Ui, st: &mut PlotState, f: &Facts) {
    let mut fit = st.page.scale_to_fit;
    // A layout plotted as its whole sheet has nothing to fit: its other plot areas do.
    if ui.add_enabled(placed(st, f), egui::Checkbox::new(&mut fit, crate::tl!("Fit to paper"))).changed() {
        apply_page_change(&mut st.page, "scaleToFit", &json!(fit));
    }
    let unit_mm = shown_unit_mm(st);
    let inches = unit_mm != 1.0;
    // Drawing units per shown paper unit.
    let per = unit_mm / mm_per_unit(st, f.area);
    let editable = !st.page.scale_to_fit;
    let current = SCALES.iter().find(|(_, n, inch)| (*n - per).abs() <= 1e-9 * n.max(1.0) && (!*inch || inches)).map_or("Custom", |s| s.0);
    let mut set_per = None;
    ui.horizontal(|ui| {
        let label = ui.label(crate::tl!("Scale:"));
        ui.add_enabled_ui(editable, |ui| {
            egui::ComboBox::from_id_salt("plot_scale_list").selected_text(crate::i18n::t(current)).width(170.0).height(360.0).show_ui(ui, |ui| {
                let _ = ui.selectable_label(current == "Custom", crate::tl!("Custom"));
                for (name, n, inch) in SCALES {
                    if ui.selectable_label(current == *name, *name).clicked() {
                        set_per = Some((*n, *inch));
                    }
                }
            })
        })
        .inner
        .response
        .labelled_by(label.id);
    });
    egui::Grid::new("plot_scale_values").num_columns(3).spacing(vec2(8.0, 6.0)).show(ui, |ui| {
        ui.add_enabled_ui(false, |ui| ui.label("1"));
        ui.add_enabled_ui(true, |ui| {
            egui::ComboBox::from_id_salt("plot_scale_unit")
                .selected_text(if inches { crate::tl!("inches") } else { crate::tl!("mm") })
                .width(80.0)
                .show_ui(ui, |ui| {
                    if ui.selectable_label(inches, crate::tl!("inches")).clicked() {
                        st.inches = Some(true);
                    }
                    if ui.selectable_label(!inches, crate::tl!("mm")).clicked() {
                        st.inches = Some(false);
                    }
                })
        });
        ui.label("=");
        ui.end_row();
        let label = ui.label("");
        ui.add_enabled_ui(editable, |ui| {
            if let Some(v) = num_field(ui, "plot_scale_units", round_to(per, 4), Some(label.id)).filter(|v| *v > 0.0) {
                set_per = Some((v, inches));
            }
        });
        ui.label(crate::tl!("units"));
        ui.end_row();
    });
    if let Some((n, inch)) = set_per {
        if inch && !inches {
            st.inches = Some(true);
        }
        let unit_mm = shown_unit_mm(st);
        let scale = unit_mm / (n * native_unit_mm(&st.page));
        apply_page_change(&mut st.page, "scale", &json!(scale));
    }
    let mut lw = false;
    ui.add_enabled(false, egui::Checkbox::new(&mut lw, crate::tl!("Scale lineweights")))
        .on_disabled_hover_text(crate::tl!("Lineweights plot at their own width whatever the scale"));
}

fn round_to(v: f64, places: i32) -> f64 {
    let k = 10f64.powi(places);
    (v * k).round() / k
}

fn right(ui: &mut egui::Ui, st: &mut PlotState, f: &Facts, c: &mut Clicked) {
    group(ui, "Plot style table (pen assignments)", RIGHT, |ui, title| {
        ui.horizontal(|ui| {
            let mut change = None;
            let menu =
                egui::ComboBox::from_id_salt("plot_ctb").selected_text(style_label(&st.page)).width(RIGHT - 70.0).height(360.0).show_ui(ui, |ui| {
                    if ui.selectable_label(style_label(&st.page) == "None", "None").clicked() && style_label(&st.page) != "None" {
                        change = Some("None".to_string());
                    }
                    for name in &f.choices.styles {
                        let on = name.eq_ignore_ascii_case(&st.page.plot_style_table);
                        if ui.selectable_label(on, name).clicked() && !on {
                            change = Some(name.clone());
                        }
                    }
                    ui.separator();
                    if ui.selectable_label(false, crate::tl!("New...")).clicked() {
                        c.menu = Some((super::NEW_TABLE, Value::Null));
                    }
                });
            menu.response.labelled_by(title);
            if let Some(name) = change {
                apply_page_change(&mut st.page, "plotStyleTable", &json!(name));
                if f.model && f.has_layouts {
                    st.ask_assign = Some(name);
                }
            }
            let edit = ui
                .add_enabled(style_label(&st.page) != "None", egui::Button::new(crate::tl!("Edit...")))
                .on_hover_text(crate::tl!("Edit this plot style table in the Plot Style Manager"));
            if edit.clicked() {
                c.menu = Some((super::EDIT_TABLE, json!(st.page.plot_style_table)));
            }
        });
    });
    group(ui, "Shaded viewport options", RIGHT, |ui, _| {
        egui::Grid::new("plot_shade").num_columns(2).spacing(vec2(8.0, 6.0)).show(ui, |ui| {
            choice_row(ui, "Shade plot", "plot_shade_plot", SHADES, &mut st.shade);
            choice_row(ui, "Quality", "plot_shade_quality", QUALITIES, &mut st.quality);
            ui.label(crate::tl!("DPI"));
            let mut dpi = 100.0;
            ui.add_enabled(false, egui::DragValue::new(&mut dpi));
            ui.end_row();
        });
    });
    group(ui, "Plot options", RIGHT, |ui, _| options(ui, st));
    group(ui, "Drawing orientation", RIGHT, |ui, _| {
        if ui.radio(!st.page.landscape, crate::tl!("Portrait")).clicked() {
            apply_page_change(&mut st.page, "landscape", &json!(false));
        }
        if ui.radio(st.page.landscape, crate::tl!("Landscape")).clicked() {
            apply_page_change(&mut st.page, "landscape", &json!(true));
        }
        ui.checkbox(&mut st.upside_down, crate::tl!("Plot upside-down"));
    });
}

fn choice_row(ui: &mut egui::Ui, label: &str, id: &str, list: &[&str], value: &mut String) {
    let l = ui.label(crate::i18n::t(label));
    egui::ComboBox::from_id_salt(id)
        .selected_text(crate::i18n::t(value))
        .width(RIGHT - 90.0)
        .show_ui(ui, |ui| {
            for v in list {
                if ui.selectable_label(value == v, crate::i18n::t(v)).clicked() {
                    *value = (*v).to_string();
                }
            }
        })
        .response
        .labelled_by(l.id);
    ui.end_row();
}

fn options(ui: &mut egui::Ui, st: &mut PlotState) {
    let mut off = false;
    ui.add_enabled(false, egui::Checkbox::new(&mut off, crate::tl!("Plot in background")))
        .on_disabled_hover_text(crate::tl!("Plots are written at once"));
    let mut lw = st.page.lineweights;
    if ui.checkbox(&mut lw, crate::tl!("Plot object lineweights")).changed() {
        apply_page_change(&mut st.page, "lineweights", &json!(lw));
    }
    let mut tr = st.page.plot_transparency;
    if ui.checkbox(&mut tr, crate::tl!("Plot transparency")).changed() {
        apply_page_change(&mut st.page, "plotTransparency", &json!(tr));
    }
    ui.checkbox(&mut st.plot_styles, crate::tl!("Plot with plot styles"));
    let mut last = true;
    ui.add_enabled(false, egui::Checkbox::new(&mut last, crate::tl!("Plot paperspace last")));
    let mut hide = false;
    ui.add_enabled(false, egui::Checkbox::new(&mut hide, crate::tl!("Hide paperspace objects")));
    let mut stamp = false;
    ui.add_enabled(false, egui::Checkbox::new(&mut stamp, crate::tl!("Plot stamp on")))
        .on_disabled_hover_text(crate::tl!("Plot stamps are not available yet"));
    ui.checkbox(&mut st.save_changes, crate::tl!("Save changes to layout"));
}

/// The sheet sketch: the paper with its width and height, the printable area (dashed) and the
/// plotted area (hatched).
fn sheet_sketch(ui: &mut egui::Ui, st: &PlotState, area: cadcraft_geom::Bounds2, model: bool) {
    let t = Tokens::get();
    let page = &st.page;
    let s = cadcraft_render::Sheet::from_page(page, 1.0);
    let (w, h) = (s.size.x, s.size.y);
    let (rect, _) = ui.allocate_exact_size(vec2(140.0, 130.0), Sense::hover());
    ui.painter().rect_filled(rect, 2.0, t.chrome_dark);
    let room = vec2(rect.width() - 40.0, rect.height() - 34.0);
    let k = (f64::from(room.x) / w).min(f64::from(room.y) / h) as f32;
    let size = vec2(w as f32 * k, h as f32 * k);
    let min = egui::pos2(rect.min.x + 8.0, rect.min.y + 22.0);
    let sheet = egui::Rect::from_min_size(min, size);
    let ink = t.text;
    ui.painter().rect_stroke(sheet, 0.0, Stroke::new(1.0, ink), egui::StrokeKind::Inside);
    // The printable area, in the warning colour where it reaches the sheet's edge (no margin).
    let pr = |x: f64, y: f64| egui::pos2(sheet.min.x + (x * f64::from(k)) as f32, sheet.max.y - (y * f64::from(k)) as f32);
    let p = egui::Rect::from_two_pos(pr(s.printable.min.x, s.printable.min.y), pr(s.printable.max.x, s.printable.max.y));
    let edge = if p.width() >= sheet.width() - 0.5 { t.warn } else { t.accent };
    ui.painter().rect_stroke(p, 0.0, Stroke::new(1.5, edge), egui::StrokeKind::Inside);
    // The plotted area.
    let mm = mm_per_unit(st, area);
    let (aw, ah) = if model { ((area.max.x - area.min.x) * mm, (area.max.y - area.min.y) * mm) } else { (w, h) };
    let off = if model { offset_mm(st, area) } else { [0.0, 0.0] };
    let a = egui::Rect::from_two_pos(
        pr(s.printable.min.x + off[0], s.printable.min.y + off[1]),
        pr(s.printable.min.x + off[0] + aw, s.printable.min.y + off[1] + ah),
    )
    .intersect(sheet);
    if a.is_positive() {
        let painter = ui.painter().with_clip_rect(a);
        let step = 5.0;
        let mut x = a.min.x - a.height();
        while x < a.max.x {
            painter.line_segment([egui::pos2(x, a.max.y), egui::pos2(x + a.height(), a.min.y)], Stroke::new(1.0, ink));
            x += step;
        }
    }
    // Width over the sheet, height beside it, in the paper's unit.
    let inch = native_unit_mm(page) != 1.0;
    let fmt = |v: f64| if inch { format!("{:.1}\"", v / 25.4) } else { format!("{v:.0} MM") };
    let font = egui::FontId::proportional(11.0);
    let y = rect.min.y + 10.0;
    ui.painter().line_segment([egui::pos2(sheet.min.x, y), egui::pos2(sheet.max.x, y)], Stroke::new(1.0, ink));
    ui.painter().text(egui::pos2(sheet.center().x, y), egui::Align2::CENTER_CENTER, fmt(w), font.clone(), ink);
    let x = sheet.max.x + 12.0;
    ui.painter().line_segment([egui::pos2(x, sheet.min.y), egui::pos2(x, sheet.max.y)], Stroke::new(1.0, ink));
    let galley = ui.painter().layout_no_wrap(fmt(h), font, ink);
    let at = egui::pos2(x - galley.size().y / 2.0, sheet.center().y + galley.size().x / 2.0);
    ui.painter().add(egui::epaint::TextShape::new(at, galley, ink).with_angle(-std::f32::consts::FRAC_PI_2));
}

/// "Assign this plot style table to all layouts?"
fn assign_question(ctx: &egui::Context, st: &mut PlotState, c: &mut Clicked) {
    let Some(name) = st.ask_assign.clone() else { return };
    egui::Window::new(crate::tl!("Question"))
        .collapsible(false)
        .resizable(false)
        .order(egui::Order::Foreground)
        .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .show(ctx, |ui| {
            ui.label(crate::tl!("Assign this plot style table to all layouts?"));
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button(crate::tl!("Yes")).clicked() {
                    c.assign_all = Some(name.clone());
                    st.ask_assign = None;
                }
                if ui.button(crate::tl!("No")).clicked() {
                    st.ask_assign = None;
                }
            });
        });
}

/// Add Page Setup: a name for these settings.
fn add_setup_window(ctx: &egui::Context, st: &mut PlotState, c: &mut Clicked) {
    let Some(mut name) = st.adding.take() else { return };
    let mut keep = true;
    egui::Window::new(crate::tl!("Add Page Setup"))
        .collapsible(false)
        .resizable(false)
        .order(egui::Order::Foreground)
        .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .show(ctx, |ui| {
            let label = ui.label(crate::tl!("New page setup name:"));
            ui.text_edit_singleline(&mut name).labelled_by(label.id);
            ui.horizontal(|ui| {
                let n = name.trim();
                if ui.add_enabled(!n.is_empty() && n != PREVIOUS && n != "<None>", egui::Button::new(crate::tl!("OK"))).clicked() {
                    c.add_setup = Some(n.chars().take(100).collect());
                    keep = false;
                }
                if ui.button(crate::tl!("Cancel")).clicked() {
                    keep = false;
                }
            });
        });
    if keep {
        st.adding = Some(name);
    }
}

/// Vector and raster image quality choices (dpi), as AutoCAD lists them.
const PDF_DPI: [u32; 9] = [150, 200, 300, 400, 600, 720, 1200, 2400, 4800];

/// PDF Options, as AutoCAD lays it out: Show results in viewer; Quality (Vector quality, Raster
/// image quality, Merge control); Data (Include layer information, Include hyperlinks, Create
/// bookmarks) and Font Handling (Capture fonts used in the drawing, Convert all text to geometry).
/// `Some(true)`: OK, `Some(false)`: Cancel (or Esc, or ×), `None` while it is open.
pub(super) fn pdf_options(ctx: &egui::Context, o: &mut super::PdfOpts) -> Option<bool> {
    use crate::win32;
    let dpis: Vec<String> = PDF_DPI.iter().map(u32::to_string).collect();
    let merges = [crate::i18n::t("Lines Overwrite").to_string(), crate::i18n::t("Lines Merge").to_string()];
    let mut done = None;
    win32::with_light(ctx, || {
        let shown = win32::window_in(ctx, "pdf_options", crate::tl!("PDF Options"), vec2(1150.0, 816.0), egui::Order::Foreground, |d| {
            d.check(62.0, 122.0, "Show results in viewer", &mut o.show_results, true);
            d.group(27.0, 176.0, 1122.0, 441.0, "Quality");
            d.text(60.0, 239.0, "Vector quality", true);
            let note = crate::tl!("CADCraft writes a PDF's lines at full precision whatever this says");
            if let Some(i) = d.combo([342.0, 218.0, 578.0, 258.0], "Vector quality", &o.vector_dpi.to_string(), &dpis, true, None) {
                o.vector_dpi = PDF_DPI[i];
            }
            d.text(603.0, 239.0, "dpi", true);
            d.text(60.0, 311.0, "Raster image quality", true);
            if let Some(i) = d.combo([342.0, 288.0, 578.0, 327.0], "Raster image quality", &o.raster_dpi.to_string(), &dpis, true, None) {
                o.raster_dpi = PDF_DPI[i];
            }
            d.text(603.0, 311.0, "dpi", true);
            d.text(63.0, 381.0, "Merge control", true);
            let merge = &merges[usize::from(o.merge_lines)];
            if let Some(i) = d.combo([342.0, 360.0, 578.0, 401.0], "Merge control", merge, &merges, true, None) {
                o.merge_lines = i == 1;
            }
            // The merge picture: two crossing strokes, the top one over the other (Overwrite) or
            // blended with it (Merge).
            let c = d.r(600.0, 351.0, 666.0, 420.0);
            let p = d.ui.painter();
            let pink = egui::Color32::from_rgb(0xC8, 0x1E, 0x7A);
            let cyan = egui::Color32::from_rgb(0x2E, 0xC4, 0xC8);
            let yellow = egui::Color32::from_rgb(0xE8, 0xD8, 0x30);
            p.line_segment([c.left_top() + vec2(4.0, 10.0), c.right_bottom() - vec2(6.0, 4.0)], egui::Stroke::new(5.0, yellow));
            p.line_segment([pos2(c.center().x, c.top() + 2.0), pos2(c.center().x, c.bottom() - 4.0)], egui::Stroke::new(5.0, cyan));
            let bar = if o.merge_lines { pink.gamma_multiply(0.6) } else { pink };
            p.line_segment([pos2(c.left() + 2.0, c.top() + 18.0), pos2(c.right() - 2.0, c.top() + 18.0)], egui::Stroke::new(5.0, bar));
            d.ui.interact(c, d.id("merge_note"), egui::Sense::hover()).on_hover_text(note);
            d.group(27.0, 485.0, 1122.0, 705.0, "Data");
            d.check(62.0, 549.0, "Include layer information", &mut o.layers, true);
            d.check(62.0, 606.0, "Include hyperlinks", &mut o.hyperlinks, true);
            d.check(62.0, 666.0, "Create bookmarks", &mut o.bookmarks, true);
            d.text(562.0, 536.0, "Font Handling", true);
            d.check(603.0, 599.0, "Capture fonts used in the drawing", &mut o.capture_fonts, true);
            let capture = o.capture_fonts;
            d.check(603.0, 663.0, "Convert all text to geometry", &mut o.text_to_geometry, !capture);
            if d.button([537.0, 735.0, 702.0, 780.0], "OK", true, true) {
                done = Some(true);
            }
            if d.button([735.0, 735.0, 900.0, 780.0], "Cancel", true, false) {
                done = Some(false);
            }
            d.button([942.0, 735.0, 1107.0, 780.0], "&Help", false, false);
        });
        if let Some((_, true)) = shown {
            done = done.or(Some(false));
        }
    });
    done
}
