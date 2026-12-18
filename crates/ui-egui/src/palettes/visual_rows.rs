//! Drop-downs that show what they choose: arrowheads as their shapes, lineweights as lines of
//! that weight, linetypes as their dash patterns (the Properties palette's dimension rows), so a
//! choice is seen before it is made.

use std::f32::consts::PI;

use egui::{Color32, Painter, Pos2, Rect, Sense, Shape, Stroke, pos2, vec2};
use serde_json::Value;

use crate::theme::Tokens;

/// What a row's samples draw.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Sample {
    Arrow,
    Lineweight,
    /// A linetype: its dash pattern (lengths in drawing units, dots 0), from the drawing.
    Linetype,
    /// No picture: a plain list (choices, Yes/No, On/Off, styles) drawn as the same box.
    Plain,
}

/// The sample of `value` (an arrowhead's block name, a lineweight in hundredths of a millimetre,
/// or a linetype's pattern) in `r`.
pub(super) fn paint(p: &Painter, r: Rect, sample: Sample, value: &Value, pattern: Option<&[f64]>, color: Color32) {
    match sample {
        Sample::Arrow => arrow(p, r, value.as_str().unwrap_or(""), color),
        Sample::Lineweight => {
            // Hundredths of a millimetre; ByBlock, ByLayer and Default (negative) draw thin.
            let w = value.as_i64().filter(|w| *w > 0).map_or(1.0, |w| (w as f32 / 100.0 * 3.5).clamp(1.0, 7.0));
            p.line_segment([pos2(r.left() + 2.0, r.center().y), pos2(r.right() - 2.0, r.center().y)], Stroke::new(w, color));
        }
        Sample::Linetype => dashes(p, r, pattern.unwrap_or(&[]), color),
        Sample::Plain => {}
    }
}

/// A linetype's dashes along `r`'s middle, at one size for all patterns.
fn dashes(p: &Painter, r: Rect, pattern: &[f64], color: Color32) {
    let (x0, x1, y) = (r.left() + 2.0, r.right() - 2.0, r.center().y);
    let period: f64 = pattern.iter().map(|x| x.abs()).sum();
    if period <= 1e-9 {
        p.line_segment([pos2(x0, y), pos2(x1, y)], Stroke::new(1.0, color));
        return;
    }
    let px = 24.0f64.clamp(4.0 / period, f64::from(x1 - x0) / period) as f32;
    let mut x = x0;
    'all: loop {
        for &d in pattern {
            let len = (d.abs() as f32 * px).max(if d == 0.0 { 1.2 } else { 0.0 });
            if d >= 0.0 {
                p.line_segment([pos2(x, y), pos2((x + len).min(x1), y)], Stroke::new(1.0, color));
            }
            x += if d < 0.0 { len.max(1.5) } else { len };
            if x >= x1 {
                break 'all;
            }
        }
    }
}

/// An arrowhead as a dimension draws it: its tip at the left end of a short dimension line.
fn arrow(p: &Painter, r: Rect, name: &str, c: Color32) {
    let key: String = name.trim_start_matches('_').chars().filter(char::is_ascii_alphanumeric).collect::<String>().to_ascii_lowercase();
    let y = r.center().y;
    let s = (r.height() * 0.38).min(7.0);
    let tip = pos2(r.left() + 3.0, y);
    let end = pos2(r.right() - 2.0, y);
    let thin = Stroke::new(1.0, c);
    let at = |dx: f32, dy: f32| pos2(tip.x + dx, y + dy);
    let base = |from: Pos2| {
        p.line_segment([from, end], thin);
    };
    match key.as_str() {
        "" | "closedfilled" => {
            p.add(Shape::convex_polygon(vec![tip, at(2.4 * s, -s * 0.55), at(2.4 * s, s * 0.55)], c, Stroke::NONE));
            base(at(2.4 * s, 0.0));
        }
        "closedblank" => {
            p.add(Shape::closed_line(vec![tip, at(2.4 * s, -s * 0.55), at(2.4 * s, s * 0.55)], thin));
            base(at(2.4 * s, 0.0));
        }
        "closed" => {
            p.add(Shape::closed_line(vec![tip, at(2.4 * s, -s * 0.55), at(2.4 * s, s * 0.55)], thin));
            base(tip);
        }
        "dot" => {
            p.circle_filled(at(s * 0.6, 0.0), s * 0.6, c);
            base(tip);
        }
        "dotsmall" => {
            p.circle_filled(at(s * 0.3, 0.0), s * 0.3, c);
            base(tip);
        }
        "dotblank" => {
            p.circle_stroke(at(s * 0.6, 0.0), s * 0.6, thin);
            base(at(s * 1.2, 0.0));
        }
        "small" => {
            p.circle_stroke(at(s * 0.3, 0.0), s * 0.3, thin);
            base(at(s * 0.6, 0.0));
        }
        "archtick" => {
            p.line_segment([at(-s * 0.6, s * 0.6), at(s * 0.6, -s * 0.6)], Stroke::new(2.2, c));
            base(tip);
        }
        "oblique" => {
            p.line_segment([at(-s * 0.6, s * 0.6), at(s * 0.6, -s * 0.6)], thin);
            base(tip);
        }
        "open" | "open30" | "open90" => {
            let half = match key.as_str() {
                "open90" => PI / 4.0,
                "open30" => PI / 12.0,
                _ => PI / 9.0,
            };
            let l = 2.4 * s;
            p.line_segment([tip, at(l * half.cos(), -l * half.sin())], thin);
            p.line_segment([tip, at(l * half.cos(), l * half.sin())], thin);
            base(tip);
        }
        "origin" => {
            p.circle_stroke(at(s * 0.6, 0.0), s * 0.6, thin);
            base(tip);
        }
        "origin2" => {
            p.circle_stroke(at(s * 0.6, 0.0), s * 0.6, thin);
            p.circle_stroke(at(s * 0.6, 0.0), s * 0.3, thin);
            base(at(s * 1.2, 0.0));
        }
        "boxblank" => {
            p.rect_stroke(Rect::from_center_size(at(s * 0.6, 0.0), vec2(s * 1.2, s * 1.2)), 0.0, thin, egui::StrokeKind::Middle);
            base(at(s * 1.2, 0.0));
        }
        "boxfilled" => {
            p.rect_filled(Rect::from_center_size(at(s * 0.6, 0.0), vec2(s * 1.2, s * 1.2)), 0.0, c);
            base(at(s * 1.2, 0.0));
        }
        "datumblank" | "datumfilled" => {
            let tri = vec![at(0.0, -s), at(0.0, s), at(1.6 * s, 0.0)];
            if key == "datumfilled" {
                p.add(Shape::convex_polygon(tri, c, Stroke::NONE));
            } else {
                p.add(Shape::closed_line(tri, thin));
            }
            base(at(1.6 * s, 0.0));
        }
        "integral" => {
            let pts: Vec<Pos2> = (0..=12)
                .map(|i| {
                    let t = i as f32 / 12.0;
                    at((t - 0.5) * s * 0.8 + s * 0.4, (t - 0.5) * 2.0 * s + (t * PI * 2.0).sin() * s * 0.25)
                })
                .collect();
            p.add(Shape::line(pts, thin));
            base(tip);
        }
        // None, and a block of the user's: the line alone.
        _ => {
            base(tip);
        }
    }
}

/// A drop-down whose face and items show their samples: `current` among `items` (value, label);
/// the value picked.
pub(super) fn choice(
    ui: &mut egui::Ui,
    id: egui::Id,
    sample: Sample,
    current: (&Value, &str),
    items: &[(Value, String, Option<Vec<f64>>)],
    current_pattern: Option<&[f64]>,
) -> Option<Value> {
    let t = Tokens::get();
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 20.0), Sense::click());
    // Flat in its cell, as AutoCAD's values are; the box and its arrow show under the pointer.
    let hovered = resp.hovered() || resp.has_focus();
    if hovered {
        ui.painter().rect_filled(rect, 0.0, t.control);
    }
    let sample_w = match sample {
        Sample::Arrow => 26.0,
        Sample::Plain => -4.0,
        _ => 48.0,
    };
    let sr = Rect::from_min_size(pos2(rect.left() + 4.0, rect.top() + 2.0), vec2(sample_w, rect.height() - 4.0));
    paint(ui.painter(), sr, sample, current.0, current_pattern, t.text);
    ui.painter().text(pos2(sr.right() + 6.0, rect.center().y), egui::Align2::LEFT_CENTER, current.1, crate::theme::body(), t.text);
    // The drop-down's arrow, as the other value boxes show it.
    if hovered {
        let c = pos2(rect.right() - 9.0, rect.center().y);
        ui.painter().add(Shape::convex_polygon(
            vec![pos2(c.x - 4.0, c.y - 2.0), pos2(c.x + 4.0, c.y - 2.0), pos2(c.x, c.y + 2.5)],
            t.text_dim,
            Stroke::NONE,
        ));
    }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, current.1));
    let mut out = None;
    egui::Popup::from_toggle_button_response(&resp).id(id).width(w.max(180.0)).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(
        |ui| {
            egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                for (v, label, pattern) in items {
                    let (r, item) = ui.allocate_exact_size(vec2(ui.available_width().max(180.0), 22.0), Sense::click());
                    let selected = v == current.0;
                    if item.hovered() || selected {
                        ui.painter().rect_filled(r, 2.0, if item.hovered() { t.control_hover } else { t.control_hover.gamma_multiply(0.5) });
                    }
                    let sr = Rect::from_min_size(pos2(r.left() + 4.0, r.top() + 2.0), vec2(sample_w, r.height() - 4.0));
                    paint(ui.painter(), sr, sample, v, pattern.as_deref(), t.text);
                    ui.painter().text(pos2(sr.right() + 6.0, r.center().y), egui::Align2::LEFT_CENTER, label, crate::theme::body(), t.text);
                    item.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, label));
                    if item.clicked() {
                        out = Some(v.clone());
                        ui.close();
                    }
                }
            });
        },
    );
    out
}
