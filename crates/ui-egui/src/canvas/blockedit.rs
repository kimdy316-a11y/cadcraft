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
use egui::{Align2, Color32, FontId, Painter, Pos2, Rect, RichText, Shape, Stroke, pos2, vec2};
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
/// AutoCAD's Block Editor colours: its grey background, the grid's minor and major lines in a
/// greyish blue (sampled from AutoCAD 2027's Block Editor), the parameters and their labels in
/// blue, and its grips in cyan.
pub(crate) const EDITOR_BG: Color32 = Color32::from_rgb(158, 158, 158);
pub(crate) const EDITOR_GRID_MINOR: Color32 = Color32::from_rgb(152, 155, 166);
pub(crate) const EDITOR_GRID_MAJOR: Color32 = Color32::from_rgb(144, 152, 176);
const PARAM_BLUE: Color32 = Color32::from_rgb(28, 36, 210);
const GRIP_CYAN: Color32 = Color32::from_rgb(110, 205, 250);
/// AutoCAD's action bar: light grey with a darker edge.
const BAR_FILL: Color32 = Color32::from_rgb(214, 214, 214);
const BAR_EDGE: Color32 = Color32::from_rgb(120, 120, 120);

/// Whether the canvas shows the Block Editor (its colours apply).
pub(crate) fn in_editor(app: &CadApp) -> bool {
    editing(app).is_some() || app.session.state().is_ok_and(|st| st.test_block.is_some())
}

/// The Block Editor's background over `rect`, as AutoCAD's: grey (its Test Block window's too).
pub(super) fn wash(app: &CadApp, p: &egui::Painter, rect: Rect) {
    if in_editor(app) {
        p.rect_filled(rect, 0.0, EDITOR_BG);
    }
}

/// With the pointer on an action's badge: the objects it acts on highlighted and, for a stretch,
/// its frame as a dashed outline (as AutoCAD shows an action's selection set and frame).
fn paint_action_reach(app: &CadApp, ctx: &egui::Context, p: &Painter, xf: &Xf, block: &str) {
    // The action under the pointer, or else the one picked (AutoCAD shows a picked action's
    // objects and frame too).
    let picked = app.session.picked_elements();
    let node = hovered_mark(app, ctx, xf).or_else(|| match picked[..] {
        [one] => Some(one),
        _ => None,
    });
    if let Some(node) = node {
        paint_one_reach(app, ctx, p, xf, block, node);
    }
}

fn paint_one_reach(app: &CadApp, ctx: &egui::Context, p: &Painter, xf: &Xf, block: &str, node: i32) {
    type Cache = Option<((u64, u64, i32, i64), Arc<DisplayList>)>;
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
        cadcraft_engine::doc::dynblock::ActionKind::Stretch { frame, .. }
        | cadcraft_engine::doc::dynblock::ActionKind::PolarStretch { frame, .. } => frame,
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
        let st = Stroke::new(1.5, PARAM_BLUE);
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

/// The parameters AutoCAD marks with its yellow alert: those that need an action and have none
/// (a visibility, alignment or base point parameter needs none). Cached per drawing revision.
fn alerts(app: &CadApp, ctx: &egui::Context) -> Arc<Vec<i32>> {
    type Cache = Option<((u64, u64), Arc<Vec<i32>>)>;
    let Ok(st) = app.session.state() else { return Arc::default() };
    let Some(be) = &st.block_edit else { return Arc::default() };
    let key = (st.uid, st.revision);
    let cid = egui::Id::unique("cadcraft-block-editor-alerts");
    if let Some((k, a)) = ctx.data(|d| d.get_temp::<Cache>(cid)).flatten()
        && k == key
    {
        return a;
    }
    let a = Arc::new(dynamic_block(&st.doc, &be.name).map(|m| unattached(&m)).unwrap_or_default());
    ctx.data_mut(|d| d.insert_temp::<Cache>(cid, Some((key, a.clone()))));
    a
}

/// The parameters of `m` that need an action and have none.
fn unattached(m: &cadcraft_engine::doc::dynblock::DynamicBlock) -> Vec<i32> {
    use cadcraft_engine::doc::dynblock::ActionKind;
    // A lookup table counts for the parameters it lists.
    let used: std::collections::HashSet<i32> = m
        .actions
        .iter()
        .flat_map(|a| {
            let listed: Vec<i32> = match &a.kind {
                ActionKind::Lookup { columns, .. } => columns.iter().map(|c| c.node).collect(),
                _ => Vec::new(),
            };
            a.connections.iter().map(|c| c.0).chain(listed)
        })
        .collect();
    m.parameters
        .iter()
        .filter(|p| {
            !matches!(
                p.kind,
                ParameterKind::Visibility { .. } | ParameterKind::Alignment { .. } | ParameterKind::BasePoint { .. } | ParameterKind::Other { .. }
            )
        })
        .filter(|p| !used.contains(&p.node))
        .map(|p| p.node)
        .collect()
}

/// Where a parameter's alert shows on screen: up and right of its first point, as AutoCAD puts it.
fn alert_rect(m: &Mark, xf: &Xf) -> Option<Rect> {
    let at = match m {
        Mark::Linear { base, .. } | Mark::Polar { base, .. } | Mark::Xy { base, .. } | Mark::Rotation { base, .. } | Mark::Flip { base, .. } => base,
        Mark::Point { at, .. } | Mark::List { at, .. } => at,
        _ => return None,
    };
    Some(Rect::from_center_size(xf.to_screen(at.xy()) + vec2(16.0, -16.0), vec2(14.0, 14.0)))
}

/// AutoCAD's alert: a yellow square with an exclamation mark.
fn paint_alert(p: &Painter, r: Rect) {
    let ink = Color32::from_rgb(40, 30, 0);
    p.rect_filled(r, 1.5, Color32::from_rgb(250, 222, 40));
    p.rect_stroke(r, 1.5, Stroke::new(1.0, Color32::from_rgb(150, 120, 0)), egui::StrokeKind::Inside);
    let x = r.center().x;
    p.line_segment([pos2(x, r.top() + 3.0), pos2(x, r.bottom() - 5.5)], Stroke::new(2.0, ink));
    p.circle_filled(pos2(x, r.bottom() - 3.0), 1.2, ink);
}

/// What a click in the Block Editor hits first: a picked parameter's or action's grip, or a
/// parameter or action.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Target {
    Grip(i32, ElementPoint),
    Mark(i32),
    /// An action bar's close box (its key).
    CloseBar(i32),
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
    if let Some(key) = close_at(app, ctx, xf, pos) {
        return Some(Target::CloseBar(key));
    }
    mark_at(app, ctx, xf, pos).map(Target::Mark)
}

/// The graph id of the parameter or action whose mark is under `pos` (grips aside).
fn mark_at(app: &CadApp, ctx: &egui::Context, xf: &Xf, pos: Pos2) -> Option<i32> {
    let to = |v: cadcraft_engine::geom::Vec3| xf.to_screen(v.xy());
    let bars = bars_now(app, ctx, xf);
    let marks = marks(app, ctx);
    marks
        .0
        .iter()
        .find(|m| match m {
            Mark::Xy { base, end, x_offset, y_offset, .. } => {
                let (b, e) = (base.xy(), end.xy());
                let corner = xf.to_screen(Vec2::new(e.x, b.y));
                let (sb, se) = (to(*base), to(*end));
                let [h, v] = cadcraft_engine::doc::dynblock::xy_dimensions(b, e, *x_offset, *y_offset);
                let (h0, h1, v0, v1) = (xf.to_screen(h.0), xf.to_screen(h.1), xf.to_screen(v.0), xf.to_screen(v.1));
                [(sb, h0), (corner, h1), (h0, h1), (corner, v0), (se, v1), (v0, v1)].iter().any(|(a, c)| segment_distance(*a, *c, pos) <= REACH)
                    // Their labels, on the lines.
                    || segment_distance(h0, h1, pos) <= 16.0
                    || segment_distance(v0, v1, pos) <= 16.0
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
            Mark::Rotation { base, end, base_angle, offset, .. } => {
                let (c, e) = (to(*base), to(*end));
                let arc: Vec<Pos2> = cadcraft_engine::doc::dynblock::rotation_arc(base.xy(), end.xy(), base_angle.xy(), *offset, 32)
                    .into_iter()
                    .map(|q| xf.to_screen(q))
                    .collect();
                let (l0, l1) = rotation_label_line(c, &arc);
                segment_distance(c, e, pos) <= REACH
                    || arc.windows(2).any(|w| segment_distance(w[0], w[1], pos) <= REACH)
                    || segment_distance(l0, l1, pos) <= 12.0
            }
            Mark::Flip { base, end, label_at, label, .. } => {
                let (a, b, l) = (to(*base), to(*end), to(*label_at));
                segment_distance(a, b, pos) <= REACH || label_rect(l, Align2::LEFT_BOTTOM, label).contains(pos)
            }
            Mark::Parameter { at, label, .. } => label_rect(to(*at), Align2::LEFT_BOTTOM, label).contains(pos),
            Mark::Action { node, .. } => icon_rect(&bars, *node).is_some_and(|r| r.contains(pos)),
            Mark::Alignment { base, end, .. } => segment_distance(to(*base), to(*end), pos) <= REACH,
            Mark::BasePoint { at, .. } => to(*at).distance(pos) <= 12.0,
        })
        .map(mark_node)
}

/// The action whose icon is under `pos`, when the Block Editor waits for a pick.
pub(super) fn action_at(app: &CadApp, ctx: &egui::Context, xf: &Xf, pos: Option<Pos2>) -> Option<i32> {
    let pos = pos?;
    if app.session.prompting() || editing(app).is_none() || app.canvas.hide_actions {
        return None;
    }
    bars_now(app, ctx, xf).into_iter().flat_map(|b| b.icons).find(|(_, r)| r.contains(pos)).map(|(n, _)| n)
}

/// What the action menu's items do.
enum ActionChoice {
    Delete,
    Selection(&'static str),
    Rename,
    ShowAll(bool),
}

/// The menu a right-click on an action's icon opens, as AutoCAD's: Delete, Action Selection Set
/// (New Selection Set, Modify Selection Set), Rename Action, Show All Actions, Hide All Actions.
pub(super) fn action_menu(app: &mut CadApp, resp: &egui::Response) {
    let Some(node) = app.canvas.action_menu else { return };
    let mut chosen = None;
    let open = crate::context_menu::popup(resp)
        .show(|ui| {
            if ui.button(crate::tl!("Delete")).clicked() {
                chosen = Some(ActionChoice::Delete);
                ui.close();
            }
            ui.menu_button(crate::tl!("Action Selection Set"), |ui| {
                if ui.button(crate::tl!("New Selection Set")).clicked() {
                    chosen = Some(ActionChoice::Selection("New"));
                    ui.close();
                }
                if ui.button(crate::tl!("Modify Selection Set")).clicked() {
                    chosen = Some(ActionChoice::Selection("Modify"));
                    ui.close();
                }
            });
            if ui.button(crate::tl!("Rename Action")).clicked() {
                chosen = Some(ActionChoice::Rename);
                ui.close();
            }
            ui.separator();
            if ui.button(crate::tl!("Show All Actions")).clicked() {
                chosen = Some(ActionChoice::ShowAll(true));
                ui.close();
            }
            if ui.button(crate::tl!("Hide All Actions")).clicked() {
                chosen = Some(ActionChoice::ShowAll(false));
                ui.close();
            }
        })
        .is_some();
    if !open || chosen.is_some() {
        app.canvas.action_menu = None;
    }
    let Some(choice) = chosen else { return };
    let r = match choice {
        ActionChoice::Delete => app.run("blocks.element.erase", json!({ "nodes": [node] })).map(|_| ()),
        ActionChoice::Selection(mode) => {
            // BACTIONSET on the action: picked first, so it asks New or Modify straight away.
            let picked = app.session.pick_elements(&[node], false).map_err(|e| e.to_string());
            picked.map(|()| {
                app.start("bactionset");
                if let Err(e) = app.session.input(cadcraft_engine::Input::Keyword(mode.into())) {
                    app.session.echo(e.to_string());
                }
            })
        }
        ActionChoice::Rename => {
            let name = marks_of(app).into_iter().find_map(|m| match m {
                Mark::Action { node: n, name, .. } if n == node => Some(name),
                _ => None,
            });
            app.canvas.rename_action = Some((node, name.unwrap_or_default()));
            Ok(())
        }
        ActionChoice::ShowAll(show) => {
            app.canvas.hide_actions = !show;
            if show {
                app.canvas.hidden_bars.clear();
            }
            Ok(())
        }
    };
    if let Err(e) = r {
        app.session.echo(e);
    }
}

/// The parameter whose mark is under `pos`, when the Block Editor waits for a pick.
pub(super) fn parameter_at(app: &CadApp, ctx: &egui::Context, xf: &Xf, pos: Option<Pos2>) -> Option<i32> {
    let pos = pos?;
    if app.session.prompting() || editing(app).is_none() {
        return None;
    }
    let n = mark_at(app, ctx, xf, pos)?;
    marks(app, ctx).0.iter().any(|m| m.parameter_node() == Some(n)).then_some(n)
}

/// What the parameter menu's items do.
enum ParamChoice {
    Delete,
    Rename(usize),
    Bar(bool),
}

/// The menu a right-click on a parameter opens: Delete, Rename Label (a polar or XY parameter's
/// two), and Show or Hide its action bar.
pub(super) fn parameter_menu(app: &mut CadApp, resp: &egui::Response) {
    let Some(node) = app.canvas.param_menu else { return };
    let mark = marks_of(app).into_iter().find(|m| m.parameter_node() == Some(node));
    let labels: Vec<String> = match &mark {
        Some(Mark::Polar { label, angle_label, .. }) => vec![label.clone(), angle_label.clone()],
        Some(Mark::Xy { x_label, y_label, .. }) => vec![x_label.clone(), y_label.clone()],
        Some(
            Mark::Linear { label, .. }
            | Mark::Point { label, .. }
            | Mark::List { label, .. }
            | Mark::Rotation { label, .. }
            | Mark::Flip { label, .. },
        ) => {
            vec![label.clone()]
        }
        _ => Vec::new(),
    };
    let has_bar = marks_of(app).iter().any(|m| matches!(m, Mark::Action { parameter: Some(p), .. } if *p == node));
    let hidden = app.canvas.hidden_bars.contains(&node);
    let mut chosen = None;
    let open = crate::context_menu::popup(resp)
        .show(|ui| {
            if ui.button(crate::tl!("Delete")).clicked() {
                chosen = Some(ParamChoice::Delete);
                ui.close();
            }
            for (i, l) in labels.iter().enumerate() {
                let text = if labels.len() > 1 { format!("{} ({l})", crate::tl!("Rename Label")) } else { crate::tl!("Rename Label").to_string() };
                if ui.button(text).clicked() {
                    chosen = Some(ParamChoice::Rename(i));
                    ui.close();
                }
            }
            if has_bar {
                ui.separator();
                let (label, show) = if hidden { (crate::tl!("Show Action Bar"), true) } else { (crate::tl!("Hide Action Bar"), false) };
                if ui.button(label).clicked() {
                    chosen = Some(ParamChoice::Bar(show));
                    ui.close();
                }
            }
        })
        .is_some();
    if !open || chosen.is_some() {
        app.canvas.param_menu = None;
    }
    let r = match chosen {
        None => return,
        Some(ParamChoice::Delete) => app.run("blocks.element.erase", json!({ "nodes": [node] })).map(|_| ()),
        Some(ParamChoice::Rename(i)) => {
            app.canvas.rename_label = Some((node, i, labels.get(i).cloned().unwrap_or_default()));
            Ok(())
        }
        Some(ParamChoice::Bar(show)) => {
            app.canvas.hidden_bars.retain(|k| *k != node);
            if !show {
                app.canvas.hidden_bars.push(node);
            } else {
                app.canvas.hide_actions = false;
            }
            Ok(())
        }
    };
    if let Err(e) = r {
        app.session.echo(e);
    }
}

/// The Block Editor's marks now (uncached), for the menu's choices.
fn marks_of(app: &CadApp) -> Vec<Mark> {
    app.session.state().ok().and_then(|st| st.block_edit.as_ref().map(|be| be.marks(&st.doc))).unwrap_or_default()
}

/// Rename Action or Rename Label: the name to edit; OK renames it (BACTIONRENAME,
/// BPARAMETERRENAME).
pub(super) fn rename_dialog(app: &mut CadApp, ctx: &egui::Context) {
    let (title, mut name, run): (&str, String, Box<dyn Fn(&str) -> (&'static str, Value)>) =
        if let Some((node, name)) = app.canvas.rename_action.take() {
            (crate::tl!("Rename Action"), name, Box::new(move |n: &str| ("bactionrename", json!({ "action": node, "name": n }))))
        } else if let Some((node, which, name)) = app.canvas.rename_label.take() {
            (crate::tl!("Rename Label"), name, Box::new(move |n: &str| ("bparameterrename", json!({ "parameter": node, "which": which, "name": n }))))
        } else {
            return;
        };
    let label = title == crate::tl!("Rename Label");
    let (mut ok, mut cancel) = (false, false);
    crate::modal::instant(ctx, egui::Id::unique("cc_rename_element")).show(ctx, |ui| {
        ui.set_width(320.0);
        ui.label(RichText::new(title).strong());
        ui.add_space(6.0);
        let edit = ui.add(egui::TextEdit::singleline(&mut name).desired_width(300.0));
        if !edit.has_focus() && !edit.lost_focus() {
            edit.request_focus();
        }
        if edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            ok = true;
        }
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui.button(crate::tl!("OK")).clicked() {
                ok = true;
            }
            if ui.button(crate::tl!("Cancel")).clicked() || crate::framework::escape_pressed(ui.ctx()) {
                cancel = true;
            }
        });
    });
    if cancel {
        return;
    }
    if ok {
        let (cmd, params) = run(name.trim());
        match app.run(cmd, params) {
            Ok(_) => return,
            Err(e) => app.session.echo(e),
        }
    }
    // Still open: keep what was typed.
    keep_renaming(app, label, &run, name);
}

/// Put the rename dialog's state back (it stays open), from the command it would run.
fn keep_renaming(app: &mut CadApp, label: bool, run: &dyn Fn(&str) -> (&'static str, Value), name: String) {
    let (_, p) = run("");
    if label {
        let node = p.get("parameter").and_then(Value::as_i64).and_then(|n| i32::try_from(n).ok()).unwrap_or(0);
        let which = p.get("which").and_then(Value::as_u64).unwrap_or(0) as usize;
        app.canvas.rename_label = Some((node, which, name));
    } else {
        let node = p.get("action").and_then(Value::as_i64).and_then(|n| i32::try_from(n).ok()).unwrap_or(0);
        app.canvas.rename_action = Some((node, name));
    }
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
        Target::CloseBar(key) => {
            app.canvas.hidden_bars.push(key);
            Ok(Value::Null)
        }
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

/// One of AutoCAD's action bars: the actions of one parameter side by side on a grey bar, at the
/// place of the first of them, with a close box at its end.
struct Bar {
    key: i32,
    rect: Rect,
    close: Rect,
    /// Each action's graph id and where its icon is.
    icons: Vec<(i32, Rect)>,
}

/// Size of an action icon's cell on its bar.
const ICON_CELL: f32 = 22.0;

/// The action bars of `marks` on screen, leaving out those closed (`hidden`).
fn action_bars(marks: &[Mark], xf: &Xf, hidden: &[i32]) -> Vec<Bar> {
    let mut bars: Vec<Bar> = Vec::new();
    for m in marks {
        let Mark::Action { node, at, parameter, .. } = m else { continue };
        let key = parameter.unwrap_or(-*node);
        if hidden.contains(&key) {
            continue;
        }
        match bars.iter_mut().find(|b| b.key == key && parameter.is_some()) {
            Some(b) => {
                let r = Rect::from_min_size(b.icons.last().map_or(b.rect.min, |(_, r)| r.right_top()), vec2(ICON_CELL, ICON_CELL));
                b.icons.push((*node, r));
            }
            None => {
                let r = Rect::from_center_size(xf.to_screen(at.xy()), vec2(ICON_CELL, ICON_CELL));
                bars.push(Bar { key, rect: r, close: Rect::NOTHING, icons: vec![(*node, r)] });
            }
        }
    }
    for b in &mut bars {
        let end = b.icons.last().map_or(b.rect.max, |(_, r)| r.right_top());
        b.close = Rect::from_min_size(end + vec2(1.0, 1.0), vec2(9.0, 9.0));
        b.rect = Rect::from_min_max(b.rect.min, pos2(b.close.right() + 2.0, b.rect.bottom()));
    }
    bars
}

/// The action bars on screen now.
fn bars_now(app: &CadApp, ctx: &egui::Context, xf: &Xf) -> Vec<Bar> {
    if app.canvas.hide_actions {
        return Vec::new();
    }
    action_bars(&marks(app, ctx).0, xf, &app.canvas.hidden_bars)
}

/// Where action `node`'s icon is on screen, if its bar shows.
fn icon_rect(bars: &[Bar], node: i32) -> Option<Rect> {
    bars.iter().flat_map(|b| b.icons.iter()).find(|(n, _)| *n == node).map(|(_, r)| *r)
}

/// Draw the action bars: grey bars, the icons (lit when picked, under the pointer or in a
/// selection window being dragged), a close box on each, and the name of the action under the
/// pointer beside it.
fn paint_bars(app: &CadApp, ctx: &egui::Context, p: &Painter, xf: &Xf, hovered: Option<i32>) {
    let t = Tokens::get();
    let bars = bars_now(app, ctx, xf);
    let marks = marks(app, ctx);
    let picked = app.session.picked_elements();
    for b in &bars {
        p.rect_filled(b.rect, 3.0, BAR_FILL);
        p.rect_stroke(b.rect, 3.0, Stroke::new(1.0, BAR_EDGE), egui::StrokeKind::Middle);
        for (node, r) in &b.icons {
            let lit = if picked.contains(node) {
                Some(t.selection)
            } else if hovered == Some(*node) || app.canvas.band.elements.contains(node) {
                Some(t.hover)
            } else {
                None
            };
            if let Some(c) = lit {
                p.rect_filled(r.shrink(1.0), 2.0, c.gamma_multiply(0.35));
                p.rect_stroke(r.shrink(1.0), 2.0, Stroke::new(1.5, c), egui::StrokeKind::Inside);
            }
            let kind = marks.0.iter().find_map(|m| match m {
                Mark::Action { node: n, kind, .. } if n == node => Some(*kind),
                _ => None,
            });
            crate::icons::paint(p, r.shrink(3.0), action_icon(kind.unwrap_or("other")), false);
        }
        // The close box: a small x.
        let c = b.close;
        let ink = Stroke::new(1.2, Color32::from_gray(70));
        p.rect_stroke(c, 1.0, Stroke::new(1.0, BAR_EDGE), egui::StrokeKind::Inside);
        p.line_segment([c.min + vec2(2.0, 2.0), c.max - vec2(2.0, 2.0)], ink);
        p.line_segment([pos2(c.left() + 2.0, c.bottom() - 2.0), pos2(c.right() - 2.0, c.top() + 2.0)], ink);
    }
    let Some(h) = hovered else { return };
    let Some(r) = icon_rect(&bars, h) else { return };
    let Some(name) = marks.0.iter().find_map(|m| match m {
        Mark::Action { node, name, .. } if *node == h => Some(name.clone()),
        _ => None,
    }) else {
        return;
    };
    let g = p.layout_no_wrap(name, FontId::proportional(12.0), t.text);
    let tr = Rect::from_min_size(r.left_bottom() + vec2(0.0, 4.0), g.size() + vec2(8.0, 4.0));
    p.rect_filled(tr, 3.0, t.cmd_bg);
    p.rect_stroke(tr, 3.0, Stroke::new(1.0, t.border), egui::StrokeKind::Middle);
    p.galley(tr.min + vec2(4.0, 2.0), g, t.text);
}

/// The action bar whose close box is under `pos`: its key.
fn close_at(app: &CadApp, ctx: &egui::Context, xf: &Xf, pos: Pos2) -> Option<i32> {
    bars_now(app, ctx, xf).into_iter().find(|b| b.close.expand(1.0).contains(pos)).map(|b| b.key)
}

/// The icon an action of `kind` shows (its palette's).
fn action_icon(kind: &str) -> crate::icons::Icon {
    use crate::icons::Icon;
    match kind {
        "move" => Icon::Move,
        "stretch" | "polarstretch" => Icon::Stretch,
        "scale" => Icon::Scale,
        "rotate" => Icon::Rotate,
        "flip" => Icon::Mirror,
        "array" => Icon::ArrayRect,
        "lookup" => Icon::Table,
        _ => Icon::Parameters,
    }
}

/// A dimension: extension lines from the measured points `from` to the dimension line `to`,
/// the line itself and an arrowhead at each end pointing out to the extension lines.
fn dimension(p: &Painter, from: [Pos2; 2], to: [Pos2; 2], line: Stroke, color: Color32) {
    p.line_segment([from[0], to[0]], line);
    p.line_segment([from[1], to[1]], line);
    p.line_segment([to[0], to[1]], line);
    let d = to[1] - to[0];
    if d.length() > 16.0 {
        let u = d / d.length();
        arrow(p, to[0] + u * 4.0, -u, color);
        arrow(p, to[1] - u * 4.0, u, color);
    }
}

/// AutoCAD's flip grip: a broad arrow whose tip is at `at`, coming from the `-n` side (`n` a
/// unit vector across the reflection line).
fn flip_grip(p: &Painter, at: Pos2, n: egui::Vec2, color: Color32) {
    let u = -n;
    // Its tail out on the far side, a shaft, and the head ending at the line.
    let (tail, neck) = (at - u * 20.0, at - u * 9.0);
    let t = vec2(-u.y, u.x);
    let shaft = [tail + t * 4.0, neck + t * 4.0, neck - t * 4.0, tail - t * 4.0];
    p.add(Shape::convex_polygon(shaft.to_vec(), color, Stroke::NONE));
    p.add(Shape::convex_polygon(vec![neck + t * 9.0, at, neck - t * 9.0], color, Stroke::NONE));
}

/// A dashed line from `a` to `b` on screen.
fn dashed(p: &Painter, a: Pos2, b: Pos2, line: Stroke) {
    let along = b - a;
    let len = along.length();
    if len < 1e-3 {
        return;
    }
    let u = along / len;
    let mut d = 0.0;
    while d < len {
        p.line_segment([a + u * d, a + u * (d + 6.0).min(len)], line);
        d += 10.0;
    }
}

/// The short line a rotation parameter's label sits along: the tangent at its arc's middle,
/// or (no arc) beside the centre `c`.
fn rotation_label_line(c: Pos2, arc: &[Pos2]) -> (Pos2, Pos2) {
    match arc.len() {
        0 | 1 => (c + vec2(6.0, 10.0), c + vec2(60.0, 10.0)),
        n => {
            let (a, b) = (arc[(n - 1) / 2], arc[n / 2 + usize::from(n % 2 == 1 && n > 2)]);
            let mid = a + (b - a) * 0.5;
            let t = if (b - a).length() > 1e-3 { (b - a) / (b - a).length() } else { vec2(1.0, 0.0) };
            (mid - t * 20.0, mid + t * 20.0)
        }
    }
}

/// How one mark is drawn: its lines, its labels, its grips and (an action) its badge.
struct MarkStyle {
    line: Stroke,
    accent: Color32,
    grip: Color32,
    fill: Color32,
}

impl MarkStyle {
    /// The wide see-through band drawn under a highlighted mark, in `color`: its lines only.
    fn glow(color: Color32) -> MarkStyle {
        let none = Color32::TRANSPARENT;
        MarkStyle { line: Stroke::new(7.0, color.gamma_multiply(0.35)), accent: none, grip: none, fill: none }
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
    let alerts = alerts(app, ctx);
    let pointer = ctx.pointer_hover_pos();
    for m in all {
        // A parameter without the action it needs: AutoCAD's yellow alert, its explanation while
        // the pointer is on it.
        if let Some(r) = m.parameter_node().filter(|n| alerts.contains(n)).and_then(|_| alert_rect(m, xf)) {
            paint_alert(p, r);
            if pointer.is_some_and(|q| r.contains(q)) {
                let tip = crate::tl!(
                    "No action has been associated with this parameter. To associate an action, use the BACTION command or the Actions tab of the Block Authoring Palettes."
                );
                let g = p.layout(tip.to_string(), FontId::proportional(12.0), t.text, 280.0);
                let tr = Rect::from_min_size(r.right_bottom() + vec2(6.0, 4.0), g.size() + vec2(10.0, 8.0));
                p.rect_filled(tr, 3.0, t.cmd_bg);
                p.rect_stroke(tr, 3.0, Stroke::new(1.0, t.border), egui::StrokeKind::Middle);
                p.galley(tr.min + vec2(5.0, 4.0), g, t.text);
            }
        }
        // Actions are drawn on their bars.
        if matches!(m, Mark::Action { .. }) {
            continue;
        }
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
                MarkStyle { line: Stroke::new(width, color), accent: color, grip: fade(GRIP_CYAN), fill: BAR_FILL }
            }
            None => {
                let accent = fade(PARAM_BLUE);
                MarkStyle { line: Stroke::new(1.0, accent), accent, grip: fade(GRIP_CYAN), fill: fade(BAR_FILL) }
            }
        };
        draw_mark(p, xf, m, &st);
    }
    paint_bars(app, ctx, p, xf, hovered);
}

/// The mark under the pointer, when the Block Editor waits for a pick (no command running).
fn hovered_mark(app: &CadApp, ctx: &egui::Context, xf: &Xf) -> Option<i32> {
    match target(app, ctx, xf, ctx.pointer_hover_pos())? {
        Target::Mark(n) => Some(n),
        Target::Grip(..) | Target::CloseBar(_) => None,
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
        Mark::Xy { base, end, x_offset, y_offset, x_label, y_label, grips, .. } => {
            // Two dimensions out from the box, as AutoCAD draws an XY parameter: the horizontal
            // one beyond the base's side, the vertical one beyond the end's; extension lines from
            // the corners, arrowheads, labels along them; square grips at the corners it has.
            let (b, e) = (base.xy(), end.xy());
            let corners = [to(*base), to(*end), xf.to_screen(Vec2::new(b.x, e.y)), xf.to_screen(Vec2::new(e.x, b.y))];
            let [h, v] = cadcraft_engine::doc::dynblock::xy_dimensions(b, e, *x_offset, *y_offset);
            let (h0, h1, v0, v1) = (xf.to_screen(h.0), xf.to_screen(h.1), xf.to_screen(v.0), xf.to_screen(v.1));
            dimension(p, [corners[0], corners[3]], [h0, h1], line, accent);
            dimension(p, [corners[3], corners[1]], [v0, v1], line, accent);
            along_text(p, h0, h1, x_label, &font, accent);
            along_text(p, v0, v1, y_label, &font, accent);
            for (on, at) in grips.iter().zip(corners) {
                if *on {
                    p.rect_filled(Rect::from_center_size(at, vec2(8.0, 8.0)), 0.0, grip_dyn);
                }
            }
        }
        Mark::Linear { base, end, offset, label, base_grip, end_grip, .. } | Mark::Polar { base, end, offset, label, base_grip, end_grip, .. } => {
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
            // A polar parameter's angle too: its label by the end, across from the distance's.
            if let Mark::Polar { angle_label, .. } = m
                && !angle_label.is_empty()
            {
                p.text(sb + vec2(8.0, 6.0), Align2::LEFT_TOP, angle_label, font.clone(), accent);
            }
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
        Mark::Rotation { base, end, base_angle, offset, label, grip, .. } => {
            // As AutoCAD draws a rotation parameter: the radius out to the default angle with a
            // round grip on its end, the circle it sweeps faintly, the base angle's line dashed,
            // and the angle as an arc between them with its label on it.
            let (c, e, a) = (to(*base), to(*end), to(*base_angle));
            p.circle_stroke(c, c.distance(e), Stroke::new(line.width, line.color.gamma_multiply(0.3)));
            dashed(p, c, a, line);
            p.line_segment([c, e], line);
            p.circle_stroke(c, 3.0, line);
            let arc: Vec<Pos2> = cadcraft_engine::doc::dynblock::rotation_arc(base.xy(), end.xy(), base_angle.xy(), *offset, 32)
                .into_iter()
                .map(|q| xf.to_screen(q))
                .collect();
            if arc.len() > 1 {
                p.add(Shape::line(arc.clone(), line));
            }
            if *grip {
                p.circle_filled(e, 5.0, grip_dyn);
            }
            let (l0, l1) = rotation_label_line(c, &arc);
            along_text(p, l0, l1, label, &font, accent);
        }
        Mark::Flip { base, end, label_at, label, grip, .. } => {
            // As AutoCAD draws a flip parameter: the reflection line dotted, its label, and the
            // flip grip at the base, a broad arrow beside the line pointing at it.
            let (a, b, l) = (to(*base), to(*end), to(*label_at));
            let along = b - a;
            let len = along.length().max(1e-6);
            let u = along / len;
            dashed(p, a, b, line);
            if *grip {
                flip_grip(p, a, vec2(-u.y, u.x), grip_dyn);
            }
            p.text(l, Align2::LEFT_BOTTOM, label, font.clone(), accent);
        }
        Mark::Parameter { at, label, .. } => {
            p.text(to(*at), Align2::LEFT_BOTTOM, label, font.clone(), accent);
        }
        Mark::Alignment { base, end, grip, .. } => {
            // The line it aligns along, and its grip at the base: a square with an arrow along
            // the line.
            let (a, b) = (to(*base), to(*end));
            p.line_segment([a, b], line);
            let along = b - a;
            let u = if along.length() > 1e-6 { along / along.length() } else { vec2(1.0, 0.0) };
            if *grip {
                p.rect_filled(Rect::from_center_size(a, vec2(8.0, 8.0)), 0.0, grip_dyn);
                arrow(p, a + u * 10.0, u, grip_dyn);
            } else {
                p.rect_stroke(Rect::from_center_size(a, vec2(8.0, 8.0)), 0.0, line, egui::StrokeKind::Middle);
            }
        }
        Mark::BasePoint { at, .. } => {
            // A circle with a cross through it.
            let c = to(*at);
            p.circle_stroke(c, 7.0, line);
            p.line_segment([c - vec2(11.0, 0.0), c + vec2(11.0, 0.0)], line);
            p.line_segment([c - vec2(0.0, 11.0), c + vec2(0.0, 11.0)], line);
        }
        // Drawn on its action bar ([`paint_bars`]).
        Mark::Action { .. } => {}
    }
}
