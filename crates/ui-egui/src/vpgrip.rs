//! The scale grip of a selected layout viewport: a triangle beside its centre grip whose click
//! opens the viewport scale list (the status bar's list, at the viewport).

use cadcraft_doc::Handle;
use egui::{Color32, Pos2, Rect, Stroke, pos2, vec2};

use crate::CadApp;
use crate::canvas::Xf;

/// The viewport the scale grip belongs to: the one viewport selected on a layout, unlocked or
/// locked (a locked one shows its list greyed), when no command is running.
fn target(app: &CadApp) -> Option<(Handle, cadcraft_doc::Viewport)> {
    if app.session.prompting() || app.session.state().ok()?.active_viewport().is_some() {
        return None;
    }
    crate::vpscale::target(app)
}

/// Where the triangle sits on the screen: right of the centre grip.
fn triangle(app: &CadApp, xf: &Xf, v: &cadcraft_doc::Viewport) -> [Pos2; 3] {
    let gs = app.session.settings.gripsize as f32;
    let c = xf.to_screen(v.center.xy()) + vec2(gs * 3.2, 0.0);
    let w = gs * 1.3;
    [c + vec2(-w, -w * 0.6), c + vec2(w, -w * 0.6), c + vec2(0.0, w * 0.9)]
}

fn hit_rect(t: &[Pos2; 3]) -> Rect {
    Rect::from_points(t).expand(3.0)
}

/// Draw the scale grip of the selected viewport.
pub(crate) fn draw(app: &CadApp, painter: &egui::Painter, xf: &Xf, hover: Option<Pos2>) {
    let Some((_, v)) = target(app) else { return };
    let t = triangle(app, xf, &v);
    let tokens = crate::theme::Tokens::get();
    let warm = hover.is_some_and(|p| hit_rect(&t).contains(p));
    let fill = if warm { Color32::from_rgb(0xff, 0x7f, 0x9f) } else { tokens.grip };
    painter.add(egui::Shape::convex_polygon(t.to_vec(), fill, Stroke::new(1.0, Color32::from_rgb(0x10, 0x30, 0x80))));
}

/// The viewport whose scale grip is under `hover`.
pub(crate) fn at(app: &CadApp, xf: &Xf, hover: Option<Pos2>) -> Option<Handle> {
    let p = hover?;
    let (h, v) = target(app)?;
    hit_rect(&triangle(app, xf, &v)).contains(p).then_some(h)
}

/// A click on the scale grip of viewport `h`: open its scale list.
pub(crate) fn click(app: &mut CadApp, h: Handle) {
    app.canvas.vp_menu = Some(h);
    app.canvas.vp_menu_fresh = true;
}

/// The open scale list of a viewport's scale grip.
pub(crate) fn menu(app: &mut CadApp, ctx: &egui::Context, xf: &Xf) {
    let Some(h) = app.canvas.vp_menu else { return };
    let Some((th, v)) = crate::vpscale::target(app).filter(|(t, _)| *t == h) else {
        app.canvas.vp_menu = None;
        return;
    };
    let metric = app.session.doc().is_ok_and(|d| cadcraft_render::paper::paper_unit_mm(d) == 1.0);
    let t = triangle(app, xf, &v);
    // Below the grip, or above it when there is more room there; the list scrolls in what there is.
    let screen = ctx.content_rect();
    let (below, above) = (screen.bottom() - t[2].y - 12.0, t[0].y - screen.top() - 12.0);
    let (at, pivot, room) = if below >= 560.0 || below >= above {
        (pos2(t[0].x, t[2].y + 4.0), egui::Align2::LEFT_TOP, below)
    } else {
        (pos2(t[0].x, t[0].y - 4.0), egui::Align2::LEFT_BOTTOM, above)
    };
    let mut pick = None;
    let area = egui::Area::new(egui::Id::unique(("vp-scale-grip", th))).order(egui::Order::Foreground).fixed_pos(at).pivot(pivot).show(ctx, |ui| {
        egui::Frame::popup(ui.style()).show(ui, |ui| {
            ui.set_width(140.0);
            if v.locked {
                ui.label(crate::tl!("Viewport is locked"));
            } else {
                pick = crate::vpscale::scale_menu(ui, crate::vpscale::scale_of(&v), metric, (room - 24.0).max(120.0));
            }
        });
    });
    let fresh = std::mem::take(&mut app.canvas.vp_menu_fresh);
    let clicked_elsewhere = !fresh && ctx.input(|i| i.pointer.any_pressed()) && !area.response.contains_pointer();
    let escape = !crate::keys::recording(ctx) && crate::framework::escape_pressed(ctx);
    if let Some(p) = pick {
        app.canvas.vp_menu = None;
        crate::vpscale::choose(app, ctx, h, p);
    } else if clicked_elsewhere || escape {
        app.canvas.vp_menu = None;
    }
    if escape {
        app.canvas.esc_used = true;
    }
}
