//! The Block Editor on the canvas (BEDIT): a tint over the drawing area so the editor can't be
//! mistaken for the drawing, the block's base point marked at the origin, the block's
//! parameters and actions (BPARAMETER, BACTION) drawn as the editor shows them, and a bar with
//! the block's name and Save Block, Save Block As and Close Block Editor. A block with visibility
//! states gets Visibility Mode (BVMODE), the state shown (picked from a list, as AutoCAD's
//! Visibility panel offers it), Visibility States, Make Visible and Make Invisible; with BVMODE 1
//! the objects the state hides are drawn dimmed.
//!
//! Parameters and actions are picked with a click ([`target`], [`click`]; Shift+click unpicks),
//! as in AutoCAD's editor: picked ones are drawn heavier with grips at their points, and clicking
//! a grip moves that point. MOVE, ERASE and Delete act on them (the engine's
//! `blocks.element.*`).

use std::sync::Arc;

use cadcraft_engine::doc::Handle;
use cadcraft_engine::doc::dynblock::{ElementPoint, Mark, ParameterKind, dynamic_block};
use cadcraft_engine::geom::Vec2;
use cadcraft_render::DisplayList;
use egui::{Align2, Color32, FontId, Painter, Pos2, Rect, RichText, Shape, Stroke, vec2};
use serde_json::{Value, json};

use super::Xf;
use crate::CadApp;
use crate::theme::Tokens;

fn id() -> egui::Id {
    egui::Id::unique("cadcraft-block-editor-bar")
}

/// The block the Block Editor is editing in the drawing shown, and whether it has unsaved changes.
pub(crate) fn editing(app: &CadApp) -> Option<(String, bool)> {
    let st = app.session.state().ok()?;
    st.block_editor().map(|n| (n.to_string(), st.block_unsaved()))
}

/// The edited block's visibility states: their names, the one shown, and what it hides.
#[derive(Clone, Default)]
pub(crate) struct States {
    pub(crate) names: Vec<String>,
    pub(crate) current: String,
    hidden: Vec<Handle>,
}

/// [`States`] when the block has a visibility parameter, worked out once per drawing revision
/// and state shown.
pub(crate) fn states(app: &CadApp, ctx: &egui::Context) -> Option<Arc<States>> {
    type Cache = Option<((u64, u64, Option<String>), Option<Arc<States>>)>;
    let st = app.session.state().ok()?;
    let be = st.block_edit.as_ref()?;
    let key = (st.uid, st.revision, be.visibility.clone());
    let cid = egui::Id::unique("cadcraft-block-editor-states");
    if let Some((k, v)) = ctx.data(|d| d.get_temp::<Cache>(cid)).flatten()
        && k == key
    {
        return v;
    }
    let names: Option<Vec<String>> = dynamic_block(&st.doc, &be.name).and_then(|m| {
        m.parameters.into_iter().find_map(|p| match p.kind {
            ParameterKind::Visibility { states, .. } => Some(states.into_iter().map(|s| s.name).collect()),
            _ => None,
        })
    });
    let v = names.zip(be.visibility_state(&st.doc)).map(|(names, (current, hidden))| Arc::new(States { names, current, hidden }));
    ctx.data_mut(|d| d.insert_temp::<Cache>(cid, Some((key, v.clone()))));
    v
}

/// The objects the visibility state hides, dimmed (BVMODE 1 leaves them on the canvas to pick).
fn paint_dimmed(app: &CadApp, ctx: &egui::Context, p: &Painter, xf: &Xf, hidden: &[Handle]) {
    type Cache = Option<((u64, u64, usize, i64), Arc<DisplayList>)>;
    let Ok(st) = app.session.state() else { return };
    let band = xf.scale.max(1e-300).log2().round() as i64;
    let key = (st.uid, st.revision, hidden.len(), band);
    let cid = egui::Id::unique("cadcraft-block-editor-dimmed");
    let list = match ctx.data(|d| d.get_temp::<Cache>(cid)).flatten() {
        Some((k, l)) if k == key => l,
        _ => {
            let opts = cadcraft_render::Options { tolerance: 0.5 / xf.scale.max(1e-12), ..Default::default() };
            let l = Arc::new(cadcraft_render::build_entities(&st.doc, hidden.iter().filter_map(|h| st.doc.entity(*h)).map(|e| e.as_ref()), &opts));
            ctx.data_mut(|d| d.insert_temp::<Cache>(cid, Some((key, l.clone()))));
            l
        }
    };
    // The canvas colour drawn over them, a little wider, fades them toward the background.
    let all: Vec<usize> = (0..list.prims.len()).collect();
    super::draw_highlight(p, xf, &list, &all, Tokens::get().canvas.gamma_multiply(0.7), super::Look { width: 2.0, dashed: false });
}

/// Tint the drawing area while the Block Editor is open (under the drawing).
pub(super) fn wash(app: &CadApp, p: &egui::Painter, rect: Rect) {
    if editing(app).is_some() {
        p.rect_filled(rect, 0.0, Tokens::get().accent.gamma_multiply(0.12));
    }
}

/// With the pointer on an action's badge: the objects it acts on highlighted and, for a stretch,
/// its frame as a dashed outline (as AutoCAD shows an action's selection set and frame).
fn paint_action_reach(app: &CadApp, ctx: &egui::Context, p: &Painter, xf: &Xf, block: &str) {
    type Cache = Option<((u64, u64, i32, i64), Arc<DisplayList>)>;
    let Some(node) = hovered_mark(app, ctx, xf) else { return };
    let Ok(st) = app.session.state() else { return };
    let Some(m) = dynamic_block(&st.doc, block) else { return };
    let Some(a) = m.actions.iter().find(|a| a.node == node) else { return };
    let t = Tokens::get();
    let band = xf.scale.max(1e-300).log2().round() as i64;
    let key = (st.uid, st.revision, node, band);
    let cid = egui::Id::unique("cadcraft-block-editor-action-reach");
    let list = match ctx.data(|d| d.get_temp::<Cache>(cid)).flatten() {
        Some((k, l)) if k == key => l,
        _ => {
            let opts = cadcraft_render::Options { tolerance: 0.5 / xf.scale.max(1e-12), ..Default::default() };
            let ents = a.selection.iter().filter_map(|h| st.doc.entity(*h)).map(|e| e.as_ref());
            let l = Arc::new(cadcraft_render::build_entities(&st.doc, ents, &opts));
            ctx.data_mut(|d| d.insert_temp::<Cache>(cid, Some((key, l.clone()))));
            l
        }
    };
    let all: Vec<usize> = (0..list.prims.len()).collect();
    super::draw_highlight(p, xf, &list, &all, t.hover, super::Look { width: 2.0, dashed: true });
    let frame = match &a.kind {
        cadcraft_engine::doc::dynblock::ActionKind::Stretch { frame, .. } | cadcraft_engine::doc::dynblock::ActionKind::PolarStretch { frame, .. } => frame,
        _ => return,
    };
    // Two points are a rectangle's opposite corners; more, a polygon's vertices.
    let corners = match frame.as_slice() {
        [a, b] => vec![*a, Vec2::new(b.x, a.y), *b, Vec2::new(a.x, b.y)],
        more => more.to_vec(),
    };
    if corners.len() > 2 {
        let pts: Vec<Pos2> = corners.iter().map(|q| xf.to_screen(*q)).collect();
        p.extend(super::dashed_polygon(p.clip_rect(), &pts, Stroke::new(1.5, t.window_stroke), 6.0, 4.0));
    }
}

/// The base point marker and the Block Editor bar (over the drawing).
pub(super) fn paint(app: &mut CadApp, ctx: &egui::Context, p: &egui::Painter, xf: &Xf, rect: Rect) {
    let Some((name, unsaved)) = editing(app) else { return };
    let t = Tokens::get();
    // The base point: the origin of the editor's coordinates.
    let o = xf.to_screen(Vec2::ZERO);
    if rect.expand(16.0).contains(o) {
        let st = Stroke::new(1.5, t.accent);
        p.circle_stroke(o, 6.0, st);
        p.line_segment([o - vec2(12.0, 0.0), o + vec2(12.0, 0.0)], st);
        p.line_segment([o - vec2(0.0, 12.0), o + vec2(0.0, 12.0)], st);
    }
    paint_action_reach(app, ctx, p, xf, &name);
    paint_marks(app, ctx, p, xf);
    paint_grips(app, p, xf);
    let vis = states(app, ctx);
    if app.session.settings.bvmode
        && let Some(v) = &vis
        && !v.hidden.is_empty()
    {
        paint_dimmed(app, ctx, p, xf, &v.hidden);
    }
    // With the Home bar shown, the Block Editor's controls are in the bar at the top instead.
    if app.ui.show_home_bar {
        return;
    }
    let mut action: Option<(&str, bool)> = None;
    let mut pick: Option<String> = None;
    let bvmode = app.session.settings.bvmode;
    let mut toggle_mode = false;
    egui::Area::new(id()).order(egui::Order::Foreground).pivot(egui::Align2::CENTER_TOP).fixed_pos(rect.center_top() + vec2(0.0, 8.0)).show(
        ctx,
        |ui| {
            egui::Frame::new().fill(t.cmd_bg).stroke(Stroke::new(1.0, t.accent)).corner_radius(4.0).inner_margin(6.0).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(crate::tl!("Block Editor")).color(t.accent).strong());
                    ui.label(RichText::new(&name).color(t.text));
                    if unsaved {
                        ui.label(RichText::new("●").color(t.warn)).on_hover_text(crate::tl!("Unsaved changes"));
                    }
                    ui.separator();
                    if ui.add_enabled(unsaved, egui::Button::new(crate::tl!("Save Block"))).clicked() {
                        action = Some(("bsave", false));
                    }
                    // The drawing itself has no block to save under another name.
                    let current = name == cadcraft_engine::blockedit::CURRENT_DRAWING;
                    if ui.add_enabled(!current, egui::Button::new(crate::tl!("Save Block As"))).clicked() {
                        action = Some(("bsaveas", true));
                    }
                    if ui.button(crate::tl!("Close Block Editor")).clicked() {
                        action = Some(("bclose", true));
                    }
                    ui.separator();
                    if ui
                        .selectable_label(app.ui.show_authoring, crate::tl!("Authoring Palettes"))
                        .on_hover_text(crate::tl!("Show or hide the Block Authoring Palettes"))
                        .clicked()
                    {
                        app.ui.show_authoring = !app.ui.show_authoring;
                    }
                    if ui.add_enabled(!current, egui::Button::new(crate::tl!("Attribute Definition"))).clicked() {
                        action = Some(("attdef", true));
                    }
                    if let Some(v) = &vis {
                        ui.separator();
                        // BVMODE: whether objects the state hides show dimmed (on) or not at all.
                        if ui
                            .selectable_label(bvmode, crate::tl!("Visibility Mode"))
                            .on_hover_text(crate::tl!("Show the objects this visibility state hides, dimmed (BVMODE)"))
                            .clicked()
                        {
                            toggle_mode = true;
                        }
                        egui::ComboBox::from_id_salt("cadcraft-block-editor-state").selected_text(v.current.as_str()).show_ui(ui, |ui| {
                            for n in &v.names {
                                if ui.selectable_label(*n == v.current, n.as_str()).clicked() && *n != v.current {
                                    pick = Some(n.clone());
                                }
                            }
                        });
                        if ui.button(crate::tl!("Visibility States")).clicked() {
                            action = Some(("bvstate", true));
                        }
                        if ui.button(crate::tl!("Make Visible")).clicked() {
                            action = Some(("bvshow", true));
                        }
                        if ui.button(crate::tl!("Make Invisible")).clicked() {
                            action = Some(("bvhide", true));
                        }
                    }
                });
            });
        },
    );
    if toggle_mode {
        let _ = app.run("setvar", json!({ "name": "BVMODE", "value": i32::from(!bvmode) }));
    }
    if let Some(n) = pick {
        let _ = app.run("bvstate", json!({ "set": n }));
    }
    match action {
        // Prompting commands start like a menu item; BSAVE needs no answer.
        Some((id, true)) => app.start(id),
        Some((id, false)) => {
            let _ = app.run(id, json!({}));
        }
        None => {}
    }
}

/// The edited block's parameters and actions and, with BVMODE 1, the graph ids of the parameters
/// the visibility state shown leaves out (drawn dimmed; without BVMODE they aren't drawn), worked
/// out once per drawing revision, visibility state shown and BVMODE.
fn marks(app: &CadApp, ctx: &egui::Context) -> Arc<(Vec<Mark>, Vec<i32>)> {
    type Cache = Option<((u64, u64, Option<String>, bool), Arc<(Vec<Mark>, Vec<i32>)>)>;
    let Ok(st) = app.session.state() else { return Arc::default() };
    let Some(be) = &st.block_edit else { return Arc::default() };
    let bvmode = app.session.settings.bvmode;
    let key = (st.uid, st.revision, be.visibility.clone(), bvmode);
    let cid = egui::Id::unique("cadcraft-block-editor-marks");
    if let Some((k, m)) = ctx.data(|d| d.get_temp::<Cache>(cid)).flatten()
        && k == key
    {
        return m;
    }
    let m = Arc::new(if bvmode { (be.all_marks(&st.doc), be.inactive_parameters(&st.doc)) } else { (be.marks(&st.doc), Vec::new()) });
    ctx.data_mut(|d| d.insert_temp::<Cache>(cid, Some((key, m.clone()))));
    m
}

/// What a click in the Block Editor hits first: a picked parameter's or action's grip, or a
/// parameter or action.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Target {
    Grip(i32, ElementPoint),
    Mark(i32),
}

/// How far from the cursor (screen points) a mark or grip still counts as hit.
const REACH: f32 = 6.0;

fn segment_distance(a: Pos2, b: Pos2, p: Pos2) -> f32 {
    let d = b - a;
    let t = if d.length_sq() <= 1e-6 { 0.0 } else { ((p - a).dot(d) / d.length_sq()).clamp(0.0, 1.0) };
    (a + d * t).distance(p)
}

/// About where a label of `text` drawn at `at` with `align` lies (12-point text).
fn label_rect(at: Pos2, align: Align2, text: &str) -> Rect {
    let size = vec2(7.0 * text.chars().count() as f32, 14.0);
    align.anchor_size(at, size)
}

/// The graph id a mark stands for (a parameter's or an action's).
fn mark_node(m: &Mark) -> i32 {
    match m {
        Mark::Action { node, .. } => *node,
        other => other.parameter_node().unwrap_or(0),
    }
}

/// The grip or mark under `pos`, when the Block Editor is open with no command running.
pub(super) fn target(app: &CadApp, ctx: &egui::Context, xf: &Xf, pos: Option<Pos2>) -> Option<Target> {
    let pos = pos?;
    if app.session.prompting() || editing(app).is_none() {
        return None;
    }
    if let Some((n, w, _)) = app.session.element_grips().into_iter().find(|(_, _, at)| xf.to_screen(*at).distance(pos) <= REACH) {
        return Some(Target::Grip(n, w));
    }
    mark_at(app, ctx, xf, pos).map(Target::Mark)
}

/// The graph id of the parameter or action whose mark is under `pos` (grips aside).
fn mark_at(app: &CadApp, ctx: &egui::Context, xf: &Xf, pos: Pos2) -> Option<i32> {
    let to = |v: cadcraft_engine::geom::Vec3| xf.to_screen(v.xy());
    let marks = marks(app, ctx);
    marks
        .0
        .iter()
        .find(|m| match m {
            Mark::Xy { base, end, x_label, y_label, .. } => {
                let (b, e) = (base.xy(), end.xy());
                let corner = xf.to_screen(Vec2::new(e.x, b.y));
                let (sb, se) = (to(*base), to(*end));
                segment_distance(sb, corner, pos) <= REACH
                    || segment_distance(corner, se, pos) <= REACH
                    || label_rect(sb + (corner - sb) * 0.5, Align2::CENTER_TOP, x_label).contains(pos)
                    || label_rect(corner + (se - corner) * 0.5, Align2::LEFT_CENTER, y_label).contains(pos)
            }
            Mark::Linear { base, end, offset, label, .. } | Mark::Polar { base, end, offset, label, .. } => {
                let (a, b) = (base.xy(), end.xy());
                let dir = (b - a).normalized();
                let shift = Vec2::new(-dir.y, dir.x) * *offset;
                let (da, db) = (xf.to_screen(a + shift), xf.to_screen(b + shift));
                let (sa, sb) = (to(*base), to(*end));
                [(sa, da), (sb, db), (da, db)].iter().any(|(p, q)| segment_distance(*p, *q, pos) <= REACH)
                    || label_rect(da + (db - da) * 0.5, Align2::CENTER_BOTTOM, label).contains(pos)
            }
            Mark::Point { at, label_at, label, .. } => {
                let (s, l) = (to(*at), to(*label_at));
                s.distance(pos) <= REACH || segment_distance(s, l, pos) <= REACH || label_rect(l, Align2::LEFT_BOTTOM, label).contains(pos)
            }
            Mark::List { at, label, .. } => {
                let s = to(*at);
                s.distance(pos) <= REACH + 2.0 || label_rect(s + vec2(8.0, 0.0), Align2::LEFT_CENTER, label).contains(pos)
            }
            Mark::Rotation { base, end, label, .. } => {
                let (c, e) = (to(*base), to(*end));
                let r = c.distance(e);
                (pos.distance(c) - r).abs() <= REACH || segment_distance(c, e, pos) <= REACH || label_rect(c, Align2::LEFT_TOP, label).contains(pos)
            }
            Mark::Flip { base, end, label_at, label, .. } => {
                let (a, b, l) = (to(*base), to(*end), to(*label_at));
                segment_distance(a, b, pos) <= REACH || label_rect(l, Align2::LEFT_BOTTOM, label).contains(pos)
            }
            Mark::Parameter { at, label, .. } => label_rect(to(*at), Align2::LEFT_BOTTOM, label).contains(pos),
            Mark::Action { at, name, .. } => label_rect(to(*at), Align2::CENTER_CENTER, name).expand2(vec2(4.0, 2.0)).contains(pos),
        })
        .map(mark_node)
}

/// A double-click on a lookup action's mark opens its Property Lookup Table; whether it did.
/// The first click picked it, so its grip may be under the cursor too: the mark wins.
pub(super) fn double_click(app: &mut CadApp, ctx: &egui::Context, xf: &Xf, pos: Option<Pos2>) -> bool {
    let Some(pos) = pos else { return false };
    if app.session.prompting() || editing(app).is_none() {
        return false;
    }
    mark_at(app, ctx, xf, pos).is_some_and(|n| crate::blookup::open(app, n))
}

/// A click on `t`: a grip starts moving its point; a parameter or action is picked (Shift+click
/// unpicks it).
pub(super) fn click(app: &mut CadApp, t: Target, shift: bool) {
    let r = match t {
        Target::Grip(n, w) => app.session.start_element_grip(n, w).map(|_| Value::Null).map_err(|e| e.to_string()),
        Target::Mark(n) => {
            let picked = app.session.picked_elements();
            if shift && picked.contains(&n) {
                let rest: Vec<i32> = picked.into_iter().filter(|p| *p != n).collect();
                app.run("blocks.element.select", json!({ "nodes": rest }))
            } else {
                app.run("blocks.element.select", json!({ "nodes": [n], "add": true }))
            }
        }
    };
    if let Err(e) = r {
        app.session.echo(e);
    }
}

/// The picked parameters' and actions' grips: squares at their points, as entity grips.
fn paint_grips(app: &CadApp, p: &Painter, xf: &Xf) {
    let t = Tokens::get();
    for (_, _, at) in app.session.element_grips() {
        let r = Rect::from_center_size(xf.to_screen(at), vec2(9.0, 9.0));
        p.rect_filled(r, 0.0, t.grip);
        p.rect_stroke(r, 0.0, Stroke::new(1.0, t.canvas), egui::StrokeKind::Middle);
    }
}

/// A filled arrow at `at` pointing along screen direction `u`, as a linear parameter's grip.
fn arrow(p: &Painter, at: Pos2, u: egui::Vec2, color: Color32) {
    let n = vec2(-u.y, u.x);
    let (len, half) = (9.0, 5.0);
    p.add(Shape::convex_polygon(vec![at - u * (len * 0.4) + n * half, at + u * (len * 0.6), at - u * (len * 0.4) - n * half], color, Stroke::NONE));
}

/// How one mark is drawn: its lines, its labels, its grips and (an action) its badge.
struct MarkStyle {
    line: Stroke,
    accent: Color32,
    grip: Color32,
    fill: Color32,
    text: Color32,
    badge: Color32,
}

impl MarkStyle {
    /// The wide see-through band drawn under a highlighted mark, in `color`: its lines only.
    fn glow(color: Color32) -> MarkStyle {
        let none = Color32::TRANSPARENT;
        MarkStyle { line: Stroke::new(7.0, color.gamma_multiply(0.35)), accent: none, grip: none, fill: none, text: none, badge: color.gamma_multiply(0.35) }
    }
}

/// Draw each parameter and action of the edited block: a linear parameter as a dimension with
/// its label and arrow grips, a point parameter as a marker with its label, other parameters by
/// name, and actions as badges. Picked ones are drawn in the selection colour over a wide band;
/// those under the pointer, or inside a selection window being dragged, in the rollover colour.
fn paint_marks(app: &CadApp, ctx: &egui::Context, p: &Painter, xf: &Xf) {
    let t = Tokens::get();
    let marks = marks(app, ctx);
    let (all, inactive) = &*marks;
    let picked = app.session.picked_elements();
    let hovered = hovered_mark(app, ctx, xf);
    let boxed = &app.canvas.band.elements;
    for m in all {
        let node = mark_node(m);
        // A parameter the visibility state leaves out shows dimmed (BVMODE 1).
        let dim = m.parameter_node().is_some_and(|n| inactive.contains(&n));
        let fade = |c: Color32| if dim { c.gamma_multiply(0.35) } else { c };
        let lit = if picked.contains(&node) {
            Some((t.selection, 2.0))
        } else if hovered == Some(node) || boxed.contains(&node) {
            Some((t.hover, 1.5))
        } else {
            None
        };
        let st = match lit {
            Some((color, width)) => {
                draw_mark(p, xf, m, &MarkStyle::glow(color));
                MarkStyle { line: Stroke::new(width, color), accent: color, grip: fade(t.grip_dyn), fill: t.cmd_bg, text: t.text, badge: color }
            }
            None => {
                let accent = fade(t.accent);
                MarkStyle { line: Stroke::new(1.0, accent), accent, grip: fade(t.grip_dyn), fill: fade(t.canvas), text: t.text, badge: t.warn }
            }
        };
        draw_mark(p, xf, m, &st);
    }
}

/// The mark under the pointer, when the Block Editor waits for a pick (no command running).
fn hovered_mark(app: &CadApp, ctx: &egui::Context, xf: &Xf) -> Option<i32> {
    match target(app, ctx, xf, ctx.pointer_hover_pos())? {
        Target::Mark(n) => Some(n),
        Target::Grip(..) => None,
    }
}

/// `text` centred above the screen line from `a` to `b` and turned along it, upright.
fn along_text(p: &Painter, a: Pos2, b: Pos2, text: &str, font: &FontId, color: Color32) {
    let mut d = b - a;
    if d.length() < 1e-3 {
        d = vec2(1.0, 0.0);
    }
    // Upright: never upside down (left to right on screen, or bottom to top when vertical).
    if d.x < -1e-3 || (d.x.abs() <= 1e-3 && d.y > 0.0) {
        d = -d;
    }
    let u = d / d.length();
    let angle = u.y.atan2(u.x);
    let g = p.layout_no_wrap(text.to_string(), font.clone(), color);
    // Up from the line on screen (the label sits on the line's upper side).
    let n = vec2(u.y, -u.x);
    let mid = a + (b - a) * 0.5;
    let (w, h) = (g.size().x, g.size().y);
    // The galley's top-left corner such that its bottom centre is 2 points above the line.
    let pos = mid + n * 2.0 - u * (w / 2.0) + n * h;
    p.add(egui::epaint::TextShape::new(pos, g, color).with_angle(angle));
}

/// Draw mark `m` in style `st`.
fn draw_mark(p: &Painter, xf: &Xf, m: &Mark, st: &MarkStyle) {
    let font = FontId::proportional(12.0);
    let to = |v: cadcraft_engine::geom::Vec3| xf.to_screen(v.xy());
    let (line, accent, grip_dyn) = (st.line, st.accent, st.grip);
    match m {
        Mark::Xy { base, end, x_label, y_label, grips, .. } => {
            // The horizontal distance along the base, the vertical one up the end's side, and
            // square grips at the corners it has.
            let (b, e) = (base.xy(), end.xy());
            let (sb, se) = (to(*base), to(*end));
            let corner = xf.to_screen(Vec2::new(e.x, b.y));
            let other = xf.to_screen(Vec2::new(b.x, e.y));
            p.line_segment([sb, corner], line);
            p.line_segment([corner, se], line);
            for (on, at) in grips.iter().zip([sb, se, other, corner]) {
                if *on {
                    p.rect_filled(Rect::from_center_size(at, vec2(8.0, 8.0)), 0.0, grip_dyn);
                }
            }
            p.text(sb + (corner - sb) * 0.5 + vec2(0.0, 4.0), Align2::CENTER_TOP, x_label, font.clone(), accent);
            p.text(corner + (se - corner) * 0.5 + vec2(6.0, 0.0), Align2::LEFT_CENTER, y_label, font.clone(), accent);
        }
        Mark::Linear { base, end, offset, label, base_grip, end_grip, .. }
        | Mark::Polar { base, end, offset, label, base_grip, end_grip, .. } => {
            let (a, b) = (base.xy(), end.xy());
            let dir = (b - a).normalized();
            let shift = Vec2::new(-dir.y, dir.x) * *offset;
            let (da, db) = (xf.to_screen(a + shift), xf.to_screen(b + shift));
            let (sa, sb) = (to(*base), to(*end));
            p.line_segment([sa, da], line);
            p.line_segment([sb, db], line);
            p.line_segment([da, db], line);
            let along = sb - sa;
            let u = if along.length() > 1e-6 { along / along.length() } else { vec2(1.0, 0.0) };
            if *base_grip {
                arrow(p, sa, -u, grip_dyn);
            }
            if *end_grip {
                arrow(p, sb, u, grip_dyn);
            }
            // The label along the dimension line, turned with it and kept reading left to right
            // (as AutoCAD draws a linear parameter's label).
            along_text(p, da, db, label, &font, accent);
        }
        Mark::Point { at, label_at, label, grip, .. } => {
            let (s, l) = (to(*at), to(*label_at));
            p.line_segment([s, l], line);
            if *grip {
                p.rect_filled(Rect::from_center_size(s, vec2(8.0, 8.0)), 0.0, grip_dyn);
            } else {
                p.rect_stroke(Rect::from_center_size(s, vec2(8.0, 8.0)), 0.0, line, egui::StrokeKind::Middle);
            }
            p.text(l, Align2::LEFT_BOTTOM, label, font.clone(), accent);
        }
        Mark::List { at, label, grip, .. } => {
            // A list grip: a triangle pointing down, the label to its right.
            let s = to(*at);
            if *grip {
                let pts = vec![s + vec2(-6.0, -5.0), s + vec2(6.0, -5.0), s + vec2(0.0, 6.0)];
                p.add(Shape::convex_polygon(pts, grip_dyn, Stroke::new(1.0, st.fill)));
            }
            p.text(s + vec2(8.0, 0.0), Align2::LEFT_CENTER, label, font.clone(), accent);
        }
        Mark::Rotation { base, end, label, grip, .. } => {
            // The circle the radius sweeps, the radius to the default angle and a round grip on it.
            let (c, e) = (to(*base), to(*end));
            p.circle_stroke(c, c.distance(e), Stroke::new(line.width, line.color.gamma_multiply(0.6)));
            p.line_segment([c, e], line);
            p.circle_stroke(c, 3.0, line);
            if *grip {
                p.circle_filled(e, 5.0, grip_dyn);
            }
            p.text(c + vec2(6.0, 4.0), Align2::LEFT_TOP, label, font.clone(), accent);
        }
        Mark::Flip { base, end, label_at, label, grip, .. } => {
            // The reflection line, dashed, its label and an arrow grip at the base across it.
            let (a, b, l) = (to(*base), to(*end), to(*label_at));
            let along = b - a;
            let len = along.length().max(1e-6);
            let u = along / len;
            let mut d = 0.0;
            while d < len {
                let e = (d + 8.0).min(len);
                p.line_segment([a + u * d, a + u * e], line);
                d += 13.0;
            }
            if *grip {
                arrow(p, a, vec2(-u.y, u.x), grip_dyn);
            }
            p.text(l, Align2::LEFT_BOTTOM, label, font.clone(), accent);
        }
        Mark::Parameter { at, label, .. } => {
            p.text(to(*at), Align2::LEFT_BOTTOM, label, font.clone(), accent);
        }
        Mark::Action { at, name, .. } => {
            let c = to(*at);
            let g = p.layout_no_wrap(name.clone(), font.clone(), st.text);
            let r = Rect::from_center_size(c, g.size() + vec2(8.0, 4.0));
            p.rect_filled(r, 3.0, st.fill);
            p.rect_stroke(r, 3.0, Stroke::new(line.width, st.badge), egui::StrokeKind::Middle);
            p.galley(r.min + vec2(4.0, 2.0), g, st.text);
        }
    }
}
