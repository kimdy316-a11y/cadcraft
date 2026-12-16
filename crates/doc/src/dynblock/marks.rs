//! What the Block Editor shows of a dynamic block's parameters and actions: each one's
//! geometry and label, in block coordinates, for the editor to draw.

use cadcraft_geom::{Vec2, Vec3};
use serde::Serialize;

use super::{Cursor, ParameterKind, dynamic_block, section, sections};
use crate::Drawing;

/// One parameter or action as the Block Editor draws it.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Mark {
    /// A linear parameter: a dimension from `base` to `end`, its line `offset` to the left of
    /// base → end, its label in the middle; arrows at the ends that have grips.
    Linear { node: i32, base: Vec3, end: Vec3, offset: f64, label: String, base_grip: bool, end_grip: bool },
    /// A point parameter: a marker at `at` and its label at `label_at`.
    Point { node: i32, at: Vec3, label_at: Vec3, label: String, grip: bool },
    /// A visibility or lookup parameter: a list grip (a triangle pointing down) at `at` when it
    /// has one, its label beside it.
    List { node: i32, at: Vec3, label: String, grip: bool },
    /// A rotation parameter: about `base`, its radius out to `end` (the default angle), with a
    /// grip at `end` when it has one. Its angle is measured from the line out to `base_angle`
    /// and shown as an angular dimension whose arc is `offset` out from the radius (AutoCAD's
    /// 1011 and 140), its label on the arc.
    Rotation { node: i32, base: Vec3, end: Vec3, base_angle: Vec3, offset: f64, label: String, grip: bool },
    /// A flip parameter: its reflection line from `base` to `end`, its label at `label_at`, with
    /// a grip at `base` when it has one.
    Flip { node: i32, base: Vec3, end: Vec3, label_at: Vec3, label: String, grip: bool },
    /// A polar parameter: drawn as a linear one is (a dimension from `base` to `end`, `offset`
    /// to its left), its distance label in the middle.
    Polar { node: i32, base: Vec3, end: Vec3, offset: f64, label: String, angle_label: String, base_grip: bool, end_grip: bool },
    /// An XY parameter: the box from `base` to `end`, drawn as two dimensions out from it, the
    /// horizontal one `x_offset` beyond the base's side and the vertical one `y_offset` beyond
    /// the end's; their labels, and which of its grips it has (base, end, base-X/end-Y,
    /// end-X/base-Y).
    Xy { node: i32, base: Vec3, end: Vec3, x_offset: f64, y_offset: f64, x_label: String, y_label: String, grips: [bool; 4] },
    /// An alignment parameter: the line it aligns along, from `base` to `end`, with its grip at
    /// the base when it has one (no label, as in AutoCAD).
    Alignment { node: i32, base: Vec3, end: Vec3, grip: bool },
    /// A base point parameter: a circle with a cross at `at` (no label, as in AutoCAD).
    BasePoint { node: i32, at: Vec3 },
    /// Another parameter: its name at `at`.
    Parameter { node: i32, at: Vec3, label: String },
    /// An action: its icon at `at` (as AutoCAD's action bar shows it), its name for a tooltip;
    /// `kind` says which icon: move, stretch, polarstretch, scale, rotate, flip, array, lookup, or
    /// other.
    /// `parameter`: the parameter it follows (its action bar's), if any.
    Action { node: i32, at: Vec3, name: String, kind: &'static str, parameter: Option<i32> },
}

impl Mark {
    /// The graph id of the parameter this marks (`None` for an action).
    pub fn parameter_node(&self) -> Option<i32> {
        match self {
            Mark::Linear { node, .. }
            | Mark::Point { node, .. }
            | Mark::List { node, .. }
            | Mark::Rotation { node, .. }
            | Mark::Polar { node, .. }
            | Mark::Xy { node, .. }
            | Mark::Flip { node, .. }
            | Mark::Alignment { node, .. }
            | Mark::BasePoint { node, .. }
            | Mark::Parameter { node, .. } => Some(*node),
            Mark::Action { .. } => None,
        }
    }
}

/// Block `name`'s parameters and actions as the Block Editor draws them (empty when it has none).
pub fn marks(d: &Drawing, name: &str) -> Vec<Mark> {
    let Some(m) = dynamic_block(d, name) else { return Vec::new() };
    let mut out = Vec::new();
    // With a base point parameter, AutoCAD moves the block's objects so that the base point is
    // the block's origin, and the parameters' points with them; but the base point parameter's
    // own point, the labels' points and the actions' places stay where they were authored. So
    // those are taken back by the base point's: R_BASE's rectangle from (0, 0) to (444.7, 444.4),
    // its Position1 at (444.7, 0), but its base point at (6813.0, 1838.9), Position1's label at
    // (7257.7, 1709.1) and its Move action at (7272.0, 1824.6). Blocks written here keep all of
    // them where they were authored; a point parameter's label tells which (it sits by its point).
    let authored = m
        .parameters
        .iter()
        .find_map(|p| match &p.kind {
            ParameterKind::BasePoint { at } => Some(*at),
            _ => None,
        })
        .filter(|b| {
            m.parameters.iter().any(|p| match &p.kind {
                ParameterKind::Point { at, .. } => {
                    let tags = d.foreign.objects.iter().find(|o| o.handle == p.handle).map(|o| o.tags.as_slice()).unwrap_or_default();
                    let label = Cursor::new(section(&sections(tags), "AcDbBlockPointParameter")).point(1011);
                    (label - *b - *at).len() < (label - *at).len()
                }
                _ => false,
            })
        })
        .unwrap_or_default();
    for p in &m.parameters {
        let tags = d.foreign.objects.iter().find(|o| o.handle == p.handle).map(|o| o.tags.as_slice()).unwrap_or_default();
        let secs = sections(tags);
        let label = p.kind.label().unwrap_or(&p.element).to_string();
        let grip = |i: usize| p.grips.get(i).is_some_and(|g| *g != 0);
        out.push(match &p.kind {
            ParameterKind::Linear { base, end, .. } => {
                // The label's offset (140) after its name and description (305, 306).
                let mut c = Cursor::new(section(&secs, "AcDbBlockLinearParameter"));
                c.next(306);
                Mark::Linear { node: p.node, base: *base, end: *end, offset: c.real(140), label, base_grip: grip(0), end_grip: grip(1) }
            }
            ParameterKind::Point { at, .. } => {
                let label_at = Cursor::new(section(&secs, "AcDbBlockPointParameter")).point(1011) - authored;
                Mark::Point { node: p.node, at: *at, label_at, label, grip: grip(0) }
            }
            ParameterKind::Rotation { base, end, .. } => {
                // The base angle's point (1011) and the label's offset (140) after its name and
                // description (305, 306).
                let mut c = Cursor::new(section(&secs, "AcDbBlockRotationParameter"));
                c.next(306);
                let base_angle = c.point(1011);
                let offset = c.real(140);
                // Without a base angle point, the angle is measured from the X axis.
                let r = (*end - *base).len();
                let base_angle = if (base_angle - *base).len() > 1e-9 { base_angle } else { *base + Vec3::new(r, 0.0, 0.0) };
                Mark::Rotation { node: p.node, base: *base, end: *end, base_angle, offset, label, grip: grip(0) }
            }
            ParameterKind::Flip { base, end, .. } => {
                let label_at = Cursor::new(section(&secs, "AcDbBlockFlipParameter")).point(1012) - authored;
                Mark::Flip { node: p.node, base: *base, end: *end, label_at, label, grip: grip(0) }
            }
            ParameterKind::Polar { base, end, .. } => {
                let mut c = Cursor::new(section(&secs, "AcDbBlockPolarParameter"));
                c.next(308);
                let (label, angle_label) = match &p.kind {
                    ParameterKind::Polar { label, angle_label, .. } => (label.clone(), angle_label.clone()),
                    _ => (label, String::new()),
                };
                Mark::Polar { node: p.node, base: *base, end: *end, offset: c.real(140), label, angle_label, base_grip: grip(0), end_grip: grip(1) }
            }
            ParameterKind::Xy { base, end, x_label, y_label, .. } => {
                // The dimensions' offsets (141, 140) after the four names (305 to 308).
                let mut c = Cursor::new(section(&secs, "AcDbBlockXYParameter"));
                c.next(308);
                let y_offset = c.real(141);
                let x_offset = c.real(140);
                Mark::Xy {
                    node: p.node,
                    base: *base,
                    end: *end,
                    x_offset,
                    y_offset,
                    x_label: x_label.clone(),
                    y_label: y_label.clone(),
                    grips: [grip(0), grip(1), grip(2), grip(3)],
                }
            }
            ParameterKind::Alignment { base, end, .. } => Mark::Alignment { node: p.node, base: *base, end: *end, grip: grip(0) },
            ParameterKind::Visibility { at, .. } | ParameterKind::Lookup { at, .. } => Mark::List { node: p.node, at: *at, label, grip: grip(0) },
            ParameterKind::BasePoint { at } => Mark::BasePoint { node: p.node, at: *at - authored },
            ParameterKind::Other { .. } => continue,
        });
    }
    out.extend(m.actions.iter().map(|a| {
        use super::ActionKind as K;
        let kind = match &a.kind {
            K::Move { .. } => "move",
            K::Stretch { .. } => "stretch",
            K::PolarStretch { .. } => "polarstretch",
            K::Scale { .. } => "scale",
            K::Rotate { .. } => "rotate",
            K::Flip => "flip",
            K::Array { .. } => "array",
            K::Lookup { .. } => "lookup",
            K::Other { .. } => "other",
        };
        let parameter = match &a.kind {
            K::Lookup { columns, .. } => columns.first().map(|c| c.node),
            _ => a.connections.first().map(|c| c.0),
        };
        Mark::Action { node: a.node, at: a.at - authored, name: a.name.clone(), kind, parameter }
    }));
    out
}

/// A rotation parameter's angular dimension: `n + 1` points along its arc, about `center` from
/// the base angle's line (out to `base_angle`) to the radius out to `end`, `offset` out from the
/// radius (an arc that would come within a fifth of the radius of the centre is drawn at half
/// the radius instead). Counter-clockwise from the base angle; a zero angle gives the one point.
pub fn rotation_arc(center: Vec2, end: Vec2, base_angle: Vec2, offset: f64, n: usize) -> Vec<Vec2> {
    let r = (end - center).len();
    if r <= 1e-12 || !r.is_finite() {
        return Vec::new();
    }
    let mut radius = r + offset;
    if radius.is_nan() || radius <= r * 0.2 {
        radius = r * 0.5;
    }
    let a0 = (base_angle - center).angle();
    let mut sweep = (end - center).angle() - a0;
    while sweep < 0.0 {
        sweep += std::f64::consts::TAU;
    }
    let n = if sweep < 1e-9 { 0 } else { n.max(1) };
    (0..=n).map(|i| center + Vec2::from_angle(a0 + sweep * i as f64 / n.max(1) as f64) * radius).collect()
}

/// An XY parameter's two dimension lines: the horizontal one `x_offset` out beyond the base's
/// side of the box (from `base` to `end`), the vertical one `y_offset` out beyond the end's side
/// (a negative offset is inward); each from its first point to its second.
pub fn xy_dimensions(base: Vec2, end: Vec2, x_offset: f64, y_offset: f64) -> [(Vec2, Vec2); 2] {
    // Away from the box: below a base under the end, left of an end left of the base, and so on.
    let down = if base.y <= end.y { -1.0 } else { 1.0 };
    let right = if end.x >= base.x { 1.0 } else { -1.0 };
    let hy = base.y + down * x_offset;
    let vx = end.x + right * y_offset;
    [(Vec2::new(base.x, hy), Vec2::new(end.x, hy)), (Vec2::new(vx, base.y), Vec2::new(vx, end.y))]
}
