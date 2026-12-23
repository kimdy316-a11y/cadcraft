//! The tabs of the dimension style editor, laid out the way the drafting program lays them out:
//! each tab's settings in titled sections, the preview at the top right.

use cadcraft_engine::doc::Drawing;
use cadcraft_engine::properties::{DimProp, DimPropKind, dim_options, dim_prop, dim_value, join_post, split_post};
use egui::{RichText, vec2};
use serde_json::{Map, Value, json};

use crate::parametric::expr_field;
use crate::theme::Tokens;

/// Width of a row's label column and of its value.
const LABEL_W: f32 = 150.0;
const VALUE_W: f32 = 170.0;

/// What a tab edits: the drawing (its text styles and linetypes) and the values being edited.
pub(super) struct Ed<'a> {
    pub d: &'a Drawing,
    pub editing: &'a str,
    pub values: &'a mut Map<String, Value>,
}

impl Ed<'_> {
    fn get(&self, field: &str) -> Value {
        self.values.get(field).cloned().unwrap_or(Value::Null)
    }

    fn set(&mut self, field: &str, v: Value) {
        if self.get(field) != v {
            self.values.insert(field.into(), v);
        }
    }

    fn bool(&self, field: &str) -> bool {
        self.get(field).as_bool().unwrap_or(false)
    }

    fn num(&self, field: &str) -> f64 {
        self.get(field).as_f64().unwrap_or(0.0)
    }

    fn distance(&self, v: f64) -> String {
        let (lu, lp) = (self.d.header.i64("LUNITS", 2), self.d.header.i64("LUPREC", 4));
        cadcraft_engine::units::format_distance(v, lu, lp)
    }

    /// The value widget of style variable `field`, labelled by `label`.
    fn value(&mut self, ui: &mut egui::Ui, field: &str, label: egui::Id, enabled: bool) {
        let Some(p) = dim_prop(field) else { return };
        let id = egui::Id::unique(("dimstyle_field", self.editing, p.field));
        // A per-end arrowhead left empty shows the one DIMBLK draws.
        let cur = if p.kind == DimPropKind::Arrow { dim_value(p, &Value::Object(self.values.clone())) } else { self.get(p.field) };
        let new = ui.add_enabled_ui(enabled, |ui| ui.label_inputs_by(label, |ui| self.widget(ui, p, id, &cur, label))).inner;
        if let Some(v) = new.filter(|v| *v != cur) {
            self.set(p.field, v);
        }
    }

    fn widget(&self, ui: &mut egui::Ui, p: &DimProp, id: egui::Id, cur: &Value, label: egui::Id) -> Option<Value> {
        match p.kind {
            DimPropKind::Distance | DimPropKind::Number | DimPropKind::Angle => {
                if p.field == "textHeight"
                    && let Some((name, h)) = self.fixed_height()
                {
                    ui.add_enabled(false, egui::Label::new(self.distance(h))).on_disabled_hover_text(crate::tf!(
                        "Set by text style \"{style}\", which has a fixed height. Give the style a height of 0 to use the dimension text height.",
                        style = name
                    ));
                    return None;
                }
                let v = cur.as_f64().unwrap_or(0.0);
                let shown = if p.kind == DimPropKind::Distance { self.distance(v) } else { format!("{v}") };
                expr_field(ui, id, &shown, Some(label))
                    .and_then(|t| cadcraft_engine::units::parse_distance(&t))
                    .filter(|f| f.is_finite())
                    .map(|f| json!(f))
            }
            DimPropKind::Bool => {
                let mut b = cur.as_bool().unwrap_or(false);
                ui.checkbox(&mut b, "").changed().then(|| json!(b))
            }
            DimPropKind::Color => color_combo(ui, id, cur),
            DimPropKind::TextStyle => combo(ui, id, cur, self.d.text_styles.iter().map(|s| (json!(s.name), s.name.clone())).collect()),
            DimPropKind::Linetype => {
                let mut names = vec![(json!(""), crate::i18n::t("ByBlock").to_string())];
                names.extend(
                    self.d
                        .linetypes
                        .iter()
                        .filter(|l| !l.name.eq_ignore_ascii_case("ByLayer") && !l.name.eq_ignore_ascii_case("ByBlock"))
                        .map(|l| (json!(l.name), l.name.clone())),
                );
                line_combo(ui, id, cur, names)
            }
            DimPropKind::Lineweight => {
                let options = p.kind.options().into_iter().map(|o| (o.value, crate::i18n::t(&o.label).to_string())).collect();
                line_combo(ui, id, cur, options)
            }
            _ => {
                // A precision lists samples in the unit format chosen beside it, as AutoCAD's do.
                let precision = p.kind == DimPropKind::Precision;
                let options = dim_options(p, &Value::Object(self.values.clone()))
                    .into_iter()
                    .map(|o| (o.value, if precision { o.label } else { crate::i18n::t(&o.label).to_string() }))
                    .collect();
                let picked = combo(ui, id, cur, options);
                // An empty per-end name inherits DIMBLK; picked, it is that arrowhead.
                picked.map(|v| match (p.field, v.as_str()) {
                    ("arrowBlock1" | "arrowBlock2", Some("")) => json!("_CLOSEDFILLED"),
                    _ => v,
                })
            }
        }
    }

    /// The text style's fixed height, when it has one (it decides the text height then).
    fn fixed_height(&self) -> Option<(String, f64)> {
        let name = self.get("textStyle");
        self.d.text_style(name.as_str()?).filter(|ts| ts.height > 0.0).map(|ts| (ts.name.clone(), ts.height))
    }

    /// A labelled row: `label` then the value of `field`.
    fn row(&mut self, ui: &mut egui::Ui, label: &str, field: &str) {
        self.row_if(ui, label, field, true);
    }

    fn row_if(&mut self, ui: &mut egui::Ui, label: &str, field: &str, enabled: bool) {
        let l = ui.add_enabled(enabled, egui::Label::new(crate::i18n::t(label)));
        self.value(ui, field, l.id, enabled);
        ui.end_row();
    }

    /// A check box for Boolean variable `field`.
    fn check(&mut self, ui: &mut egui::Ui, label: &str, field: &str, enabled: bool) {
        let mut b = self.bool(field);
        if ui.add_enabled(enabled, egui::Checkbox::new(&mut b, crate::i18n::t(label))).changed() {
            self.set(field, json!(b));
        }
    }

    /// "Suppress:" with two check boxes.
    fn suppress(&mut self, ui: &mut egui::Ui, (f1, l1): (&str, &str), (f2, l2): (&str, &str)) {
        ui.label(crate::tl!("Suppress:"));
        ui.horizontal(|ui| {
            self.check(ui, l1, f1, true);
            ui.add_space(12.0);
            self.check(ui, l2, f2, true);
        });
        ui.end_row();
    }

    /// Radio buttons setting `field` to one of `options`.
    fn radios(&mut self, ui: &mut egui::Ui, field: &str, options: &[(Value, &str)], enabled: bool) {
        let cur = self.get(field);
        for (v, label) in options {
            if ui.add_enabled(enabled, egui::RadioButton::new(cur == *v, crate::i18n::t(label))).clicked() {
                self.set(field, v.clone());
            }
        }
    }

    /// Leading and trailing zero check boxes of a zero suppression variable.
    fn zeros(&mut self, ui: &mut egui::Ui, field: &str, enabled: bool) {
        let bits = self.get(field).as_u64().unwrap_or(0);
        let (lead, trail) = if field == "angularZeroSuppression" { (1, 2) } else { (4, 8) };
        let mut b = bits;
        ui.add_enabled_ui(enabled, |ui| {
            let mut l = b & lead != 0;
            let mut t = b & trail != 0;
            if ui.checkbox(&mut l, crate::tl!("Leading")).changed() {
                b ^= lead;
            }
            if ui.checkbox(&mut t, crate::tl!("Trailing")).changed() {
                b ^= trail;
            }
        });
        if b != bits {
            self.set(field, json!(b));
        }
    }

    /// Prefix and suffix rows of `field` (a `<>` template).
    fn prefix_suffix(&mut self, ui: &mut egui::Ui, field: &str, enabled: bool) {
        let template = self.get(field).as_str().unwrap_or_default().to_string();
        let (pre, suf) = split_post(&template);
        let (mut pre2, mut suf2) = (pre.clone(), suf.clone());
        for (label, text) in [(crate::tl!("Prefix:"), &mut pre2), (crate::tl!("Suffix:"), &mut suf2)] {
            let l = ui.add_enabled(enabled, egui::Label::new(label));
            ui.add_enabled(enabled, egui::TextEdit::singleline(text).desired_width(VALUE_W)).labelled_by(l.id);
            ui.end_row();
        }
        if pre2 != pre || suf2 != suf {
            self.set(field, json!(join_post(&pre2, &suf2)));
        }
    }
}

/// A titled section (a group box).
fn section(ui: &mut egui::Ui, title: &str, add: impl FnOnce(&mut egui::Ui)) {
    ui.label(RichText::new(crate::i18n::t(title)).color(Tokens::get().text));
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        add(ui);
    });
    ui.add_space(4.0);
}

/// A section's rows: labels on the left, values on the right.
fn grid(ui: &mut egui::Ui, id: &str, add: impl FnOnce(&mut egui::Ui)) {
    egui::Grid::new(id).num_columns(2).min_col_width(LABEL_W).spacing(vec2(8.0, 6.0)).show(ui, add);
}

/// A drop-down of `options` (value, label) showing `cur`'s label; the value picked.
pub(super) fn combo(ui: &mut egui::Ui, id: egui::Id, cur: &Value, options: Vec<(Value, String)>) -> Option<Value> {
    let shown = options
        .iter()
        .find(|(v, _)| v == cur)
        .map_or_else(|| cur.as_str().map(str::to_string).unwrap_or_else(|| cur.to_string()), |(_, l)| l.clone());
    let mut out = None;
    egui::ComboBox::from_id_salt(id).selected_text(shown).width(VALUE_W).show_ui(ui, |ui| {
        for (v, label) in options {
            if ui.selectable_label(v == *cur, label).clicked() {
                out = Some(v);
            }
        }
    });
    out
}

/// A drop-down of linetypes or lineweights, each name after a short line, as such lists show them.
fn line_combo(ui: &mut egui::Ui, id: egui::Id, cur: &Value, options: Vec<(Value, String)>) -> Option<Value> {
    let options = options.into_iter().map(|(v, l)| (v, format!("———— {l}"))).collect();
    combo(ui, id, cur, options)
}

/// The colors a dimension part can take, by name and color index.
const COLORS: &[(&str, i16)] = &[("ByBlock", 0), ("Red", 1), ("Yellow", 2), ("Green", 3), ("Cyan", 4), ("Blue", 5), ("Magenta", 6), ("White", 7)];

/// A color drop-down: a swatch and the color's name.
fn color_combo(ui: &mut egui::Ui, id: egui::Id, cur: &Value) -> Option<Value> {
    use cadcraft_color::Color;
    let c = serde_json::from_value::<Color>(cur.clone()).unwrap_or(Color::ByBlock);
    let text = |c: Color| {
        let mut job = egui::text::LayoutJob::default();
        let swatch = match c {
            Color::ByBlock | Color::ByLayer => Tokens::get().text_dim,
            _ => {
                let rgb = c.resolve(Color::from_aci(7), Color::from_aci(7));
                egui::Color32::from_rgb(rgb.0, rgb.1, rgb.2)
            }
        };
        job.append("■ ", 0.0, egui::TextFormat { color: swatch, font_id: crate::theme::body(), ..Default::default() });
        job.append(
            crate::i18n::t(&c.name()),
            0.0,
            egui::TextFormat { color: Tokens::get().text, font_id: crate::theme::body(), ..Default::default() },
        );
        job
    };
    let mut out = None;
    let mut all: Vec<Color> = vec![Color::ByLayer];
    all.extend(COLORS.iter().map(|(_, aci)| Color::from_aci(*aci)));
    if !all.contains(&c) {
        all.push(c);
    }
    egui::ComboBox::from_id_salt(id).selected_text(text(c)).width(VALUE_W).show_ui(ui, |ui| {
        for col in all {
            if ui.selectable_label(col == c, text(col)).clicked() {
                out = serde_json::to_value(col).ok();
            }
        }
    });
    out
}

/// The left column of tab `tab`; the right column holds the preview and [`right`].
pub(super) fn left(ui: &mut egui::Ui, ed: &mut Ed<'_>, tab: usize) {
    match tab {
        0 => lines_left(ui, ed),
        1 => symbols_left(ui, ed),
        2 => text_left(ui, ed),
        3 => fit_left(ui, ed),
        4 => primary_left(ui, ed),
        5 => alternate_left(ui, ed),
        _ => tolerances_left(ui, ed),
    }
}

/// The sections under the preview, for the tabs that have some.
pub(super) fn right(ui: &mut egui::Ui, ed: &mut Ed<'_>, tab: usize) {
    match tab {
        0 => lines_right(ui, ed),
        1 => symbols_right(ui, ed),
        2 => text_right(ui, ed),
        3 => fit_right(ui, ed),
        4 => primary_right(ui, ed),
        _ => {}
    }
}

fn lines_left(ui: &mut egui::Ui, ed: &mut Ed<'_>) {
    section(ui, "Dimension lines", |ui| {
        grid(ui, "ds_dimlines", |ui| {
            ed.row(ui, "Color:", "dimLineColor");
            ed.row(ui, "Linetype:", "dimLinetype");
            ed.row(ui, "Lineweight:", "dimLineweight");
            // Only ticks draw the dimension line past the extension lines.
            ed.row(ui, "Extend beyond ticks:", "dimLineExtend");
            ed.row(ui, "Baseline spacing:", "baselineSpacing");
            ed.suppress(ui, ("suppressDim1", "Dim line 1"), ("suppressDim2", "Dim line 2"));
        });
    });
    section(ui, "Extension lines", |ui| {
        grid(ui, "ds_extlines", |ui| {
            ed.row(ui, "Color:", "extLineColor");
            ed.row(ui, "Linetype ext line 1:", "extLinetype1");
            ed.row(ui, "Linetype ext line 2:", "extLinetype2");
            ed.row(ui, "Lineweight:", "extLineweight");
            ed.suppress(ui, ("suppressExt1", "Ext line 1"), ("suppressExt2", "Ext line 2"));
        });
    });
}

fn lines_right(ui: &mut egui::Ui, ed: &mut Ed<'_>) {
    section(ui, "Extension line placement", |ui| {
        grid(ui, "ds_extplace", |ui| {
            ed.row(ui, "Extend beyond dim lines:", "extExtend");
            ed.row(ui, "Offset from origin:", "extOffset");
        });
        ed.check(ui, "Fixed length extension lines", "fixedExt", true);
        grid(ui, "ds_extfixed", |ui| {
            let on = ed.bool("fixedExt");
            ed.row_if(ui, "Length:", "fixedExtLength", on);
        });
    });
}

fn symbols_left(ui: &mut egui::Ui, ed: &mut Ed<'_>) {
    section(ui, "Arrowheads", |ui| {
        grid(ui, "ds_arrows", |ui| {
            // The first arrowhead sets the second too, as picking it does there; the second can
            // then differ.
            let before = ed.get("arrowBlock1");
            ed.row(ui, "First:", "arrowBlock1");
            let after = ed.get("arrowBlock1");
            if after != before {
                ed.set("arrowBlock2", after);
            }
            ed.row(ui, "Second:", "arrowBlock2");
            ed.row(ui, "Leader:", "leaderArrowBlock");
            ed.row(ui, "Arrow size:", "arrowSize");
        });
    });
    section(ui, "Center marks", |ui| {
        // DIMCEN: 0 none, positive a mark of that size, negative lines too.
        let c = ed.num("centerMark");
        let size = c.abs();
        let kind = if c == 0.0 {
            0
        } else if c > 0.0 {
            1
        } else {
            2
        };
        let size_or = if size > 0.0 { size } else { 0.09 };
        let mut pick = kind;
        ui.horizontal(|ui| {
            for (i, label) in [crate::tl!("None"), crate::tl!("Mark"), crate::tl!("Line")].into_iter().enumerate() {
                if ui.radio(kind == i, label).clicked() {
                    pick = i;
                }
            }
        });
        let typed = ui
            .horizontal(|ui| {
                let l = ui.add_enabled(kind != 0, egui::Label::new(crate::tl!("Size:")));
                ui.add_enabled_ui(kind != 0, |ui| {
                    expr_field(ui, egui::Id::unique(("dimstyle_center", ed.editing)), &ed.distance(size_or), Some(l.id))
                })
                .inner
            })
            .inner
            .and_then(|t| cadcraft_engine::units::parse_distance(&t))
            .filter(|f| f.is_finite() && *f > 0.0);
        let s = typed.unwrap_or(size_or);
        let new = match pick {
            0 => 0.0,
            1 => s,
            _ => -s,
        };
        if new != c && (pick != kind || typed.is_some()) {
            ed.set("centerMark", json!(new));
        }
    });
}

fn symbols_right(ui: &mut egui::Ui, ed: &mut Ed<'_>) {
    section(ui, "Arc length symbol", |ui| {
        ed.radios(ui, "arcSymbol", &[(json!(0), "Preceding dimension text"), (json!(1), "Above dimension text"), (json!(2), "None")], true);
    });
    section(ui, "Radius jog dimension", |ui| {
        grid(ui, "ds_jog", |ui| ed.row(ui, "Jog angle:", "jogAngle"));
    });
}

fn text_left(ui: &mut egui::Ui, ed: &mut Ed<'_>) {
    section(ui, "Text appearance", |ui| {
        grid(ui, "ds_textapp", |ui| {
            ed.row(ui, "Text style:", "textStyle");
            ed.row(ui, "Text color:", "textColor");
            ed.row(ui, "Text height:", "textHeight");
        });
    });
    section(ui, "Text placement", |ui| {
        grid(ui, "ds_textplace", |ui| {
            ed.row(ui, "Vertical:", "textAbove");
            ed.row(ui, "Horizontal:", "textJust");
            ed.row(ui, "Offset from dim line:", "textGap");
        });
    });
}

fn text_right(ui: &mut egui::Ui, ed: &mut Ed<'_>) {
    section(ui, "Text alignment", |ui| {
        // DIMTIH and DIMTOH together: both horizontal, both aligned, or aligned inside only.
        let (inside, outside) = (ed.bool("textInsideHorizontal"), ed.bool("textOutsideHorizontal"));
        let now = match (inside, outside) {
            (true, true) => 0,
            (false, false) => 1,
            (false, true) => 2,
            (true, false) => 3,
        };
        for (i, label) in [crate::tl!("Horizontal"), crate::tl!("Aligned with dimension line"), crate::tl!("ISO standard")].into_iter().enumerate() {
            if ui.radio(now == i, label).clicked() {
                let (a, b) = [(true, true), (false, false), (false, true)][i];
                ed.set("textInsideHorizontal", json!(a));
                ed.set("textOutsideHorizontal", json!(b));
            }
        }
    });
}

fn fit_left(ui: &mut egui::Ui, ed: &mut Ed<'_>) {
    section(ui, "Fit options", |ui| {
        ui.label(crate::tl!(
            "If there isn't enough room to place both text and arrows inside extension lines, the first thing to move outside extension lines is:"
        ));
        ed.radios(
            ui,
            "fit",
            &[(json!(3), "Either text or arrows (best fit)"), (json!(1), "Arrows"), (json!(2), "Text"), (json!(0), "Both text and arrows")],
            true,
        );
        ed.check(ui, "Always keep text between ext lines", "textInside", true);
        ed.check(ui, "Suppress arrows if they don't fit inside extension lines", "suppressOutsideArrows", true);
    });
    section(ui, "Text placement", |ui| {
        ui.label(crate::tl!("When text is not in the default position, place it:"));
        ed.radios(
            ui,
            "textMove",
            &[
                (json!(0), "Beside the dimension line"),
                (json!(1), "Over dimension line, with leader"),
                (json!(2), "Over dimension line, without leader"),
            ],
            true,
        );
    });
}

fn fit_right(ui: &mut egui::Ui, ed: &mut Ed<'_>) {
    section(ui, "Scale for dimension features", |ui| {
        let annotative = ed.bool("annotative");
        ed.check(ui, "Annotative", "annotative", true);
        // DIMSCALE 0 scales to the layout viewport.
        let scale = ed.num("scale");
        let to_layout = scale == 0.0;
        if ui.add_enabled(!annotative, egui::RadioButton::new(to_layout, crate::tl!("Scale dimensions to layout"))).clicked() {
            ed.set("scale", json!(0.0));
        }
        ui.horizontal(|ui| {
            if ui.add_enabled(!annotative, egui::RadioButton::new(!to_layout, crate::tl!("Use overall scale of:"))).clicked() && to_layout {
                ed.set("scale", json!(1.0));
            }
            let id = egui::Id::unique(("dimstyle_field", ed.editing, "scale"));
            let shown = format!("{}", if to_layout { 1.0 } else { scale });
            let typed = ui.add_enabled_ui(!annotative && !to_layout, |ui| expr_field(ui, id, &shown, None)).inner;
            if let Some(f) = typed.and_then(|t| cadcraft_engine::units::parse_distance(&t)).filter(|f| f.is_finite()) {
                ed.set("scale", json!(f));
            }
        });
    });
    section(ui, "Fine tuning", |ui| {
        ed.check(ui, "Draw dim line between ext lines", "forceLineInside", true);
    });
}

fn primary_left(ui: &mut egui::Ui, ed: &mut Ed<'_>) {
    section(ui, "Linear dimensions", |ui| {
        grid(ui, "ds_linear", |ui| {
            ed.row(ui, "Unit format:", "linearUnit");
            ed.row(ui, "Precision:", "decimals");
            let fractions = matches!(ed.get("linearUnit").as_i64(), Some(4 | 5));
            ed.row_if(ui, "Fraction format:", "fractionFormat", fractions);
            ed.row(ui, "Decimal separator:", "decimalSeparator");
            ed.row(ui, "Round off:", "round");
            ed.prefix_suffix(ui, "post", true);
        });
        section(ui, "Measurement scale", |ui| {
            grid(ui, "ds_measure", |ui| ed.row(ui, "Scale factor:", "linearFactor"));
        });
        section(ui, "Zero suppression", |ui| ed.zeros(ui, "zeroSuppression", true));
    });
}

fn primary_right(ui: &mut egui::Ui, ed: &mut Ed<'_>) {
    section(ui, "Angular dimensions", |ui| {
        grid(ui, "ds_angular", |ui| {
            ed.row(ui, "Units format:", "angularUnit");
            ed.row(ui, "Precision:", "angularDecimals");
        });
        section(ui, "Zero suppression", |ui| ed.zeros(ui, "angularZeroSuppression", true));
    });
}

fn alternate_left(ui: &mut egui::Ui, ed: &mut Ed<'_>) {
    ed.check(ui, "Display alternate units", "alt", true);
    let on = ed.bool("alt");
    section(ui, "Alternate units", |ui| {
        grid(ui, "ds_alt", |ui| {
            ed.row_if(ui, "Unit format:", "altUnit", on);
            ed.row_if(ui, "Precision:", "altDecimals", on);
            ed.row_if(ui, "Multiplier for alt units:", "altFactor", on);
            ed.row_if(ui, "Round distances to:", "altRound", on);
            ed.prefix_suffix(ui, "altPost", on);
        });
        section(ui, "Zero suppression", |ui| ed.zeros(ui, "altZeroSuppression", on));
    });
}

/// The tolerance methods, from DIMTOL, DIMLIM and whether the deviations are equal.
#[derive(Clone, Copy, PartialEq)]
enum Method {
    None,
    Symmetrical,
    Deviation,
    Limits,
}

fn tolerances_left(ui: &mut egui::Ui, ed: &mut Ed<'_>) {
    let (tol, lim) = (ed.bool("tolerance"), ed.bool("limits"));
    let method = match (tol, lim) {
        (_, true) => Method::Limits,
        (true, _) if (ed.num("tolPlus") - ed.num("tolMinus")).abs() < 1e-12 => Method::Symmetrical,
        (true, _) => Method::Deviation,
        _ => Method::None,
    };
    section(ui, "Tolerance format", |ui| {
        grid(ui, "ds_tol", |ui| {
            let l = ui.label(crate::tl!("Method:"));
            let names = [(Method::None, "None"), (Method::Symmetrical, "Symmetrical"), (Method::Deviation, "Deviation"), (Method::Limits, "Limits")];
            let shown = names.iter().find(|(m, _)| *m == method).map_or("None", |(_, n)| *n);
            let mut pick = method;
            egui::ComboBox::from_id_salt(("dimstyle_tol_method", ed.editing)).selected_text(crate::i18n::t(shown)).width(VALUE_W).show_ui(ui, |ui| {
                for (m, n) in names {
                    if ui.selectable_label(m == method, crate::i18n::t(n)).clicked() {
                        pick = m;
                    }
                }
            });
            ui.end_row();
            let _ = l;
            if pick != method {
                ed.set("tolerance", json!(matches!(pick, Method::Symmetrical | Method::Deviation)));
                ed.set("limits", json!(pick == Method::Limits));
                if pick == Method::Symmetrical {
                    let plus = ed.get("tolPlus");
                    ed.set("tolMinus", plus);
                }
            }
            let on = pick != Method::None;
            ed.row_if(ui, "Precision:", "tolDecimals", on);
            let before = ed.get("tolPlus");
            ed.row_if(ui, "Upper value:", "tolPlus", on);
            // Symmetrical tolerances are one value, plus and minus.
            if pick == Method::Symmetrical && ed.get("tolPlus") != before {
                let plus = ed.get("tolPlus");
                ed.set("tolMinus", plus);
            }
            ed.row_if(ui, "Lower value:", "tolMinus", on && pick != Method::Symmetrical);
            ed.row_if(ui, "Scaling for height:", "tolScale", on);
            ed.row_if(ui, "Vertical position:", "tolJust", on);
        });
        section(ui, "Tolerance zero suppression", |ui| ed.zeros(ui, "tolZeroSuppression", method != Method::None));
    });
}
