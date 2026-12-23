//! BPARAMETER and BACTION: authoring a dynamic block in the Block Editor. A parameter is a
//! property references to the block can change (a distance, a position, a value from a lookup
//! table); an action is what changing it does to the block's objects (stretch them, move them) or,
//! for a lookup parameter, its lookup table (filled with BLOOKUPTABLE). Both are written into the
//! block's dynamic data ([`cadcraft_doc::dynblock::add_parameter`], [`add_action`]) as AutoCAD
//! writes its own, so the block works as a dynamic block here and in AutoCAD. Only while the
//! Block Editor is open on a block; points are in the editor's coordinates (the block's base point
//! at the origin).

use cadcraft_doc::dynblock::{
    ActionKind, ActionSpec, Mark, ParamPoint, ParameterKind, ParameterSpec, add_action, add_parameter, dynamic_block, marks,
};
use cadcraft_doc::{Drawing, EntityKind, Handle};
use cadcraft_geom::{Vec2, Vec3};
use serde_json::{Value, json};

use crate::cmd::curves::{KW, handle_value};
use crate::cmd::machines::{SelOutcome, SelectPhase, number};
use crate::cmd::{CommandSpec, bad, point_param, points_param, str_param};
use crate::{Accept, EngineError, Input, Interactive, Prompt, Result, Session, Step};

mod actionset;
pub(super) use actionset::move_frame_corner;

pub(super) fn specs() -> Vec<CommandSpec> {
    let mut out = actionset::specs();
    out.extend([
        CommandSpec::new("bparameter", "Parameter", run_bparameter)
            .alias(&["-bparameter"])
            .params(
                "{type: \"linear\"|\"point\"|\"visibility\"|\"lookup\", linear: start: [x,y], end: [x,y], labelAt?: [x,y] (where the label goes; default on the line); point: at: [x,y], labelAt?: [x,y]; visibility: at: [x,y] (one state, VisibilityState0, showing every object; one per block); lookup: at: [x,y], name?: its name in the editor (default Lookup), description?: text, palette?: bool (shown in Properties; default true); label?: property name (default Distance1/Position1/Visibility1/Lookup1…), grips?: 0|1|2 (linear, default 2) or 0|1 (point, visibility, lookup, default 1)} → {node, element, label} (editor coordinates)",
            )
            .enabled(authoring)
            .interactive(|_| Ok(Box::new(BparameterM::default()))),
        CommandSpec::new("baction", "Action", run_baction)
            .alias(&["-baction"])
            .params(
                "{parameter: graph id or property name (\"Distance1\"), type: \"stretch\"|\"move\"|\"lookup\" (a lookup parameter's, and the default for one: its empty lookup table, one per parameter; fill it with BLOOKUPTABLE), point?: \"start\"|\"second\" (which end of a linear parameter it follows, default second), handles: [objects], frame?: [[x,y],[x,y]] (stretch: corners) | polygon?: [[x,y]…] (stretch: a crossing polygon), at?: [x,y] (where the action shows; default the parameter's point)} → {node, name} (editor coordinates)",
            )
            .enabled(authoring)
            .interactive(|_| Ok(Box::new(BactionM::default()))),
    ]);
    out
}

/// The Block Editor is open on a block (parameters and actions belong to a block).
fn authoring(s: &Session) -> std::result::Result<(), String> {
    match s.state() {
        Ok(st) => match &st.block_edit {
            Some(be) if be.current => Err("Parameters and actions can be added to a block only; this editor is open on the drawing itself.".into()),
            Some(_) => Ok(()),
            None => Err("Open a block in the Block Editor first (BEDIT).".into()),
        },
        Err(e) => Err(e.to_string()),
    }
}

/// The block being edited and where its base point is (the editor's origin).
fn editing(s: &Session) -> Result<(String, Vec2)> {
    authoring(s).map_err(EngineError::Other)?;
    let st = s.state()?;
    let be = st.block_edit.as_ref().ok_or_else(|| EngineError::Other("The Block Editor is not open.".into()))?;
    Ok((be.name.clone(), be.base()))
}

fn to_block(p: Vec2, base: Vec2) -> Vec3 {
    (p + base).to3(0.0)
}

fn grips_param(cmd: &str, p: &Value, most: u8, default: u8) -> Result<u8> {
    match p.get("grips") {
        None | Some(Value::Null) => Ok(default),
        Some(v) => v.as_u64().and_then(|g| u8::try_from(g).ok()).filter(|g| *g <= most).ok_or_else(|| bad(cmd, format!("`grips` is 0 to {most}"))),
    }
}

/// How far `at` is to the left of the line from `a` to `b` (negative: to its right).
fn offset_of(a: Vec2, b: Vec2, at: Vec2) -> f64 {
    let d = b - a;
    let len = d.len();
    if len <= 1e-12 { 0.0 } else { (d.x * (at.y - a.y) - d.y * (at.x - a.x)) / len }
}

fn run_bparameter(s: &mut Session, p: &Value) -> Result<Value> {
    let (block, base) = editing(s)?;
    let label = str_param(p, "label").map(str::trim).filter(|l| !l.is_empty()).map(str::to_string);
    let spec = match str_param(p, "type").map(str::to_ascii_lowercase).as_deref() {
        Some("linear") => {
            let start = point_param(p, "start").ok_or_else(|| bad("bparameter", "`start` ([x, y]) is required"))?;
            let end = point_param(p, "end").ok_or_else(|| bad("bparameter", "`end` ([x, y]) is required"))?;
            let label_offset = point_param(p, "labelAt").map_or(0.0, |at| offset_of(start, end, at));
            ParameterSpec::Linear {
                base: to_block(start, base),
                end: to_block(end, base),
                label,
                label_offset,
                grips: grips_param("bparameter", p, 2, 2)?,
            }
        }
        Some("point") => {
            let at = point_param(p, "at").ok_or_else(|| bad("bparameter", "`at` ([x, y]) is required"))?;
            let label_at = point_param(p, "labelAt").unwrap_or(at);
            ParameterSpec::Point { at: to_block(at, base), label, label_at: to_block(label_at, base), grips: grips_param("bparameter", p, 1, 1)? }
        }
        Some("visibility") => {
            let at = point_param(p, "at").ok_or_else(|| bad("bparameter", "`at` ([x, y]) is required"))?;
            let objects = s.doc()?.model.iter().map(|e| e.handle).collect();
            ParameterSpec::Visibility { at: to_block(at, base), label, objects, grips: grips_param("bparameter", p, 1, 1)? }
        }
        Some("lookup") => {
            let at = point_param(p, "at").ok_or_else(|| bad("bparameter", "`at` ([x, y]) is required"))?;
            let show = match p.get("palette") {
                None | Some(Value::Null) => true,
                Some(v) => v.as_bool().ok_or_else(|| bad("bparameter", "`palette` is true or false"))?,
            };
            ParameterSpec::Lookup {
                at: to_block(at, base),
                label,
                name: str_param(p, "name").map(str::trim).filter(|n| !n.is_empty()).map(str::to_string),
                description: str_param(p, "description").unwrap_or_default().to_string(),
                show,
                grips: grips_param("bparameter", p, 1, 1)?,
            }
        }
        Some("rotation") => {
            let at = point_param(p, "base").ok_or_else(|| bad("bparameter", "`base` ([x, y]) is required"))?;
            let end = point_param(p, "end").ok_or_else(|| bad("bparameter", "`end` ([x, y]: the radius, at the default angle) is required"))?;
            let base_angle = match p.get("baseAngle") {
                None | Some(Value::Null) => 0.0,
                Some(v) => v.as_f64().filter(|a| a.is_finite()).ok_or_else(|| bad("bparameter", "`baseAngle` is a number of degrees"))?.to_radians(),
            };
            ParameterSpec::Rotation {
                base: to_block(at, base),
                end: to_block(end, base),
                base_angle,
                label,
                grips: grips_param("bparameter", p, 1, 1)?,
            }
        }
        Some("flip") => {
            let start = point_param(p, "base").ok_or_else(|| bad("bparameter", "`base` ([x, y]) is required"))?;
            let end = point_param(p, "end").ok_or_else(|| bad("bparameter", "`end` ([x, y]) is required"))?;
            let label_at = point_param(p, "labelAt").unwrap_or((start + end) * 0.5);
            ParameterSpec::Flip {
                base: to_block(start, base),
                end: to_block(end, base),
                label_at: to_block(label_at, base),
                label,
                grips: grips_param("bparameter", p, 1, 1)?,
            }
        }
        Some("polar") => {
            let start = point_param(p, "start").ok_or_else(|| bad("bparameter", "`start` ([x, y]) is required"))?;
            let end = point_param(p, "end").ok_or_else(|| bad("bparameter", "`end` ([x, y]) is required"))?;
            let label_offset = point_param(p, "labelAt").map_or(0.0, |at| offset_of(start, end, at));
            ParameterSpec::Polar {
                base: to_block(start, base),
                end: to_block(end, base),
                label,
                angle_label: str_param(p, "angleLabel").map(str::trim).filter(|l| !l.is_empty()).map(str::to_string),
                label_offset,
                grips: grips_param("bparameter", p, 2, 2)?,
            }
        }
        Some("xy") => {
            let start = point_param(p, "start").ok_or_else(|| bad("bparameter", "`start` ([x, y]) is required"))?;
            let end = point_param(p, "end").ok_or_else(|| bad("bparameter", "`end` ([x, y]) is required"))?;
            let grips = grips_param("bparameter", p, 4, 1)?;
            if grips == 3 {
                return Err(bad("bparameter", "an XY parameter has 0, 1, 2 or 4 grips"));
            }
            let text = |k: &str| str_param(p, k).map(str::trim).filter(|l| !l.is_empty()).map(str::to_string);
            let offset = |k: &str| p.get(k).and_then(Value::as_f64).filter(|v| v.is_finite());
            ParameterSpec::Xy {
                base: to_block(start, base),
                end: to_block(end, base),
                x_label: text("xLabel"),
                y_label: text("yLabel"),
                grips,
                x_offset: offset("xOffset"),
                y_offset: offset("yOffset"),
            }
        }
        Some("alignment") => {
            let at = point_param(p, "base").ok_or_else(|| bad("bparameter", "`base` ([x, y]) is required"))?;
            let end = point_param(p, "end").ok_or_else(|| bad("bparameter", "`end` ([x, y]: the alignment direction) is required"))?;
            let perpendicular = match p.get("perpendicular") {
                None | Some(Value::Null) => true,
                Some(v) => v.as_bool().ok_or_else(|| bad("bparameter", "`perpendicular` is true or false"))?,
            };
            ParameterSpec::Alignment { base: to_block(at, base), end: to_block(end, base), perpendicular }
        }
        Some("base") | Some("basepoint") => {
            let at = point_param(p, "at").ok_or_else(|| bad("bparameter", "`at` ([x, y]) is required"))?;
            ParameterSpec::BasePoint { at: to_block(at, base) }
        }
        _ => {
            return Err(bad(
                "bparameter",
                "`type` is \"point\", \"linear\", \"polar\", \"xy\", \"rotation\", \"alignment\", \"flip\", \"visibility\", \"lookup\" or \"base\"",
            ));
        }
    };
    let visibility = matches!(spec, ParameterSpec::Visibility { .. });
    let node = add_parameter(s.doc_mut()?, &block, &spec).map_err(|e| bad("bparameter", e))?;
    // A parameter added after visibility states shows its grips in the state the editor shows.
    if !visibility {
        super::bvstate::parameter_added(s, node)?;
    }
    let m = cadcraft_doc::dynblock::dynamic_block(s.doc()?, &block);
    let made = m.as_ref().and_then(|m| m.parameters.iter().find(|p| p.node == node));
    Ok(json!({ "node": node, "element": made.map(|p| p.element.clone()), "label": made.and_then(|p| p.kind.label().map(str::to_string)) }))
}

/// A parameter of the edited block as BACTION follows it, in editor coordinates.
#[derive(Clone, Debug, PartialEq)]
enum Followed {
    Linear {
        node: i32,
        base: Vec2,
        end: Vec2,
        /// How far the dimension line is drawn to the left of base → end.
        offset: f64,
    },
    Point {
        node: i32,
        at: Vec2,
        label_at: Vec2,
    },
    /// A polar parameter, drawn as a linear one is.
    Polar {
        node: i32,
        base: Vec2,
        end: Vec2,
        offset: f64,
    },
    /// An XY parameter: the box from `base` to `end`.
    Xy {
        node: i32,
        base: Vec2,
        end: Vec2,
    },
    /// A lookup parameter (its action is its lookup table).
    Lookup {
        node: i32,
        at: Vec2,
    },
    /// A rotation parameter about `base` (its action rotates).
    Rotation {
        node: i32,
        base: Vec2,
        end: Vec2,
    },
    /// A flip parameter, its reflection line from `base` to `end` (its action flips).
    Flip {
        node: i32,
        base: Vec2,
        end: Vec2,
        label_at: Vec2,
    },
}

impl Followed {
    fn node(&self) -> i32 {
        match self {
            Followed::Linear { node, .. }
            | Followed::Point { node, .. }
            | Followed::Lookup { node, .. }
            | Followed::Rotation { node, .. }
            | Followed::Polar { node, .. }
            | Followed::Xy { node, .. }
            | Followed::Flip { node, .. } => *node,
        }
    }

    /// A two-point parameter's base and end (linear, polar, XY).
    fn two_points(&self) -> Option<(Vec2, Vec2)> {
        match self {
            Followed::Linear { base, end, .. } | Followed::Polar { base, end, .. } | Followed::Xy { base, end, .. } => Some((*base, *end)),
            _ => None,
        }
    }

    /// How far `p` is from what the Block Editor draws of the parameter: its points, its
    /// dimension or reflection line, its grips and (counted at half the distance, as a label is
    /// wider than a line) its label.
    fn distance(&self, p: Vec2) -> f64 {
        let label = |at: Vec2| (at - p).len() * 0.5;
        match self {
            Followed::Linear { base, end, offset, .. } | Followed::Polar { base, end, offset, .. } => {
                let dir = (*end - *base).normalized();
                let shift = Vec2::new(-dir.y, dir.x) * *offset;
                let (da, db) = (*base + shift, *end + shift);
                [
                    segment_distance(*base, *end, p),
                    segment_distance(da, db, p),
                    segment_distance(*base, da, p),
                    segment_distance(*end, db, p),
                    label((da + db) * 0.5),
                ]
                .into_iter()
                .fold(f64::INFINITY, f64::min)
            }
            Followed::Xy { base, end, .. } => {
                let corner = Vec2::new(end.x, base.y);
                [
                    segment_distance(*base, corner, p),
                    segment_distance(corner, *end, p),
                    label((*base + corner) * 0.5),
                    label((corner + *end) * 0.5),
                    (Vec2::new(base.x, end.y) - p).len(),
                ]
                .into_iter()
                .fold(f64::INFINITY, f64::min)
            }
            Followed::Point { at, label_at, .. } => (*at - p).len().min(segment_distance(*at, *label_at, p)).min(label(*label_at)),
            Followed::Lookup { at, .. } => (*at - p).len().min(label(*at)),
            // On the circle the radius sweeps, its radius line, or the base point.
            Followed::Rotation { base, end, .. } => {
                ((p - *base).len() - (*end - *base).len()).abs().min(segment_distance(*base, *end, p)).min((p - *base).len())
            }
            Followed::Flip { base, end, label_at, .. } => segment_distance(*base, *end, p).min(label(*label_at)),
        }
    }
}

/// The parameters of `block` an action can follow, in editor coordinates.
fn followable(d: &Drawing, block: &str, base: Vec2) -> Vec<Followed> {
    let lookups: Vec<i32> = dynamic_block(d, block)
        .map(|m| m.parameters.iter().filter(|p| matches!(p.kind, ParameterKind::Lookup { .. })).map(|p| p.node).collect())
        .unwrap_or_default();
    marks(d, block)
        .into_iter()
        .filter_map(|m| match m {
            Mark::Linear { node, base: b, end, offset, .. } => Some(Followed::Linear { node, base: b.xy() - base, end: end.xy() - base, offset }),
            Mark::Polar { node, base: b, end, offset, .. } => Some(Followed::Polar { node, base: b.xy() - base, end: end.xy() - base, offset }),
            Mark::Xy { node, base: b, end, .. } => Some(Followed::Xy { node, base: b.xy() - base, end: end.xy() - base }),
            Mark::Point { node, at, label_at, .. } => Some(Followed::Point { node, at: at.xy() - base, label_at: label_at.xy() - base }),
            Mark::List { node, at, .. } if lookups.contains(&node) => Some(Followed::Lookup { node, at: at.xy() - base }),
            Mark::Rotation { node, base: b, end, .. } => Some(Followed::Rotation { node, base: b.xy() - base, end: end.xy() - base }),
            Mark::Flip { node, base: b, end, label_at, .. } => {
                Some(Followed::Flip { node, base: b.xy() - base, end: end.xy() - base, label_at: label_at.xy() - base })
            }
            _ => None,
        })
        .collect()
}

/// Whether lookup parameter `node` of `block` has its lookup table already (one per parameter).
fn has_table(d: &Drawing, block: &str, node: i32) -> bool {
    dynamic_block(d, block).is_some_and(|m| {
        m.actions.iter().any(|a| matches!(&a.kind, ActionKind::Lookup { columns, .. } if columns.iter().any(|c| c.lookup && c.node == node)))
    })
}

/// The parameter named by `v`: its graph id, or its property name ("Distance1").
fn parameter_named(d: &Drawing, block: &str, base: Vec2, v: &Value) -> Result<Followed> {
    let list = followable(d, block, base);
    let m = cadcraft_doc::dynblock::dynamic_block(d, block);
    let node = match v {
        Value::Number(n) => n.as_i64().and_then(|n| i32::try_from(n).ok()),
        Value::String(t) => t.trim().parse::<i32>().ok().or_else(|| {
            m.as_ref()?
                .parameters
                .iter()
                .find(|p| p.kind.labels().iter().any(|l| l.eq_ignore_ascii_case(t.trim())) || p.element.eq_ignore_ascii_case(t.trim()))
                .map(|p| p.node)
        }),
        _ => None,
    };
    let node = node.ok_or_else(|| bad("baction", format!("no parameter {v} in the block")))?;
    match list.into_iter().find(|f| f.node() == node) {
        Some(f) => Ok(f),
        None if m.is_some_and(|m| m.parameters.iter().any(|p| p.node == node)) => Err(bad("baction", "that parameter can't have actions yet")),
        None => Err(bad("baction", format!("no parameter {v} in the block"))),
    }
}

/// How far `p` is from the segment from `a` to `b`.
fn segment_distance(a: Vec2, b: Vec2, p: Vec2) -> f64 {
    let d = b - a;
    let t = if d.len2() <= 1e-24 { 0.0 } else { ((p - a).dot(d) / d.len2()).clamp(0.0, 1.0) };
    (a + d * t).dist(p)
}

/// Whether `p` is inside the stretch frame: a box's two corners, or a polygon.
fn in_frame(frame: &[Vec2], p: Vec2) -> bool {
    match frame {
        [a, b] => cadcraft_geom::Bounds2::new(*a, *b).contains(p),
        poly => cadcraft_geom::point_in_polygon(poly, p),
    }
}

/// What a stretch with `frame` does to each of `handles` (editor objects): lines and polylines
/// move their vertices inside it (listed; left out with none inside), other objects move whole when their
/// first grip (a circle's centre, a text's insertion point) is inside, else not at all and they
/// are left out. Returns (selection, vertex lists).
fn stretch_lists(d: &Drawing, handles: &[Handle], frame: &[Vec2]) -> (Vec<Handle>, Vec<(Handle, Vec<i32>)>) {
    let (mut selection, mut vertices) = (Vec::new(), Vec::new());
    for h in handles {
        let Some(e) = d.entity(*h) else { continue };
        let listed: Option<Vec<i32>> = match &e.kind {
            EntityKind::Line(l) => {
                Some([l.a.xy(), l.b.xy()].iter().enumerate().filter(|(_, p)| in_frame(frame, **p)).map(|(i, _)| i as i32).collect())
            }
            EntityKind::LwPolyline(pl) => {
                Some(pl.vertices.iter().enumerate().filter(|(_, v)| in_frame(frame, v.p)).filter_map(|(i, _)| i32::try_from(i).ok()).collect())
            }
            k => {
                if !k.grips().first().is_some_and(|p| in_frame(frame, *p)) {
                    continue;
                }
                None
            }
        };
        // A line or polyline with no vertex inside wouldn't change.
        if listed.as_ref().is_some_and(Vec::is_empty) {
            continue;
        }
        selection.push(*h);
        if let Some(v) = listed {
            vertices.push((*h, v));
        }
    }
    (selection, vertices)
}

/// The red of the X on an action's parameter point.
pub const ACTION_POINT_RED: cadcraft_color::Rgb = cadcraft_color::Rgb(0xff, 0x3b, 0x3b);
/// The blue of a stretch frame being set up (light enough to see on the dark canvas).
pub const STRETCH_FRAME_BLUE: cadcraft_color::Rgb = cadcraft_color::Rgb(0x4d, 0xa3, 0xff);

/// The closed outline through `frame` (two points or more) as blue dashes, as a stretch frame is
/// drawn while it is set up.
fn dashed_outline(s: &Session, frame: &[Vec2]) -> Vec<cadcraft_doc::Entity> {
    let px = s.pixel_size();
    let mut out = Vec::new();
    if frame.len() > 1 {
        let closed = frame.iter().copied().chain(frame.first().copied()).collect::<Vec<_>>();
        for w in closed.windows(2) {
            for (a, b) in dashes(w[0], w[1], px * 8.0, px * 5.0) {
                out.push(colored(crate::cmd::helpers::line(a, b), STRETCH_FRAME_BLUE));
            }
        }
    }
    out
}

/// An object of `kind` drawn in colour `rgb` (a preview mark).
fn colored(kind: EntityKind, rgb: cadcraft_color::Rgb) -> cadcraft_doc::Entity {
    let mut e = cadcraft_doc::Entity::new(Handle::default(), kind);
    e.common.color = cadcraft_color::Color::True(rgb);
    e
}

/// The dashes of a dashed line from `a` to `b`: `dash` long with `gap` between (drawing units).
fn dashes(a: Vec2, b: Vec2, dash: f64, gap: f64) -> Vec<(Vec2, Vec2)> {
    let len = (b - a).len();
    if len <= 1e-12 || dash <= 0.0 {
        return Vec::new();
    }
    let u = (b - a) * (1.0 / len);
    let mut out = Vec::new();
    let mut d = 0.0;
    while d < len && out.len() < 2000 {
        out.push((a + u * d, a + u * (d + dash).min(len)));
        d += dash + gap;
    }
    out
}

/// Where an action following `param` at its `point` is shown by default (editor coordinates):
/// at that point of the parameter.
fn shown_point(param: &Followed, point: ParamPoint) -> Vec2 {
    match (param.two_points(), param) {
        (Some((b, e)), _) => match point {
            ParamPoint::Base => b,
            ParamPoint::End => e,
            ParamPoint::BaseXEndY => Vec2::new(b.x, e.y),
            ParamPoint::EndXBaseY => Vec2::new(e.x, b.y),
        },
        (None, Followed::Point { at, .. } | Followed::Lookup { at, .. }) => *at,
        (None, Followed::Rotation { base: b, .. } | Followed::Flip { base: b, .. }) => *b,
        (None, _) => Vec2::ZERO,
    }
}

/// What an array or polar stretch action takes besides its objects.
#[derive(Clone, Debug, Default)]
struct ActionOpts {
    /// Array: the distance between columns, and rows (XY parameters; 0 for none).
    column: f64,
    row: f64,
    /// Polar stretch: objects that only turn.
    rotate_only: Vec<Handle>,
}

/// Add the action `kind` following `param` (at its `point`), on `handles`.
#[allow(clippy::too_many_arguments)]
fn add(
    s: &mut Session,
    param: &Followed,
    kind: &str,
    point: ParamPoint,
    handles: &[Handle],
    frame: Option<Vec<Vec2>>,
    at: Option<Vec2>,
    opts: &ActionOpts,
) -> Result<Value> {
    let (block, base) = editing(s)?;
    if handles.len() > cadcraft_doc::dynblock::MAX_ACTION_ITEMS {
        return Err(bad("baction", "too many objects"));
    }
    let missing: Vec<String> = handles.iter().filter(|h| s.doc().ok().and_then(|d| d.entity(**h)).is_none()).map(|h| h.hex()).collect();
    if !missing.is_empty() {
        return Err(bad("baction", format!("no such object in the block: {}", missing.join(", "))));
    }
    let shown = shown_point(param, point);
    let at = to_block(at.unwrap_or(shown), base);
    match (param, kind) {
        (Followed::Lookup { .. }, "lookup") => {}
        (Followed::Lookup { .. }, _) => return Err(bad("baction", "a lookup parameter's action is its lookup table (`type`: \"lookup\")")),
        (_, "lookup") => return Err(bad("baction", "a lookup action needs a lookup parameter")),
        (Followed::Rotation { .. }, k) if k != "rotate" => return Err(bad("baction", "a rotation parameter's action is a rotate action")),
        (Followed::Flip { .. }, k) if k != "flip" => return Err(bad("baction", "a flip parameter's action is a flip action")),
        (Followed::Rotation { .. }, "rotate") | (Followed::Flip { .. }, "flip") => {}
        (_, "rotate" | "flip") => {
            return Err(bad("baction", format!("a {kind} action needs a {} parameter", if kind == "rotate" { "rotation" } else { "flip" })));
        }
        (Followed::Polar { .. }, "polarstretch") => {}
        (_, "polarstretch") => return Err(bad("baction", "a polar stretch action needs a polar parameter")),
        (Followed::Point { .. }, "scale" | "array") => return Err(bad("baction", format!("a point parameter can't have a {kind} action"))),
        _ => {}
    }
    let spec = match kind {
        "stretch" => {
            let frame = frame.ok_or_else(|| bad("baction", "a stretch needs `frame` (two corners) or `polygon`"))?;
            if frame.len() < 2 || frame.len() > cadcraft_doc::dynblock::MAX_ACTION_ITEMS || frame.iter().any(|p| !p.is_finite()) {
                return Err(bad("baction", "`frame` needs two corners, `polygon` three or more points"));
            }
            let (selection, vertices) = stretch_lists(s.doc()?, handles, &frame);
            if selection.is_empty() {
                return Err(bad("baction", "none of the objects is in the stretch frame"));
            }
            let frame = frame.iter().map(|p| *p + base).collect();
            ActionSpec::Stretch { parameter: param.node(), point, frame, selection, vertices, at }
        }
        "move" => ActionSpec::Move { parameter: param.node(), point, selection: handles.to_vec(), at },
        "lookup" => ActionSpec::Lookup { parameter: param.node(), at },
        "rotate" => ActionSpec::Rotate { parameter: param.node(), selection: handles.to_vec(), at },
        "flip" => ActionSpec::Flip { parameter: param.node(), selection: handles.to_vec(), at },
        "scale" => ActionSpec::Scale { parameter: param.node(), selection: handles.to_vec(), at },
        "array" => {
            if !(opts.column.is_finite() && opts.column > 0.0) {
                return Err(bad("baction", "an array needs `column`: the distance between columns, greater than zero"));
            }
            ActionSpec::Array { parameter: param.node(), selection: handles.to_vec(), column: opts.column, row: opts.row.max(0.0), at }
        }
        "polarstretch" => {
            let frame = frame.ok_or_else(|| bad("baction", "a polar stretch needs `frame` (two corners) or `polygon`"))?;
            if frame.len() < 2 || frame.len() > cadcraft_doc::dynblock::MAX_ACTION_ITEMS || frame.iter().any(|p| !p.is_finite()) {
                return Err(bad("baction", "`frame` needs two corners, `polygon` three or more points"));
            }
            let (selection, vertices) = stretch_lists(s.doc()?, handles, &frame);
            if selection.is_empty() && opts.rotate_only.is_empty() {
                return Err(bad("baction", "none of the objects is in the stretch frame"));
            }
            let frame = frame.iter().map(|p| *p + base).collect();
            ActionSpec::PolarStretch { parameter: param.node(), point, frame, selection, vertices, rotate_only: opts.rotate_only.clone(), at }
        }
        _ => {
            return Err(bad(
                "baction",
                "`type` is \"move\", \"scale\", \"stretch\", \"polarstretch\", \"rotate\", \"flip\", \"array\" or \"lookup\"",
            ));
        }
    };
    let node = add_action(s.doc_mut()?, &block, &spec).map_err(|e| bad("baction", e))?;
    // Active in the visibility state the editor shows, as a parameter added there is.
    super::bvstate::parameter_added(s, node)?;
    let name = cadcraft_doc::dynblock::dynamic_block(s.doc()?, &block).and_then(|m| m.actions.into_iter().find(|a| a.node == node)).map(|a| a.name);
    Ok(json!({ "node": node, "name": name }))
}

fn run_baction(s: &mut Session, p: &Value) -> Result<Value> {
    let (block, base) = editing(s)?;
    let which = p.get("parameter").ok_or_else(|| bad("baction", "`parameter` (graph id or property name) is required"))?;
    let param = parameter_named(s.doc()?, &block, base, which)?;
    let kind = match (str_param(p, "type"), &param) {
        (Some(t), _) => t.trim().to_ascii_lowercase().replace(' ', ""),
        // A lookup parameter has one kind of action, and it acts on no objects.
        (None, Followed::Lookup { .. }) => "lookup".to_string(),
        (None, Followed::Rotation { .. }) => "rotate".to_string(),
        (None, Followed::Flip { .. }) => "flip".to_string(),
        (None, _) => return Err(bad("baction", "`type` is required")),
    };
    if kind == "lookup" {
        return add(s, &param, &kind, ParamPoint::End, &[], None, point_param(p, "at"), &ActionOpts::default());
    }
    let point = match str_param(p, "point").map(str::to_ascii_lowercase).as_deref() {
        None | Some("second") | Some("end") => ParamPoint::End,
        Some("start") | Some("base") => ParamPoint::Base,
        Some("xcorner") | Some("endxbasey") => ParamPoint::EndXBaseY,
        Some("ycorner") | Some("basexendy") => ParamPoint::BaseXEndY,
        Some(o) => return Err(bad("baction", format!("`point` is \"start\" or \"second\", not \"{o}\""))),
    };
    let handles: Vec<Handle> = match p.get("handles") {
        Some(Value::Array(a)) => {
            a.iter().map(|v| handle_value(v).ok_or_else(|| bad("baction", format!("{v} is not an object handle")))).collect::<Result<_>>()?
        }
        Some(_) => return Err(bad("baction", "`handles` is an array of object handles")),
        None => s.selection(),
    };
    if handles.is_empty() {
        return Err(bad("baction", "`handles`: the objects the action acts on"));
    }
    let frame = match (points_param(p, "frame"), points_param(p, "polygon")) {
        (Some(f), _) if f.len() == 2 => Some(f),
        (Some(_), _) => return Err(bad("baction", "`frame` is two corners")),
        (None, Some(poly)) if poly.len() >= 3 => Some(poly),
        (None, Some(_)) => return Err(bad("baction", "`polygon` needs three or more points")),
        (None, None) => None,
    };
    let number = |k: &str| p.get(k).and_then(Value::as_f64).unwrap_or(0.0);
    let rotate_only: Vec<Handle> = match p.get("rotateOnly") {
        Some(Value::Array(a)) => {
            a.iter().map(|v| handle_value(v).ok_or_else(|| bad("baction", format!("{v} is not an object handle")))).collect::<Result<_>>()?
        }
        Some(Value::Null) | None => Vec::new(),
        Some(_) => return Err(bad("baction", "`rotateOnly` is an array of object handles")),
    };
    let opts = ActionOpts { column: number("column"), row: number("row"), rotate_only };
    add(s, &param, &kind, point, &handles, frame, point_param(p, "at"), &opts)
}

/// Read keyword input: `text` (any case, an optional leading `_`) against `options`, each
/// (keyword, its shortcut). The keyword's own spelling, when one matches.
fn keyword<'a>(text: &str, options: &[(&'a str, &str)]) -> Option<&'a str> {
    let t = text.trim();
    let t = t.strip_prefix('_').unwrap_or(t);
    options.iter().find(|(k, short)| t.eq_ignore_ascii_case(k) || t.eq_ignore_ascii_case(short)).map(|(k, _)| *k)
}

fn text_of(i: &Input) -> Option<&str> {
    match i {
        Input::Keyword(t) | Input::Text(t) => Some(t.as_str()),
        _ => None,
    }
}

/// The name a new parameter gets by default: `prefix` alone when free (element names only, as
/// for the element "Lookup"), else `prefix` and the lowest free number; property labels
/// (`labels`) always take a number (Lookup1).
fn next_name(s: &Session, prefix: &str, labels: bool) -> String {
    let used: Vec<String> = s
        .state()
        .ok()
        .and_then(|st| dynamic_block(&st.doc, &st.block_edit.as_ref()?.name))
        .map(|m| {
            if labels {
                m.parameters.iter().filter_map(|p| p.kind.label().map(str::to_string)).collect()
            } else {
                m.parameters.iter().map(|p| p.element.clone()).chain(m.actions.iter().map(|a| a.name.clone())).collect()
            }
        })
        .unwrap_or_default();
    let free = |n: &str| !used.iter().any(|u| u.eq_ignore_ascii_case(n));
    if !labels && free(prefix) {
        return prefix.to_string();
    }
    (1..).map(|i| format!("{prefix}{i}")).find(|n| free(n)).unwrap_or_else(|| format!("{prefix}1"))
}

/// Options AutoCAD offers that are not available yet: answered with a message.
fn not_yet(s: &mut Session, what: &str) -> Result<Step> {
    s.echo(format!("{what} is not available yet."));
    Ok(Step::Continue)
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum PStage {
    #[default]
    Type,
    Start,
    End,
    LinearLabel,
    LinearGrips,
    Location,
    PointLabel,
    PointGrips,
    VisibilityGrips,
    /// Typing the property name, then back to the stage it was asked at.
    Label(&'static str),
    /// A rotation parameter: base point, radius, default angle (or the base angle first), grips.
    RotBase,
    RotRadius,
    RotAngle,
    RotBaseAngle,
    RotGrips,
    /// An XY parameter: where its horizontal dimension goes, then its vertical one (each placed
    /// as a linear parameter's is), then its grips (after its two corners).
    XyX,
    XyY,
    XyGrips,
    /// An alignment parameter: its base point, then its direction (or its type).
    AlignBase,
    AlignDir,
    /// A base point parameter's location.
    BaseAt,
    /// A flip parameter: the reflection line's base and end, the label, grips.
    FlipBase,
    FlipEnd,
    FlipLabel,
    FlipGrips,
    /// A lookup parameter's name in the editor, its description, and whether Properties shows it.
    Name,
    Description,
    Palette,
}

/// BPARAMETER's prompts, as AutoCAD asks them on the command line.
#[derive(Default)]
struct BparameterM {
    stage: PStage,
    linear: bool,
    visibility: bool,
    lookup: bool,
    /// A lookup parameter's name, description and "not in Properties" (Palette No).
    name: Option<String>,
    description: String,
    hidden: bool,
    start: Vec2,
    end: Vec2,
    label_at: Vec2,
    label: Option<String>,
    /// A rotation parameter (`start` its base, `end` its radius at the default angle) and its
    /// base angle (radians).
    rotation: bool,
    base_angle: f64,
    /// A flip parameter (`start`, `end` its reflection line).
    flip: bool,
    /// A polar parameter (asked as a linear one is), an XY one, an alignment one and whether it
    /// aligns perpendicular (else tangent), a base point one.
    polar: bool,
    xy: bool,
    align: bool,
    tangent: bool,
    basept: bool,
    /// An XY parameter's dimensions: how far out from the box each stands (None: the default).
    x_offset: Option<f64>,
    y_offset: Option<f64>,
}

const TYPES: &[(&str, &str)] = &[
    ("Alignment", "A"),
    ("Base", "B"),
    ("pOint", "O"),
    ("Linear", "L"),
    ("Polar", "P"),
    ("Xy", "X"),
    ("Rotation", "R"),
    ("Flip", "F"),
    ("Visibility", "V"),
    ("looKup", "K"),
];

impl BparameterM {
    fn make(&self, s: &mut Session, grips: u8) -> Result<Step> {
        let label = self.label.clone();
        let p = if self.polar {
            json!({ "type": "polar", "start": [self.start.x, self.start.y], "end": [self.end.x, self.end.y], "labelAt": [self.label_at.x, self.label_at.y], "label": label, "grips": grips })
        } else if self.xy {
            json!({ "type": "xy", "start": [self.start.x, self.start.y], "end": [self.end.x, self.end.y], "grips": grips, "xOffset": self.x_offset, "yOffset": self.y_offset })
        } else if self.align {
            json!({ "type": "alignment", "base": [self.start.x, self.start.y], "end": [self.end.x, self.end.y], "perpendicular": !self.tangent })
        } else if self.basept {
            json!({ "type": "base", "at": [self.start.x, self.start.y] })
        } else if self.rotation {
            json!({ "type": "rotation", "base": [self.start.x, self.start.y], "end": [self.end.x, self.end.y], "baseAngle": self.base_angle.to_degrees(), "label": label, "grips": grips })
        } else if self.flip {
            json!({ "type": "flip", "base": [self.start.x, self.start.y], "end": [self.end.x, self.end.y], "labelAt": [self.label_at.x, self.label_at.y], "label": label, "grips": grips })
        } else if self.lookup {
            json!({ "type": "lookup", "at": [self.start.x, self.start.y], "label": label, "name": self.name, "description": self.description, "palette": !self.hidden, "grips": grips })
        } else if self.visibility {
            json!({ "type": "visibility", "at": [self.start.x, self.start.y], "label": label, "grips": grips })
        } else if self.linear {
            json!({ "type": "linear", "start": [self.start.x, self.start.y], "end": [self.end.x, self.end.y], "labelAt": [self.label_at.x, self.label_at.y], "label": label, "grips": grips })
        } else {
            json!({ "type": "point", "at": [self.start.x, self.start.y], "labelAt": [self.label_at.x, self.label_at.y], "label": label, "grips": grips })
        };
        run_bparameter(s, &p).map(|_| Step::Done)
    }

    /// An XY parameter's dimension offsets that put its horizontal dimension through `p`'s Y and
    /// its vertical one through `p`'s X (out from the box, as [`xy_dimensions`] takes them).
    fn xy_offsets(&self, p: Vec2) -> (f64, f64) {
        let down = if self.start.y <= self.end.y { -1.0 } else { 1.0 };
        let right = if self.end.x >= self.start.x { 1.0 } else { -1.0 };
        ((p.y - self.start.y) * down, (p.x - self.end.x) * right)
    }

    /// An XY parameter's preview: its two dimensions, each with extension lines and its label,
    /// out from the box `start`–`end` by `x_off` and `y_off`.
    fn xy_preview(
        &self,
        end: Vec2,
        x_off: f64,
        y_off: f64,
        labels: [String; 2],
        h: f64,
        text: &dyn Fn(Vec2, String) -> EntityKind,
    ) -> Vec<EntityKind> {
        use crate::cmd::helpers::line;
        let (b, e) = (self.start, end);
        let [hd, vd] = cadcraft_doc::dynblock::xy_dimensions(b, e, x_off, y_off);
        let [xl, yl] = labels;
        vec![
            line(b, hd.0),
            line(Vec2::new(e.x, b.y), hd.1),
            line(hd.0, hd.1),
            line(Vec2::new(e.x, b.y), vd.0),
            line(e, vd.1),
            line(vd.0, vd.1),
            text((hd.0 + hd.1) * 0.5 + Vec2::new(0.0, h * 0.3), xl),
            text((vd.0 + vd.1) * 0.5 + Vec2::new(h * 0.3, 0.0), yl),
        ]
    }

    /// The option keywords of the first point's prompt.
    fn options(&self, i: &Input) -> Option<&'static str> {
        let opts: &[(&str, &str)] = if self.linear {
            &[("Name", "N"), ("Label", "L"), ("Chain", "C"), ("Description", "D"), ("Base", "B"), ("Palette", "P"), ("Value set", "V")]
        } else if self.visibility || self.lookup {
            &[("Name", "N"), ("Label", "L"), ("Description", "D"), ("Palette", "P")]
        } else {
            &[("Name", "N"), ("Label", "L"), ("Chain", "C"), ("Description", "D"), ("Palette", "P")]
        };
        text_of(i).and_then(|t| keyword(t, opts))
    }
}

impl Interactive for BparameterM {
    fn name(&self) -> &'static str {
        "BPARAMETER"
    }
    fn prompt(&self, s: &Session) -> Prompt {
        match self.stage {
            PStage::Type => Prompt::new("Enter parameter type", KW).kw(&TYPES.iter().map(|(k, _)| *k).collect::<Vec<_>>()),
            PStage::Start if self.polar || self.xy => {
                Prompt::new("Specify base point", Accept::POINT).kw(&["Name", "Label", "Chain", "Description", "Palette"])
            }
            PStage::XyX => Prompt::new("Specify location of the horizontal dimension", Accept::POINT),
            PStage::XyY => Prompt::new("Specify location of the vertical dimension", Accept::POINT),
            PStage::XyGrips => Prompt::new("Enter number of grips", KW).kw(&["0", "1", "2", "4"]).default("1"),
            PStage::AlignBase => Prompt::new("Specify base point of alignment", Accept::POINT),
            PStage::AlignDir => Prompt::new("Specify alignment direction or alignment type", Accept::POINT).kw(&["Type"]).base(self.start),
            PStage::BaseAt => Prompt::new("Specify parameter location", Accept::POINT),
            PStage::Start => Prompt::new("Specify start point", Accept::POINT)
                .kw(&["Name", "Label", "Chain", "Description", "Base", "Palette", "Value set"])
                .deferred(),
            PStage::End => Prompt::new("Specify endpoint", Accept::POINT).base(self.start),
            PStage::LinearLabel | PStage::PointLabel => Prompt::new("Specify label location", Accept::POINT),
            PStage::LinearGrips => Prompt::new("Enter number of grips", KW).kw(&["0", "1", "2"]).default("2"),
            PStage::Location if self.visibility || self.lookup => {
                Prompt::new("Specify parameter location", Accept::POINT).kw(&["Name", "Label", "Description", "Palette"])
            }
            PStage::Location => Prompt::new("Specify parameter location", Accept::POINT).kw(&["Name", "Label", "Chain", "Description", "Palette"]),
            PStage::PointGrips | PStage::VisibilityGrips => Prompt::new("Enter number of grips", KW).kw(&["0", "1"]).default("1"),
            PStage::Label("lookup") => {
                Prompt::new("Enter lookup property label", Accept::TEXT).default(self.label.clone().unwrap_or_else(|| next_name(s, "Lookup", true)))
            }
            PStage::Label(what) => Prompt::new(format!("Enter {what} property label"), Accept::TEXT),
            PStage::Name => {
                Prompt::new("Enter parameter name", Accept::TEXT).default(self.name.clone().unwrap_or_else(|| next_name(s, "Lookup", false)))
            }
            PStage::Description => Prompt::new("Enter property description", Accept::TEXT),
            PStage::RotBase => Prompt::new("Specify base point", Accept::POINT).kw(&["Name", "Label", "Description", "Palette"]),
            PStage::RotRadius => Prompt::new("Specify radius of parameter", Accept::POINT).base(self.start),
            PStage::RotAngle => {
                Prompt::new("Specify default rotation angle", Accept::POINT_OR_NUMBER).kw(&["Base angle"]).default("0").base(self.start)
            }
            PStage::RotBaseAngle => Prompt::new("Specify base angle", Accept::POINT_OR_NUMBER).default("0").base(self.start),
            PStage::FlipBase => Prompt::new("Specify base point of reflection line", Accept::POINT).kw(&["Name", "Label", "Description", "Palette"]),
            PStage::FlipEnd => Prompt::new("Specify endpoint of reflection line", Accept::POINT).base(self.start),
            PStage::FlipLabel => Prompt::new("Specify label location", Accept::POINT),
            PStage::RotGrips | PStage::FlipGrips => Prompt::new("Enter number of grips", KW).kw(&["0", "1"]).default("1"),
            PStage::Palette => {
                Prompt::new("Display property in Properties palette", KW).kw(&["Yes", "No"]).default(if self.hidden { "No" } else { "Yes" })
            }
        }
    }
    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        if matches!(i, Input::Cancel) {
            return Ok(Step::Cancel);
        }
        match self.stage {
            PStage::Type => {
                let Some(t) = text_of(&i) else { return Ok(Step::Continue) };
                match keyword(t, TYPES) {
                    Some("Linear") => (self.linear, self.stage) = (true, PStage::Start),
                    Some("pOint") => (self.linear, self.stage) = (false, PStage::Location),
                    Some("Visibility") => (self.visibility, self.stage) = (true, PStage::Location),
                    Some("looKup") => (self.lookup, self.stage) = (true, PStage::Location),
                    Some("Rotation") => (self.rotation, self.stage) = (true, PStage::RotBase),
                    Some("Polar") => (self.linear, self.polar, self.stage) = (true, true, PStage::Start),
                    Some("Xy") => (self.xy, self.stage) = (true, PStage::Start),
                    Some("Alignment") => (self.align, self.stage) = (true, PStage::AlignBase),
                    Some("Base") => (self.basept, self.stage) = (true, PStage::BaseAt),
                    Some("Flip") => (self.flip, self.stage) = (true, PStage::FlipBase),
                    Some(other) => return Err(EngineError::Other(format!("{other} parameters are not available yet."))),
                    None => s.echo("Invalid option keyword."),
                }
            }
            PStage::Start | PStage::Location => match (&i, self.options(&i)) {
                (Input::Point(p), _) => {
                    self.start = *p;
                    self.stage = if self.linear || self.xy {
                        PStage::End
                    } else if self.visibility || self.lookup {
                        PStage::VisibilityGrips
                    } else {
                        PStage::PointLabel
                    };
                }
                (_, Some("Label")) => {
                    self.stage = PStage::Label(if self.linear {
                        "distance"
                    } else if self.lookup {
                        "lookup"
                    } else if self.visibility {
                        "visibility"
                    } else {
                        "position"
                    })
                }
                (_, Some("Name")) if self.lookup => self.stage = PStage::Name,
                (_, Some("Description")) if self.lookup => self.stage = PStage::Description,
                (_, Some("Palette")) if self.lookup => self.stage = PStage::Palette,
                (_, Some(other)) => return not_yet(s, other),
                _ => {}
            },
            PStage::End => {
                if let Input::Point(p) = i {
                    if self.xy && ((p.x - self.start.x).abs() <= 1e-9 || (p.y - self.start.y).abs() <= 1e-9) {
                        s.echo("The corners must differ in X and in Y.");
                    } else if (p - self.start).len() <= 1e-9 {
                        s.echo("The endpoint must differ from the start point.");
                    } else {
                        self.end = p;
                        self.stage = if self.xy { PStage::XyX } else { PStage::LinearLabel };
                    }
                }
            }
            PStage::XyX | PStage::XyY | PStage::XyGrips | PStage::AlignBase | PStage::AlignDir | PStage::BaseAt => return self.turn_input(s, i),
            PStage::LinearLabel | PStage::PointLabel => {
                if let Input::Point(p) = i {
                    self.label_at = p;
                    self.stage = if self.stage == PStage::LinearLabel { PStage::LinearGrips } else { PStage::PointGrips };
                }
            }
            PStage::LinearGrips | PStage::PointGrips | PStage::VisibilityGrips => {
                let most = if self.stage == PStage::LinearGrips { 2 } else { 1 };
                let grips = match &i {
                    Input::Enter => Some(most),
                    _ => text_of(&i).and_then(|t| t.trim().parse::<u8>().ok()).filter(|g| *g <= most),
                };
                match grips {
                    Some(g) => return self.make(s, g),
                    None => s.echo(format!("Enter 0 to {most}.")),
                }
            }
            PStage::RotBase
            | PStage::FlipBase
            | PStage::RotRadius
            | PStage::RotAngle
            | PStage::RotBaseAngle
            | PStage::FlipEnd
            | PStage::FlipLabel
            | PStage::RotGrips
            | PStage::FlipGrips => return self.turn_input(s, i),
            PStage::Label(_) => {
                match &i {
                    Input::Text(t) | Input::Keyword(t) if !t.trim().is_empty() => self.label = Some(t.trim().to_string()),
                    _ => {}
                }
                self.stage = if self.rotation {
                    PStage::RotBase
                } else if self.flip {
                    PStage::FlipBase
                } else if self.linear || self.xy {
                    PStage::Start
                } else {
                    PStage::Location
                };
            }
            PStage::Name => {
                match &i {
                    Input::Text(t) | Input::Keyword(t) if !t.trim().is_empty() => self.name = Some(t.trim().to_string()),
                    _ => {}
                }
                self.stage = PStage::Location;
            }
            PStage::Description => {
                if let Some(t) = text_of(&i) {
                    self.description = t.trim().to_string();
                }
                self.stage = PStage::Location;
            }
            PStage::Palette => {
                match (&i, text_of(&i).and_then(|t| keyword(t, &[("Yes", "Y"), ("No", "N")]))) {
                    (Input::Enter, _) => {}
                    (_, Some(k)) => self.hidden = k == "No",
                    _ => {
                        s.echo("Invalid option keyword.");
                        return Ok(Step::Continue);
                    }
                }
                self.stage = PStage::Location;
            }
        }
        Ok(Step::Continue)
    }
    /// What the parameter will look like where the cursor puts it, as AutoCAD shows it while it
    /// is placed: a linear or polar parameter's dimension and label, a point's marker and label,
    /// a rotation's circle and radius, a flip's reflection line, an XY box, an alignment line.
    fn preview(&self, s: &Session, cursor: Vec2) -> Vec<EntityKind> {
        use crate::cmd::helpers::{circle, line};
        let h = (s.pixel_size() * 12.0).max(1e-9);
        let label = |prefix: &str| self.label.clone().unwrap_or_else(|| next_name(s, prefix, true));
        let text = |at: Vec2, value: String| {
            EntityKind::Text(cadcraft_doc::Text {
                insert: at.to3(0.0),
                align_pt: None,
                height: h,
                value,
                rotation: 0.0,
                width_factor: 1.0,
                oblique: 0.0,
                style: "Standard".into(),
                halign: Default::default(),
                valign: Default::default(),
                backwards: false,
                upside_down: false,
            })
        };
        // A dimension from `a` to `b`, its line `off` to the left, the label in the middle.
        let dimension = |a: Vec2, b: Vec2, off: f64, name: String| {
            let d = b - a;
            if d.len() <= 1e-12 {
                return Vec::new();
            }
            let n = Vec2::new(-d.y, d.x).normalized() * off;
            let (da, db) = (a + n, b + n);
            // The label along the dimension line, kept upright (as AutoCAD draws it).
            let mut angle = d.y.atan2(d.x);
            if angle > std::f64::consts::FRAC_PI_2 + 1e-9 || angle <= -std::f64::consts::FRAC_PI_2 + 1e-9 {
                angle += std::f64::consts::PI;
            }
            let up = Vec2::new(-angle.sin(), angle.cos());
            let mid = (da + db) * 0.5 + up * (h * 0.25);
            let label = EntityKind::Text(cadcraft_doc::Text {
                insert: mid.to3(0.0),
                align_pt: Some(mid.to3(0.0)),
                height: h,
                value: name,
                rotation: angle,
                width_factor: 1.0,
                oblique: 0.0,
                style: "Standard".into(),
                halign: cadcraft_doc::HAlign::Center,
                valign: cadcraft_doc::VAlign::Bottom,
                backwards: false,
                upside_down: false,
            });
            vec![line(a, da), line(b, db), line(da, db), label]
        };
        let marker = |at: Vec2| {
            let r = h * 0.4;
            vec![line(at + Vec2::new(-r, -r), at + Vec2::new(r, r)), line(at + Vec2::new(-r, r), at + Vec2::new(r, -r))]
        };
        match self.stage {
            PStage::End if self.xy => self.xy_preview(cursor, h * 2.0, h * 2.0, [label("X Distance"), label("Y Distance")], h, &text),
            PStage::XyX => {
                let x = self.xy_offsets(cursor).0;
                self.xy_preview(self.end, x, self.y_offset.unwrap_or(h * 2.0), [label("X Distance"), label("Y Distance")], h, &text)
            }
            PStage::XyY => {
                let y = self.xy_offsets(cursor).1;
                self.xy_preview(self.end, self.x_offset.unwrap_or(h * 2.0), y, [label("X Distance"), label("Y Distance")], h, &text)
            }
            PStage::End => dimension(self.start, cursor, h * 2.0, label("Distance")),
            PStage::LinearLabel => dimension(self.start, self.end, offset_of(self.start, self.end, cursor), label("Distance")),
            PStage::PointLabel => {
                let mut v = marker(self.start);
                v.extend([line(self.start, cursor), text(cursor, label("Position"))]);
                v
            }
            PStage::Location | PStage::Start => {
                let name = if self.visibility {
                    label("Visibility")
                } else if self.lookup {
                    label("Lookup")
                } else if self.linear || self.xy {
                    return marker(cursor);
                } else {
                    label("Position")
                };
                let mut v = marker(cursor);
                v.push(text(cursor + Vec2::new(h, 0.0), name));
                v
            }
            PStage::RotBase | PStage::FlipBase | PStage::AlignBase | PStage::BaseAt => marker(cursor),
            PStage::RotRadius => vec![circle(self.start, (cursor - self.start).len()), line(self.start, cursor), text(self.start, label("Angle"))],
            PStage::RotAngle | PStage::RotBaseAngle => {
                let r = (self.end - self.start).len();
                let dir = (cursor - self.start).normalized();
                vec![circle(self.start, r), line(self.start, self.start + dir * r), text(self.start, label("Angle"))]
            }
            // The reflection line dashed, as AutoCAD draws it, then its label.
            PStage::FlipEnd => {
                let mut v: Vec<EntityKind> = dashes(self.start, cursor, h * 0.6, h * 0.4).into_iter().map(|(a, b)| line(a, b)).collect();
                v.push(text((self.start + cursor) * 0.5, label("Flip state")));
                v
            }
            PStage::FlipLabel => {
                let mut v: Vec<EntityKind> = dashes(self.start, self.end, h * 0.6, h * 0.4).into_iter().map(|(a, b)| line(a, b)).collect();
                v.push(text(cursor, label("Flip state")));
                v
            }
            PStage::AlignDir => vec![line(self.start, cursor), text(self.start, "Alignment".into())],
            _ => Vec::new(),
        }
    }
}

impl BparameterM {
    /// Input at a rotation, flip, XY, alignment or base point parameter's own prompts.
    fn turn_input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        match self.stage {
            PStage::RotBase | PStage::FlipBase => match &i {
                Input::Point(p) => {
                    self.start = *p;
                    self.stage = if self.rotation { PStage::RotRadius } else { PStage::FlipEnd };
                }
                _ => match text_of(&i).and_then(|t| keyword(t, &[("Name", "N"), ("Label", "L"), ("Description", "D"), ("Palette", "P")])) {
                    Some("Label") => self.stage = PStage::Label(if self.rotation { "angle" } else { "flip" }),
                    Some(other) => return not_yet(s, other),
                    None => {}
                },
            },
            PStage::RotRadius => {
                let r = match &i {
                    Input::Point(p) => Some((*p - self.start).len()),
                    _ => text_of(&i).and_then(|t| number(t.trim())),
                };
                match r.filter(|r| r.is_finite() && *r > 1e-9) {
                    Some(r) => {
                        // Along the base angle until the default angle is given.
                        self.end = self.start + Vec2::new(r, 0.0);
                        self.stage = PStage::RotAngle;
                    }
                    None => s.echo("The radius must be greater than zero."),
                }
            }
            PStage::RotAngle | PStage::RotBaseAngle => {
                let angle = match &i {
                    Input::Point(p) if (*p - self.start).len() > 1e-9 => Some((p.y - self.start.y).atan2(p.x - self.start.x)),
                    Input::Enter => Some(if self.stage == PStage::RotAngle { self.base_angle } else { 0.0 }),
                    _ => {
                        if self.stage == PStage::RotAngle && text_of(&i).and_then(|t| keyword(t, &[("Base angle", "B")])).is_some() {
                            self.stage = PStage::RotBaseAngle;
                            return Ok(Step::Continue);
                        }
                        text_of(&i).and_then(|t| number(t.trim())).filter(|a| a.is_finite()).map(f64::to_radians)
                    }
                };
                let Some(angle) = angle else {
                    s.echo("Requires a point or an angle.");
                    return Ok(Step::Continue);
                };
                let r = (self.end - self.start).len();
                if self.stage == PStage::RotBaseAngle {
                    self.base_angle = angle;
                    self.stage = PStage::RotAngle;
                } else {
                    self.end = self.start + Vec2::new(angle.cos() * r, angle.sin() * r);
                    self.stage = PStage::RotGrips;
                }
            }
            PStage::FlipEnd => {
                if let Input::Point(p) = i {
                    if (p - self.start).len() <= 1e-9 {
                        s.echo("The endpoint must differ from the base point.");
                    } else {
                        self.end = p;
                        self.stage = PStage::FlipLabel;
                    }
                }
            }
            PStage::FlipLabel => {
                if let Input::Point(p) = i {
                    self.label_at = p;
                    self.stage = PStage::FlipGrips;
                }
            }
            PStage::RotGrips | PStage::FlipGrips => {
                let grips = match &i {
                    Input::Enter => Some(1),
                    _ => text_of(&i).and_then(|t| t.trim().parse::<u8>().ok()).filter(|g| *g <= 1),
                };
                match grips {
                    Some(g) => return self.make(s, g),
                    None => s.echo("Enter 0 to 1."),
                }
            }
            // Each dimension where it is clicked (Enter: the default), as a linear one is placed.
            PStage::XyX => {
                match &i {
                    Input::Point(p) => self.x_offset = Some(self.xy_offsets(*p).0),
                    Input::Enter => {}
                    _ => return Ok(Step::Continue),
                }
                self.stage = PStage::XyY;
            }
            PStage::XyY => {
                match &i {
                    Input::Point(p) => self.y_offset = Some(self.xy_offsets(*p).1),
                    Input::Enter => {}
                    _ => return Ok(Step::Continue),
                }
                self.stage = PStage::XyGrips;
            }
            PStage::XyGrips => {
                let grips = match &i {
                    Input::Enter => Some(1),
                    _ => text_of(&i).and_then(|t| t.trim().parse::<u8>().ok()).filter(|g| [0, 1, 2, 4].contains(g)),
                };
                match grips {
                    Some(g) => return self.make(s, g),
                    None => s.echo("Enter 0, 1, 2 or 4."),
                }
            }
            PStage::AlignBase => {
                if let Input::Point(p) = i {
                    self.start = p;
                    self.stage = PStage::AlignDir;
                    s.echo(if self.tangent { "Alignment type = Tangent" } else { "Alignment type = Perpendicular" });
                }
            }
            PStage::AlignDir => match &i {
                Input::Point(p) if (*p - self.start).len() > 1e-9 => {
                    self.end = *p;
                    return self.make(s, 1);
                }
                _ => {
                    if text_of(&i).and_then(|t| keyword(t, &[("Type", "T"), ("Perpendicular", "P"), ("Tangent", "T")])).is_some() {
                        self.tangent = !self.tangent;
                        s.echo(if self.tangent { "Alignment type = Tangent" } else { "Alignment type = Perpendicular" });
                    }
                }
            },
            PStage::BaseAt => {
                if let Input::Point(p) = i {
                    self.start = p;
                    return self.make(s, 0);
                }
            }
            _ => {}
        }
        Ok(Step::Continue)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum AStage {
    #[default]
    Parameter,
    Type,
    Point,
    Corner,
    Opposite,
    Polygon,
    Objects,
    /// An array's distances between columns, then rows (XY).
    Column,
    Row,
    /// A polar stretch's objects that only turn.
    RotateOnly,
    Location,
}

/// BACTION's prompts, as AutoCAD asks them on the command line.
#[derive(Default)]
struct BactionM {
    stage: AStage,
    param: Option<Followed>,
    kind: &'static str,
    point: ParamPoint,
    frame: Vec<Vec2>,
    select: SelectPhase,
    picked: Vec<Handle>,
    opts: ActionOpts,
}

impl BactionM {
    /// After the parameter (and its action type): what the action asks next.
    fn after_type(&mut self) {
        let two = self.param.as_ref().is_some_and(|p| p.two_points().is_some());
        self.stage = match (two, self.kind) {
            (true, "move" | "stretch" | "polarstretch") => AStage::Point,
            (_, "stretch") => AStage::Corner,
            _ => AStage::Objects,
        };
    }
    /// The parameter's point nearest `p` (an XY parameter's four corners), with where it is.
    fn nearest_point(&self, p: Vec2) -> Option<(ParamPoint, Vec2)> {
        let (base, end) = self.param.as_ref().and_then(Followed::two_points)?;
        let mut points = vec![(ParamPoint::Base, base), (ParamPoint::End, end)];
        if matches!(self.param, Some(Followed::Xy { .. })) {
            points.push((ParamPoint::BaseXEndY, Vec2::new(base.x, end.y)));
            points.push((ParamPoint::EndXBaseY, Vec2::new(end.x, base.y)));
        }
        points.into_iter().min_by(|a, b| (a.1 - p).len().total_cmp(&(b.1 - p).len()))
    }
    /// The parameter point the action follows, once chosen (the X the editor marks it with).
    fn chosen_point(&self) -> Option<Vec2> {
        let chosen = !matches!(self.stage, AStage::Parameter | AStage::Type | AStage::Point);
        let param = self.param.as_ref().filter(|p| chosen && p.two_points().is_some())?;
        matches!(self.kind, "move" | "stretch" | "polarstretch").then(|| shown_point(param, self.point))
    }
    /// The stretch frame so far, closed to `cursor` while it is being picked.
    fn frame_so_far(&self, cursor: Vec2) -> Vec<Vec2> {
        match (self.stage, self.frame.first()) {
            (AStage::Opposite, Some(c)) => vec![*c, Vec2::new(cursor.x, c.y), cursor, Vec2::new(c.x, cursor.y)],
            (AStage::Polygon, Some(_)) => {
                let mut pts = self.frame.clone();
                pts.push(cursor);
                pts
            }
            // A rectangle is kept as its two corners; a polygon as its vertices.
            (AStage::Objects | AStage::RotateOnly | AStage::Location | AStage::Column | AStage::Row, _) => match self.frame.as_slice() {
                [a, b] => vec![*a, Vec2::new(b.x, a.y), *b, Vec2::new(a.x, b.y)],
                more if more.len() > 2 => more.to_vec(),
                _ => Vec::new(),
            },
            _ => Vec::new(),
        }
    }
    fn after_point(&mut self) {
        self.stage = if matches!(self.kind, "stretch" | "polarstretch") { AStage::Corner } else { AStage::Objects };
    }
    /// The action types the chosen parameter offers: (keyword, shortcut, kind).
    fn types(&self) -> &'static [(&'static str, &'static str, &'static str)] {
        match self.param {
            Some(Followed::Point { .. }) => &[("Move", "M", "move"), ("sTretch", "T", "stretch")],
            Some(Followed::Rotation { .. }) => &[("Rotate", "R", "rotate")],
            Some(Followed::Flip { .. }) => &[("Flip", "F", "flip")],
            Some(Followed::Polar { .. }) => &[
                ("Array", "A", "array"),
                ("Move", "M", "move"),
                ("Scale", "S", "scale"),
                ("sTretch", "T", "stretch"),
                ("Polar stretch", "P", "polarstretch"),
            ],
            _ => &[("Array", "A", "array"), ("Move", "M", "move"), ("Scale", "S", "scale"), ("sTretch", "T", "stretch")],
        }
    }
}

impl Interactive for BactionM {
    fn name(&self) -> &'static str {
        "BACTION"
    }
    fn prompt(&self, _s: &Session) -> Prompt {
        match self.stage {
            AStage::Parameter => Prompt::new("Select parameter", Accept::POINT),
            AStage::Type => {
                let kws: Vec<&str> = self.types().iter().map(|t| t.0).collect();
                let p = Prompt::new("Select action type", KW).kw(&kws);
                if kws.len() == 1 { p.default(kws[0]) } else { p }
            }
            AStage::Point if matches!(self.param, Some(Followed::Xy { .. })) => {
                Prompt::new("Specify parameter point to associate with action or enter", Accept::POINT)
                    .kw(&["sTart point", "Second point", "Xcorner", "Ycorner"])
                    .default("Second")
            }
            AStage::Point => Prompt::new("Specify parameter point to associate with action or enter", Accept::POINT)
                .kw(&["sTart point", "Second point"])
                .default("Second"),
            AStage::Column => Prompt::new("Enter the distance between columns (|||)", Accept::POINT_OR_NUMBER),
            AStage::Row => Prompt::new("Enter the distance between rows (---)", Accept::POINT_OR_NUMBER),
            AStage::RotateOnly => self.select.prompt(),
            AStage::Corner => Prompt::new("Specify first corner of stretch frame", Accept::POINT).kw(&["CPolygon"]),
            AStage::Opposite => match self.frame.first() {
                Some(c) => Prompt::new("Specify opposite corner", Accept::POINT).corner(*c),
                None => Prompt::new("Specify opposite corner", Accept::POINT),
            },
            AStage::Polygon => {
                Prompt::new(if self.frame.is_empty() { "Specify first polygon point" } else { "Specify endpoint of line" }, Accept::POINT)
                    .kw(if self.frame.is_empty() { &[] } else { &["Undo"] })
                    .base_opt(self.frame.last().copied())
            }
            AStage::Objects => self.select.prompt(),
            AStage::Location if matches!(self.kind, "lookup" | "rotate" | "flip" | "scale" | "array") => {
                Prompt::new("Specify action location", Accept::POINT)
            }
            AStage::Location => Prompt::new("Specify action location", Accept::POINT).kw(&["Multiplier", "Offset"]),
        }
    }
    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        if matches!(i, Input::Cancel) {
            return Ok(Step::Cancel);
        }
        match self.stage {
            AStage::Parameter => {
                let (block, base) = editing(s)?;
                let found = match &i {
                    Input::Point(p) => {
                        let reach = (s.pixel_size() * s.settings.pickbox.max(1.0) * 3.0).max(1e-9);
                        let near = |f: &Followed| f.distance(*p);
                        let list = followable(s.doc()?, &block, base);
                        list.into_iter().map(|f| (near(&f), f)).filter(|(d, _)| *d <= reach).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, f)| f)
                    }
                    Input::Text(t) | Input::Keyword(t) => parameter_named(s.doc()?, &block, base, &Value::String(t.clone())).ok(),
                    Input::Enter => return Ok(Step::Done),
                    _ => return Ok(Step::Continue),
                };
                match found {
                    // A lookup parameter's action is its table, asked for no type or objects.
                    Some(Followed::Lookup { node, .. }) if has_table(s.doc()?, &block, node) => {
                        s.echo("Lookup parameter already associated with a lookup table.");
                    }
                    Some(f @ Followed::Lookup { .. }) => {
                        self.param = Some(f);
                        self.kind = "lookup";
                        self.stage = AStage::Location;
                    }
                    Some(f) => {
                        self.param = Some(f);
                        self.stage = AStage::Type;
                    }
                    None => s.echo("No parameter there."),
                }
            }
            AStage::Type => {
                // A parameter with one action type (rotation, flip): Enter takes it.
                let types = self.types();
                let t = match (&i, types) {
                    (Input::Enter, [only]) => only.0,
                    _ => match text_of(&i) {
                        Some(t) => t,
                        None => return Ok(Step::Continue),
                    },
                };
                let opts: Vec<(&str, &str)> = types.iter().map(|(k, short, _)| (*k, *short)).collect();
                match keyword(t, &opts).and_then(|k| types.iter().find(|ty| ty.0 == k)) {
                    Some((_, _, kind)) => self.kind = kind,
                    None => {
                        s.echo("Invalid option keyword.");
                        return Ok(Step::Continue);
                    }
                }
                self.after_type();
            }
            AStage::Point => {
                let xy = matches!(self.param, Some(Followed::Xy { .. }));
                match (&i, self.param.as_ref().and_then(Followed::two_points)) {
                    (Input::Enter, _) => self.point = ParamPoint::End,
                    (Input::Point(p), Some(_)) => {
                        self.point = self.nearest_point(*p).map_or(ParamPoint::End, |q| q.0);
                    }
                    _ => match text_of(&i).and_then(|t| {
                        keyword(
                            t,
                            &[
                                ("sTart point", "T"),
                                ("Second point", "S"),
                                ("Start", "Start"),
                                ("Second", "Second"),
                                ("Xcorner", "X"),
                                ("Ycorner", "Y"),
                            ],
                        )
                    }) {
                        Some("sTart point" | "Start") => self.point = ParamPoint::Base,
                        Some("Xcorner") if xy => self.point = ParamPoint::EndXBaseY,
                        Some("Ycorner") if xy => self.point = ParamPoint::BaseXEndY,
                        Some("Xcorner" | "Ycorner") => return Ok(Step::Continue),
                        Some(_) => self.point = ParamPoint::End,
                        None => return Ok(Step::Continue),
                    },
                }
                self.after_point();
            }
            AStage::Corner => match &i {
                Input::Point(p) => {
                    self.frame = vec![*p];
                    self.stage = AStage::Opposite;
                }
                _ => {
                    if text_of(&i).and_then(|t| keyword(t, &[("CPolygon", "CP")])).is_some() {
                        self.frame.clear();
                        self.stage = AStage::Polygon;
                    }
                }
            },
            AStage::Opposite => {
                if let Input::Point(p) = i {
                    self.frame.push(p);
                    s.echo("Specify objects to stretch");
                    self.stage = AStage::Objects;
                }
            }
            AStage::Polygon => match &i {
                Input::Point(p) if self.frame.len() < cadcraft_doc::dynblock::MAX_ACTION_ITEMS => self.frame.push(*p),
                Input::Enter if self.frame.len() >= 3 => {
                    s.echo("Specify objects to stretch");
                    self.stage = AStage::Objects;
                }
                Input::Enter => s.echo("A polygon needs three or more points."),
                _ => {
                    if text_of(&i).and_then(|t| keyword(t, &[("Undo", "U")])).is_some() {
                        self.frame.pop();
                    }
                }
            },
            AStage::Objects => match self.select.feed(s, &i)? {
                SelOutcome::More => {}
                SelOutcome::Empty => return Ok(Step::Done),
                SelOutcome::Done(hs) => {
                    self.picked = hs;
                    self.stage = match self.kind {
                        "array" => AStage::Column,
                        "polarstretch" => {
                            self.select = SelectPhase::default();
                            s.echo("Specify objects to rotate only");
                            AStage::RotateOnly
                        }
                        _ => AStage::Location,
                    };
                }
            },
            AStage::RotateOnly => match self.select.feed(s, &i)? {
                SelOutcome::More => {}
                SelOutcome::Empty => self.stage = AStage::Location,
                SelOutcome::Done(hs) => {
                    self.opts.rotate_only = hs;
                    self.stage = AStage::Location;
                }
            },
            AStage::Column | AStage::Row => {
                // A number, or a point: its distance from the parameter's base point.
                let base = self.param.as_ref().and_then(Followed::two_points).map_or(Vec2::ZERO, |(b, _)| b);
                let v = match &i {
                    Input::Point(p) => Some((*p - base).len()),
                    _ => text_of(&i).and_then(|t| number(t.trim())),
                };
                match v.filter(|v| v.is_finite() && *v > 0.0) {
                    Some(v) if self.stage == AStage::Column => {
                        self.opts.column = v;
                        self.stage = if matches!(self.param, Some(Followed::Xy { .. })) { AStage::Row } else { AStage::Location };
                    }
                    Some(v) => {
                        self.opts.row = v;
                        self.stage = AStage::Location;
                    }
                    None => s.echo("Requires a distance greater than zero."),
                }
            }
            AStage::Location => match &i {
                // Enter places it on its own, as AutoCAD's action bar does: just below the
                // parameter's point it follows, clear of its grip.
                Input::Point(_) | Input::Enter => {
                    let Some(param) = self.param.clone() else { return Ok(Step::Done) };
                    let at = match &i {
                        Input::Point(p) => *p,
                        _ => shown_point(&param, self.point) + Vec2::new(0.0, -s.pixel_size() * 28.0),
                    };
                    let frame = matches!(self.kind, "stretch" | "polarstretch").then(|| self.frame.clone());
                    return add(s, &param, self.kind, self.point, &self.picked, frame, Some(at), &self.opts).map(|_| Step::Done);
                }
                _ => {
                    if let Some(k) = text_of(&i).and_then(|t| keyword(t, &[("Multiplier", "M"), ("Offset", "O")])) {
                        return not_yet(s, k);
                    }
                }
            },
        }
        Ok(Step::Continue)
    }
    /// As AutoCAD draws them while a stretch or move is set up: a red X on the parameter point
    /// the action follows (on the nearest one while it is being chosen) and the stretch frame as a
    /// blue dashed outline (to the cursor while it is being picked).
    fn preview_objects(&self, s: &Session, cursor: Vec2) -> Vec<cadcraft_doc::Entity> {
        let px = s.pixel_size();
        let mut out = Vec::new();
        let x_at = match self.stage {
            AStage::Point => self.nearest_point(cursor).map(|q| q.1),
            _ => self.chosen_point(),
        };
        if let Some(c) = x_at {
            let r = px * 7.0;
            for (a, b) in [(Vec2::new(-r, -r), Vec2::new(r, r)), (Vec2::new(-r, r), Vec2::new(r, -r))] {
                out.push(colored(crate::cmd::helpers::line(c + a, c + b), ACTION_POINT_RED));
            }
        }
        out.extend(dashed_outline(s, &self.frame_so_far(cursor)));
        out
    }
}
