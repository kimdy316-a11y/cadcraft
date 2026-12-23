//! The status bar's viewport scale list and lock toggle (layouts only): they show the scale of
//! the active viewport (MSPACE) or of the one selected viewport, and change it through
//! `viewport.set`.

use cadcraft_doc::{EntityKind, Handle, Space, Viewport};
use egui::{Rect, Sense, pos2, vec2};
use serde_json::json;

use crate::CadApp;
use crate::icons::{self, Icon};
use crate::theme::Tokens;

/// Standard ratio scales (paper units : model units).
pub const RATIOS: &[(&str, f64)] = &[
    ("1:1", 1.0),
    ("1:2", 0.5),
    ("1:4", 0.25),
    ("1:5", 0.2),
    ("1:8", 0.125),
    ("1:10", 0.1),
    ("1:16", 1.0 / 16.0),
    ("1:20", 0.05),
    ("1:30", 1.0 / 30.0),
    ("1:40", 0.025),
    ("1:50", 0.02),
    ("1:100", 0.01),
    ("1:200", 0.005),
    ("1:500", 0.002),
    ("1:1000", 0.001),
    ("2:1", 2.0),
    ("4:1", 4.0),
    ("8:1", 8.0),
    ("10:1", 10.0),
    ("100:1", 100.0),
];

/// Architectural scales for imperial drawings (paper inches per model inch).
pub const ARCHITECTURAL: &[(&str, f64)] = &[
    ("1/128\" = 1'-0\"", 1.0 / 1536.0),
    ("1/64\" = 1'-0\"", 1.0 / 768.0),
    ("1/32\" = 1'-0\"", 1.0 / 384.0),
    ("1/16\" = 1'-0\"", 1.0 / 192.0),
    ("3/32\" = 1'-0\"", 1.0 / 128.0),
    ("1/8\" = 1'-0\"", 1.0 / 96.0),
    ("3/16\" = 1'-0\"", 1.0 / 64.0),
    ("1/4\" = 1'-0\"", 1.0 / 48.0),
    ("3/8\" = 1'-0\"", 1.0 / 32.0),
    ("1/2\" = 1'-0\"", 1.0 / 24.0),
    ("3/4\" = 1'-0\"", 1.0 / 16.0),
    ("1\" = 1'-0\"", 1.0 / 12.0),
    ("1-1/2\" = 1'-0\"", 1.0 / 8.0),
    ("3\" = 1'-0\"", 0.25),
    ("6\" = 1'-0\"", 0.5),
    ("1'-0\" = 1'-0\"", 1.0),
];

/// Engineering (civil) scales for imperial drawings: one paper inch per tens of model feet.
pub const ENGINEERING: &[(&str, f64)] = &[
    ("1\" = 10'-0\"", 1.0 / 120.0),
    ("1\" = 20'-0\"", 1.0 / 240.0),
    ("1\" = 30'-0\"", 1.0 / 360.0),
    ("1\" = 40'-0\"", 1.0 / 480.0),
    ("1\" = 50'-0\"", 1.0 / 600.0),
    ("1\" = 60'-0\"", 1.0 / 720.0),
    ("1\" = 100'-0\"", 1.0 / 1200.0),
];

/// The scales offered for a drawing: ratios, plus architectural and engineering scales when it is imperial.
pub fn scales(metric: bool) -> Vec<(&'static str, f64)> {
    let mut v = RATIOS.to_vec();
    if !metric {
        v.extend_from_slice(ARCHITECTURAL);
        v.extend_from_slice(ENGINEERING);
    }
    v
}

fn same(a: f64, b: f64) -> bool {
    (a - b).abs() <= b.abs() * 1e-6
}

/// The viewport's scale: paper units per model unit (0 when it has no view).
pub fn scale_of(v: &Viewport) -> f64 {
    if v.view_height > 0.0 { v.height / v.view_height } else { 0.0 }
}

/// The standard scale's name `scale` is, if it is one.
pub fn standard(scale: f64, metric: bool) -> Option<&'static str> {
    scales(metric).into_iter().find(|(_, v)| same(*v, scale)).map(|(n, _)| n)
}

/// A scale as a plain number to six decimal places, the way a custom scale reads.
pub fn decimal(scale: f64) -> String {
    if !(scale.is_finite() && scale > 0.0) {
        return "?".into();
    }
    let s = format!("{scale:.6}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    // A scale too small for six places still reads as a number, not as 0.
    if s == "0" { format!("{scale:.3e}") } else { s.to_string() }
}

/// How a scale reads: a standard name, else the plain number of a custom scale.
pub fn label(scale: f64, metric: bool) -> String {
    if !(scale.is_finite() && scale > 0.0) {
        return "?".into();
    }
    standard(scale, metric).map_or_else(|| decimal(scale), str::to_string)
}

/// The viewport the control acts on: the active one (MSPACE), else the single selected one.
pub fn target(app: &CadApp) -> Option<(Handle, Viewport)> {
    let st = app.session.state().ok()?;
    if !matches!(st.space, Space::Paper(_)) {
        return None;
    }
    if let Some(a) = st.active_viewport() {
        return Some(a);
    }
    let sel = app.session.selection();
    let [h] = sel.as_slice() else { return None };
    match &st.doc.space(&st.space)?.get(*h)?.kind {
        EntityKind::Viewport(v) if v.id != 1 => Some((*h, v.clone())),
        _ => None,
    }
}

/// Draw the scale list and lock toggle ending at `right`; returns their left edge.
pub fn status(app: &mut CadApp, ui: &mut egui::Ui, right: f32, cy: f32) -> f32 {
    let Some((h, vp)) = target(app) else { return right };
    let t = Tokens::get();
    let metric = app.session.doc().is_ok_and(|d| cadcraft_render::paper::paper_unit_mm(d) == 1.0);
    let scale = scale_of(&vp);
    let p = ui.painter().clone();
    // Lock toggle.
    let lr = Rect::from_min_size(pos2(right - 20.0, cy - 9.0), vec2(18.0, 18.0));
    let lresp = ui.interact(lr, ui.scope_id().with("vp_lock"), Sense::click());
    if lresp.hovered() {
        p.rect_filled(lr, 3.0, t.control_hover.gamma_multiply(0.5));
    }
    icons::paint(&p, lr.shrink(2.0), if vp.locked { Icon::Lock } else { Icon::Unlock }, false);
    let tip = if vp.locked { crate::tl!("Unlock viewport") } else { crate::tl!("Lock viewport") };
    if lresp.on_hover_text(tip).clicked() {
        let r = app.run("viewport.set", json!({ "handle": h.hex(), "locked": !vp.locked }));
        app.canvas.list = None;
        if let Err(e) = r {
            app.status = Some((e, crate::now_ms()));
        }
    }
    // Scale list.
    let text = label(scale, metric);
    let g = p.layout_no_wrap(text, crate::theme::small(), if vp.locked { t.text_dim } else { t.text });
    let w = g.size().x + 22.0;
    let sr = Rect::from_min_max(pos2(lr.left() - 4.0 - w, cy - 9.0), pos2(lr.left() - 4.0, cy + 9.0));
    let sresp = ui.interact(sr, ui.scope_id().with("vp_scale"), Sense::click());
    p.rect_filled(sr, 3.0, if sresp.hovered() { t.control_hover } else { t.control.gamma_multiply(0.5) });
    p.galley(pos2(sr.left() + 6.0, sr.center().y - g.size().y / 2.0), g, t.text);
    let (ax, ay) = (sr.right() - 9.0, sr.center().y);
    p.line_segment([pos2(ax - 3.0, ay - 1.5), pos2(ax, ay + 1.5)], egui::Stroke::new(1.2, t.text_dim));
    p.line_segment([pos2(ax, ay + 1.5), pos2(ax + 3.0, ay - 1.5)], egui::Stroke::new(1.2, t.text_dim));
    let sresp = sresp.on_hover_text(if vp.locked { crate::tl!("Viewport is locked") } else { crate::tl!("Viewport scale") });
    let mut pick = None;
    if !vp.locked {
        egui::Popup::from_toggle_button_response(&sresp).width(150.0).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            pick = scale_menu(ui, scale, metric, 600.0);
        });
    }
    if let Some(p) = pick {
        choose(app, ui.ctx(), h, p);
    }
    custom_window(app, ui.ctx());
    sr.left()
}

/// A choice from the scale list.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pick {
    Fit,
    Scale(f64),
    Custom,
}

/// The scale list: Scale to fit, the standard scales, then Custom... to type one.
pub fn scale_menu(ui: &mut egui::Ui, scale: f64, metric: bool, max_height: f32) -> Option<Pick> {
    let mut pick = None;
    egui::ScrollArea::vertical().max_height(max_height).show(ui, |ui| {
        if ui.selectable_label(false, crate::tl!("Scale to fit")).clicked() {
            pick = Some(Pick::Fit);
        }
        ui.separator();
        for (name, v) in scales(metric) {
            if ui.selectable_label(same(v, scale), name).clicked() {
                pick = Some(Pick::Scale(v));
            }
        }
        ui.separator();
        if ui.selectable_label(standard(scale, metric).is_none(), crate::tl!("Custom...")).clicked() {
            pick = Some(Pick::Custom);
        }
    });
    if pick.is_some() {
        ui.close();
    }
    pick
}

/// The viewport whose custom scale is being typed, and the text so far.
#[derive(Clone)]
struct Typing(Handle, String);

fn typing_id() -> egui::Id {
    egui::Id::unique("vp_custom_scale")
}

/// Apply a choice from the scale list to viewport `h`.
pub fn choose(app: &mut CadApp, ctx: &egui::Context, h: Handle, pick: Pick) {
    let params = match pick {
        Pick::Fit => json!({ "handle": h.hex(), "fit": true }),
        Pick::Scale(v) => json!({ "handle": h.hex(), "scale": v }),
        Pick::Custom => {
            let now = app.session.doc().ok().and_then(|d| match &d.entity(h)?.kind {
                EntityKind::Viewport(v) => Some(decimal(scale_of(v))),
                _ => None,
            });
            ctx.data_mut(|d| d.insert_temp(typing_id(), Typing(h, now.unwrap_or_default())));
            return;
        }
    };
    apply(app, Some(params));
}

/// Run `viewport.set` with `params`, if any; a refusal shows in the status bar.
pub fn apply(app: &mut CadApp, params: Option<serde_json::Value>) {
    let Some(params) = params else { return };
    let r = app.run("viewport.set", params);
    app.canvas.list = None;
    if let Err(e) = r {
        app.status = Some((e, crate::now_ms()));
    }
}

/// The small window Custom... opens: a scale typed as a number or a ratio such as 1:45.
pub fn custom_window(app: &mut CadApp, ctx: &egui::Context) {
    let Some(Typing(h, mut text)) = ctx.data(|d| d.get_temp::<Typing>(typing_id())) else { return };
    let mut open = true;
    let mut done = None;
    egui::Window::new(crate::tl!("Custom Viewport Scale"))
        .collapsible(false)
        .resizable(false)
        .open(&mut open)
        .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .show(ctx, |ui| {
            let prompt = crate::tl!("Paper units per model unit (a number, or a ratio such as 1:45):");
            ui.label(prompt);
            let r = ui.text_edit_singleline(&mut text).accessible_name(prompt);
            r.request_focus();
            let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            ui.horizontal(|ui| {
                if ui.button(crate::tl!("OK")).clicked() || enter {
                    done = Some(true);
                }
                if ui.button(crate::tl!("Cancel")).clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    done = Some(false);
                }
            });
        });
    match (open, done) {
        (true, None) => {
            ctx.data_mut(|d| d.insert_temp(typing_id(), Typing(h, text)));
        }
        (_, Some(true)) => {
            ctx.data_mut(|d| d.remove::<Typing>(typing_id()));
            apply(app, Some(json!({ "handle": h.hex(), "scale": text.trim() })));
        }
        _ => ctx.data_mut(|d| d.remove::<Typing>(typing_id())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels() {
        assert_eq!(label(0.02, true), "1:50");
        assert_eq!(label(1.0 / 48.0, false), "1/4\" = 1'-0\"");
        assert_eq!(label(1.0 / 48.0, true), "0.020833");
        // A custom scale reads as a plain number, to six decimal places.
        assert_eq!(label(1.0 / 45.0, true), "0.022222");
        assert_eq!(label(3.0, true), "3");
        assert_eq!(label(f64::NAN, true), "?");
        assert_eq!(label(0.0, true), "?");
    }

    #[test]
    fn engineering_scales_for_imperial_drawings() {
        assert_eq!(label(1.0 / 120.0, false), "1\" = 10'-0\"");
        assert_eq!(label(1.0 / 240.0, false), "1\" = 20'-0\"");
        assert_eq!(label(1.0 / 1200.0, false), "1\" = 100'-0\"");
        assert_eq!(label(1.0 / 240.0, true), "0.004167");
        let names: Vec<_> = scales(false).into_iter().map(|(n, _)| n).collect();
        for n in ["1\" = 10'-0\"", "1\" = 20'-0\"", "1\" = 30'-0\"", "1\" = 40'-0\"", "1\" = 50'-0\"", "1\" = 60'-0\"", "1\" = 100'-0\""] {
            assert!(names.contains(&n), "{n} missing");
        }
    }
}
