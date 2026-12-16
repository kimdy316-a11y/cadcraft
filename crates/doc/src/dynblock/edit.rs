//! Editing a dynamic block's parameters and actions in the Block Editor: moving them, dragging
//! one of their points, erasing them. As AutoCAD does it (observed in files it saves):
//!
//! - Moving a parameter moves its points, its grips and its label; moving an action moves only
//!   where it shows (its frame and selection stay).
//! - Erasing a parameter erases its grips, their location components and the actions that follow
//!   it; erasing an action erases only it. The graph keeps every other node's id; node and edge
//!   indices close up and the edges are linked again in their order.

use cadcraft_geom::{Vec2, Vec3};

use super::write::{Graph, dict_entry, finite, real};
use super::{ParameterKind, dynamic_block};
use crate::foreign::ForeignObject;
use crate::{Drawing, Handle, RawTag};

/// A point of a parameter or action that can be dragged on its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ElementPoint {
    /// A linear parameter's start point.
    Base,
    /// A linear parameter's endpoint.
    End,
    /// Where a one-point parameter is (a point, visibility or lookup parameter), or where an
    /// action shows.
    At,
    /// A point parameter's label, or the line of a linear parameter's label (its offset).
    Label,
    /// Point `n` of a stretch or polar stretch action's frame (a rectangle's two corners, a
    /// polygon's vertices). Moving one makes the action again with its new frame (the engine
    /// works out which vertices it then stretches), so [`set_element_point`] refuses it.
    Corner(u8),
}

/// The block's graph object and its graph.
fn graph(d: &Drawing, block: &str) -> Result<Graph, String> {
    let key = ("BLOCK_RECORD".to_string(), block.trim().to_ascii_uppercase());
    let xdict = d.foreign.records.get(&key).and_then(|x| x.xdict).ok_or("The block has no parameters or actions.")?;
    let g = dict_entry(d, xdict, "ACAD_ENHANCEDBLOCK").ok_or("The block has no parameters or actions.")?;
    let o = d.foreign.objects.iter().find(|o| o.handle == g).ok_or("The block's evaluation graph is missing.")?;
    Graph::read(o).ok_or_else(|| "The block's evaluation graph can't be changed.".to_string())
}

fn object_mut(d: &mut Drawing, h: Handle) -> Option<&mut ForeignObject> {
    std::sync::Arc::make_mut(&mut d.foreign).objects.iter_mut().find(|o| o.handle == h)
}

/// The groups of section `marker` (from its `100` marker to the next one) of `tags`.
fn section_range(tags: &[RawTag], marker: &str) -> Option<std::ops::Range<usize>> {
    let start = tags.iter().position(|t| t.code == 100 && t.value.eq_ignore_ascii_case(marker))? + 1;
    let end = tags.iter().skip(start).position(|t| t.code == 100).map_or(tags.len(), |n| start + n);
    Some(start..end)
}

/// The index of the first group `code` in section `marker`.
fn find(tags: &[RawTag], marker: &str, code: i32) -> Option<usize> {
    let r = section_range(tags, marker)?;
    let start = r.start;
    tags.get(r)?.iter().position(|t| t.code == code).map(|i| start + i)
}

/// The point at group `code` (x; y and z follow) in section `marker`.
fn point_at(tags: &[RawTag], marker: &str, code: i32) -> Option<Vec3> {
    let i = find(tags, marker, code)?;
    let v = |k: usize| tags.get(i + k).filter(|t| t.code == code + 10 * k as i32).and_then(|t| t.value.trim().parse::<f64>().ok());
    Some(Vec3::new(v(0)?, v(1)?, v(2).unwrap_or(0.0)))
}

/// Set the point at group `code` in section `marker`; whether it was there.
fn set_point(tags: &mut [RawTag], marker: &str, code: i32, p: Vec3) -> bool {
    let Some(i) = find(tags, marker, code) else { return false };
    for (k, v) in [p.x, p.y, p.z].into_iter().enumerate() {
        let c = code + 10 * k as i32;
        if let Some(t) = tags.get_mut(i + k).filter(|t| t.code == c) {
            *t = real(c, v);
        }
    }
    true
}

/// Set the real at group `code` in section `marker`.
fn set_real(tags: &mut [RawTag], marker: &str, code: i32, v: f64) {
    if let Some(i) = find(tags, marker, code)
        && let Some(t) = tags.get_mut(i)
    {
        *t = real(code, v);
    }
}

/// Element graph id `node` of `block`: its object's kind and handle, and its grips' handles by
/// position (a linear parameter's base grip first; `None` where it has no grip there).
struct Element {
    kind: String,
    handle: Handle,
    param: Option<ParameterKind>,
    grips: Vec<Option<Handle>>,
}

fn element(d: &Drawing, block: &str, node: i32) -> Result<Element, String> {
    let g = graph(d, block)?;
    let n = g.nodes.iter().find(|n| n.id == node).ok_or_else(|| format!("No parameter or action {node} in the block."))?;
    let o = d.foreign.objects.iter().find(|o| o.handle == n.handle).ok_or("The block's parameter is missing.")?;
    let m = dynamic_block(d, block);
    let p = m.as_ref().and_then(|m| m.parameters.iter().find(|p| p.node == node));
    let grips = match (&m, p) {
        (Some(m), Some(p)) => p.grips.iter().map(|id| m.grip_objects.iter().find(|(g, _)| g == id).map(|(_, h)| *h)).collect(),
        _ => Vec::new(),
    };
    Ok(Element { kind: o.kind.clone(), handle: o.handle, param: p.map(|p| p.kind.clone()), grips })
}

fn is_action(kind: &str) -> bool {
    kind.starts_with("BLOCK") && kind.ends_with("ACTION")
}

/// Move a grip object to `at`, and point a linear grip along `dir`.
fn move_grip(d: &mut Drawing, grip: Handle, at: Vec3, dir: Option<Vec3>) {
    if let Some(o) = object_mut(d, grip) {
        set_point(&mut o.tags, "AcDbBlockGrip", 1010, at);
        if let Some(dir) = dir {
            for (code, v) in [(140, dir.x), (141, dir.y), (142, dir.z)] {
                set_real(&mut o.tags, "AcDbBlockLinearGrip", code, v);
            }
        }
    }
}

/// Rename parameter or action `node` of block `block` (any case): its element name, which the
/// Block Editor shows ("Stretch", "Flip1"). A name another element of the block has is refused.
pub fn rename_element(d: &mut Drawing, block: &str, node: i32, name: &str) -> Result<(), String> {
    let name = name.trim();
    if name.is_empty() || name.len() > 255 || name.chars().any(char::is_control) {
        return Err("Invalid name.".into());
    }
    let e = element(d, block, node)?;
    if let Some(m) = super::dynamic_block(d, block) {
        let taken = m.parameters.iter().map(|p| (p.node, p.element.as_str())).chain(m.actions.iter().map(|a| (a.node, a.name.as_str())));
        if let Some((_, n)) = taken.filter(|(n, _)| *n != node).find(|(_, n)| n.eq_ignore_ascii_case(name)) {
            return Err(format!("Another parameter or action is named \"{n}\"."));
        }
    }
    let o = object_mut(d, e.handle).ok_or("No such element.")?;
    let i = find(&o.tags, "AcDbBlockElement", 300).ok_or("No such element.")?;
    if let Some(t) = o.tags.get_mut(i) {
        *t = RawTag { code: 300, value: name.to_string() };
    }
    Ok(())
}

/// Rename parameter `node`'s property name (its label: "Distance1"), as AutoCAD's Rename Label;
/// `which` picks a polar parameter's angle (1) over its distance (0), an XY parameter's vertical
/// distance (1) over its horizontal one (0). A name another property of the block has is refused.
pub fn rename_label(d: &mut Drawing, block: &str, node: i32, which: usize, name: &str) -> Result<(), String> {
    let name = name.trim();
    if name.is_empty() || name.len() > 255 || name.chars().any(char::is_control) {
        return Err("Invalid name.".into());
    }
    let e = element(d, block, node)?;
    let (marker, code) = match (&e.param, which) {
        (Some(ParameterKind::Linear { .. }), _) => ("AcDbBlockLinearParameter", 305),
        (Some(ParameterKind::Point { .. }), _) => ("AcDbBlockPointParameter", 303),
        (Some(ParameterKind::Lookup { .. }), _) => ("AcDbBlockLookupParameter", 303),
        (Some(ParameterKind::Visibility { .. }), _) => ("AcDbBlockVisibilityParameter", 301),
        (Some(ParameterKind::Rotation { .. }), _) => ("AcDbBlockRotationParameter", 305),
        (Some(ParameterKind::Flip { .. }), _) => ("AcDbBlockFlipParameter", 305),
        (Some(ParameterKind::Polar { .. }), 0) => ("AcDbBlockPolarParameter", 305),
        (Some(ParameterKind::Polar { .. }), _) => ("AcDbBlockPolarParameter", 307),
        (Some(ParameterKind::Xy { .. }), 0) => ("AcDbBlockXYParameter", 306),
        (Some(ParameterKind::Xy { .. }), _) => ("AcDbBlockXYParameter", 305),
        _ => return Err("This parameter has no label to rename.".into()),
    };
    if let Some(m) = super::dynamic_block(d, block) {
        let others = m.parameters.iter().filter(|p| p.node != node).flat_map(|p| p.kind.labels().into_iter().map(str::to_string).collect::<Vec<_>>());
        if let Some(n) = others.into_iter().find(|n| n.eq_ignore_ascii_case(name)) {
            return Err(format!("Another parameter's property is named \"{n}\"."));
        }
    }
    let o = object_mut(d, e.handle).ok_or("No such parameter.")?;
    let i = find(&o.tags, marker, code).ok_or("No such parameter.")?;
    if let Some(t) = o.tags.get_mut(i) {
        *t = RawTag { code, value: name.to_string() };
    }
    Ok(())
}

/// Set the value set of parameter `node` (AutoCAD's Value Set in Properties: Dist type None,
/// Increment or List, with its minimum, maximum and increment or its list): a linear parameter's
/// distance, a polar parameter's distance, a rotation parameter's angle (radians). The grips
/// then stop only at the allowed values, as in AutoCAD.
pub fn set_value_set(d: &mut Drawing, block: &str, node: i32, set: &super::ValueSet) -> Result<(), String> {
    if ![set.minimum, set.maximum, set.increment].iter().all(|v| v.is_finite()) || set.list.iter().any(|v| !v.is_finite()) {
        return Err("Invalid value.".into());
    }
    if set.list.len() > 10_000 {
        return Err("Too many values in the list.".into());
    }
    let e = element(d, block, node)?;
    let marker = match &e.param {
        Some(ParameterKind::Linear { .. }) => "AcDbBlockLinearParameter",
        Some(ParameterKind::Polar { .. }) => "AcDbBlockPolarParameter",
        Some(ParameterKind::Rotation { .. }) => "AcDbBlockRotationParameter",
        _ => return Err("This parameter has no value set.".into()),
    };
    let o = object_mut(d, e.handle).ok_or("No such parameter.")?;
    // Its flags (96), minimum, maximum and increment (141–143), the list's count (175) and values
    // (144 each), in that order.
    let i = find(&o.tags, marker, 96).ok_or("The parameter's value set is missing.")?;
    let codes_ok = [141, 142, 143, 175].iter().enumerate().all(|(k, c)| o.tags.get(i + 1 + k).is_some_and(|t| t.code == *c));
    if !codes_ok {
        return Err("The parameter's value set can't be changed.".into());
    }
    let n = o.tags.get(i + 4).and_then(|t| t.value.trim().parse::<usize>().ok()).unwrap_or(0);
    let end = (i + 5 + n).min(o.tags.len());
    let mut new = vec![
        RawTag { code: 96, value: set.flags.to_string() },
        real(141, set.minimum),
        real(142, set.maximum),
        real(143, set.increment),
        RawTag { code: 175, value: set.list.len().to_string() },
    ];
    new.extend(set.list.iter().map(|v| real(144, *v)));
    o.tags.splice(i..end, new);
    Ok(())
}

/// Move parameter or action `node` of block `block` (any case) by `delta`.
pub fn move_element(d: &mut Drawing, block: &str, node: i32, delta: Vec3) -> Result<(), String> {
    if !finite(delta) {
        return Err("Invalid displacement.".into());
    }
    let e = element(d, block, node)?;
    let shifted = |tags: &[RawTag], marker: &str, code: i32| point_at(tags, marker, code).map(|p| p + delta).filter(|p| finite(*p));
    let tags = d.foreign.objects.iter().find(|o| o.handle == e.handle).map(|o| o.tags.clone()).unwrap_or_default();
    match (&e.param, e.kind.as_str()) {
        (_, k) if is_action(k) => {
            set_element_point(d, block, node, ElementPoint::At, shifted(&tags, "AcDbBlockAction", 1010).ok_or("Invalid point.")?)
        }
        (Some(ParameterKind::Linear { base, end, .. }), _) => {
            let (b, n) = (*base + delta, *end + delta);
            if !finite(b) || !finite(n) {
                return Err("Invalid point.".into());
            }
            if let Some(o) = object_mut(d, e.handle) {
                set_point(&mut o.tags, "AcDbBlock2PtParameter", 1010, b);
                set_point(&mut o.tags, "AcDbBlock2PtParameter", 1011, n);
            }
            for (grip, at) in e.grips.iter().zip([b, n]) {
                if let Some(g) = grip {
                    move_grip(d, *g, at, None);
                }
            }
            Ok(())
        }
        (Some(ParameterKind::Point { .. }), _) => {
            let label = shifted(&tags, "AcDbBlockPointParameter", 1011).ok_or("Invalid point.")?;
            set_element_point(d, block, node, ElementPoint::At, shifted(&tags, "AcDbBlock1PtParameter", 1010).ok_or("Invalid point.")?)?;
            set_element_point(d, block, node, ElementPoint::Label, label)
        }
        (Some(ParameterKind::Visibility { .. } | ParameterKind::Lookup { .. }), _) => {
            set_element_point(d, block, node, ElementPoint::At, shifted(&tags, "AcDbBlock1PtParameter", 1010).ok_or("Invalid point.")?)
        }
        _ => Err("This parameter can't be moved yet.".into()),
    }
}

/// Put point `which` of parameter or action `node` of block `block` (any case) at `to` (block
/// coordinates). A linear parameter's grips turn with it; its label stays as far from its line.
pub fn set_element_point(d: &mut Drawing, block: &str, node: i32, which: ElementPoint, to: Vec3) -> Result<(), String> {
    if !finite(to) {
        return Err("Invalid point.".into());
    }
    let e = element(d, block, node)?;
    let none = || format!("That point of the {} can't be moved.", e.kind.to_ascii_lowercase());
    match (&e.param, which) {
        (None, ElementPoint::At) if is_action(&e.kind) => {
            let o = object_mut(d, e.handle).ok_or("The block's action is missing.")?;
            set_point(&mut o.tags, "AcDbBlockAction", 1010, to);
            Ok(())
        }
        (Some(ParameterKind::Linear { base, end, .. }), ElementPoint::Base | ElementPoint::End) => {
            let (b, n) = if which == ElementPoint::Base { (to, *end) } else { (*base, to) };
            let dir = n - b;
            if !finite(dir) || dir.len() <= 1e-9 {
                return Err("The endpoint must differ from the start point.".into());
            }
            if let Some(o) = object_mut(d, e.handle) {
                set_point(&mut o.tags, "AcDbBlock2PtParameter", if which == ElementPoint::Base { 1010 } else { 1011 }, to);
            }
            for (grip, (at, dir)) in e.grips.iter().zip([(b, -dir), (n, dir)]) {
                if let Some(g) = grip {
                    move_grip(d, *g, at, Some(dir));
                }
            }
            Ok(())
        }
        (Some(ParameterKind::Linear { base, end, .. }), ElementPoint::Label) => {
            let (a, b, p) = (base.xy(), end.xy(), to.xy());
            let u = b - a;
            let len = u.len();
            let offset = if len <= 1e-12 { 0.0 } else { (u.x * (p.y - a.y) - u.y * (p.x - a.x)) / len };
            let o = object_mut(d, e.handle).ok_or("The block's parameter is missing.")?;
            set_real(&mut o.tags, "AcDbBlockLinearParameter", 140, offset);
            Ok(())
        }
        (Some(ParameterKind::Point { .. } | ParameterKind::Visibility { .. } | ParameterKind::Lookup { .. }), ElementPoint::At) => {
            if let Some(o) = object_mut(d, e.handle) {
                set_point(&mut o.tags, "AcDbBlock1PtParameter", 1010, to);
            }
            if let Some(Some(g)) = e.grips.first() {
                move_grip(d, *g, to, None);
            }
            Ok(())
        }
        (Some(ParameterKind::Point { .. }), ElementPoint::Label) => {
            let o = object_mut(d, e.handle).ok_or("The block's parameter is missing.")?;
            set_point(&mut o.tags, "AcDbBlockPointParameter", 1011, to);
            Ok(())
        }
        _ => Err(none()),
    }
}

/// Erase parameters and actions `nodes` of block `block` (any case), as AutoCAD erases them: a
/// parameter takes its grips, their location components and its actions along. Returns the
/// graph ids erased (the parameters' and actions'; grips and components aren't listed). All or
/// nothing: refused partway, the drawing is left as it was.
pub fn erase_elements(d: &mut Drawing, block: &str, nodes: &[i32]) -> Result<Vec<i32>, String> {
    super::lookup::all_or_nothing(d, |d| erase_elements_in(d, block, nodes))
}

fn erase_elements_in(d: &mut Drawing, block: &str, nodes: &[i32]) -> Result<Vec<i32>, String> {
    // Lookup tables lose the columns of parameters erased; a lookup parameter's own table goes.
    let params: Vec<i32> =
        dynamic_block(d, block).map(|m| m.parameters.iter().map(|p| p.node).filter(|n| nodes.contains(n)).collect()).unwrap_or_default();
    let tables = super::lookup::drop_columns(d, block, &params)?;
    let nodes: Vec<i32> = nodes.iter().copied().chain(tables.into_iter().filter(|t| !nodes.contains(t))).collect();
    // A lookup parameter whose table goes (and that stays) names no table any more.
    if let Some(m) = dynamic_block(d, block) {
        for a in m.actions.iter().filter(|a| nodes.contains(&a.node)) {
            let super::ActionKind::Lookup { columns, .. } = &a.kind else { continue };
            for c in columns.iter().filter(|c| c.lookup && !nodes.contains(&c.node)) {
                if let Some(p) = m.parameters.iter().find(|p| p.node == c.node) {
                    super::lookup::set_action_of(d, p.handle, 0);
                }
            }
        }
    }
    let mut g = graph(d, block)?;
    let kind_of = |h: Handle| d.foreign.objects.iter().find(|o| o.handle == h).map(|o| o.kind.clone()).unwrap_or_default();
    let index_of = |g: &Graph, id: i32| g.nodes.iter().find(|n| n.id == id).map(|n| n.index);
    let mut gone: Vec<i32> = Vec::new(); // node indices
    let mut erased: Vec<i32> = Vec::new(); // graph ids
    for id in &nodes {
        let Some(i) = index_of(&g, *id) else { return Err(format!("No parameter or action {id} in the block.")) };
        let kind = g.nodes.iter().find(|n| n.index == i).map(|n| kind_of(n.handle)).unwrap_or_default();
        if kind.contains("GRIP") {
            return Err(format!("{id} is a grip; erase its parameter."));
        }
        let take = |i: i32, gone: &mut Vec<i32>| {
            if !gone.contains(&i) {
                gone.push(i);
            }
        };
        take(i, &mut gone);
        if !erased.contains(id) {
            erased.push(*id);
        }
        if is_action(&kind) {
            continue;
        }
        // A parameter: what it feeds (components, actions) and the grips that feed it.
        for e in &g.edges {
            let (other, outgoing) = if e.from == i {
                (e.to, true)
            } else if e.to == i {
                (e.from, false)
            } else {
                continue;
            };
            let Some(n) = g.nodes.iter().find(|n| n.index == other) else { continue };
            let k = kind_of(n.handle);
            // A lookup table reading the parameter lost its column above.
            let follows = outgoing && (k == "BLOCKGRIPLOCATIONCOMPONENT" || (is_action(&k) && k != "BLOCKLOOKUPACTION"));
            let grip = !outgoing && k.contains("GRIP") && k != "BLOCKGRIPLOCATIONCOMPONENT";
            if follows || grip {
                take(other, &mut gone);
                if is_action(&k) && !erased.contains(&n.id) {
                    erased.push(n.id);
                }
            }
            // A grip's components hang off the parameter, so they are caught above.
        }
    }
    let handles: Vec<Handle> = g.nodes.iter().filter(|n| gone.contains(&n.index)).map(|n| n.handle).collect();
    // What stays, its indices closed up and its edges linked again in their order.
    let kept: Vec<_> = g.nodes.iter().filter(|n| !gone.contains(&n.index)).cloned().collect();
    let renumber: Vec<(i32, i32)> = kept.iter().zip(0..).map(|(n, i)| (n.index, i)).collect();
    let new_index = |old: i32| renumber.iter().find(|(o, _)| *o == old).map(|(_, n)| *n);
    // An edge keeps its flags (a graph read from a file may have set some) and its pair.
    let edges = g.kept_edges(|_| false, new_index);
    g.nodes = kept;
    for (n, i) in g.nodes.iter_mut().zip(0..) {
        n.index = i;
    }
    g.relink(&edges);
    let erased_handles: Vec<Handle> = handles.clone();
    let f = std::sync::Arc::make_mut(&mut d.foreign);
    let tags = g.tags();
    if let Some(o) = f.objects.iter_mut().find(|o| o.handle == g.handle) {
        o.tags = tags;
    }
    f.objects.retain(|o| !handles.contains(&o.handle));
    // Visibility states no longer list what was erased.
    drop_from_states(d, block, &erased_handles)?;
    Ok(erased)
}

/// Remove `handles` from the visibility parameter's state lists (parameters and grips shown).
fn drop_from_states(d: &mut Drawing, block: &str, handles: &[Handle]) -> Result<(), String> {
    let Some(m) = dynamic_block(d, block) else { return Ok(()) };
    let Some(ParameterKind::Visibility { controlled, states, .. }) =
        m.parameters.into_iter().map(|p| p.kind).find(|k| matches!(k, ParameterKind::Visibility { .. }))
    else {
        return Ok(());
    };
    if !states.iter().any(|s| s.active.iter().any(|h| handles.contains(h))) {
        return Ok(());
    }
    let mut states = states;
    for s in &mut states {
        s.active.retain(|h| !handles.contains(h));
    }
    super::set_visibility(d, block, &controlled, &states)
}

/// A parameter or action's points the Block Editor can drag, in block coordinates.
pub fn element_points(d: &Drawing, block: &str, node: i32) -> Vec<(ElementPoint, Vec3)> {
    let Ok(e) = element(d, block, node) else { return Vec::new() };
    let Some(tags) = d.foreign.objects.iter().find(|o| o.handle == e.handle).map(|o| &o.tags) else { return Vec::new() };
    match &e.param {
        None if is_action(&e.kind) => {
            let mut v: Vec<(ElementPoint, Vec3)> = point_at(tags, "AcDbBlockAction", 1010).map(|p| vec![(ElementPoint::At, p)]).unwrap_or_default();
            let frame = dynamic_block(d, block).and_then(|m| m.actions.into_iter().find(|a| a.node == node)).map(|a| match a.kind {
                super::ActionKind::Stretch { frame, .. } | super::ActionKind::PolarStretch { frame, .. } => frame,
                _ => Vec::new(),
            });
            for (i, q) in frame.unwrap_or_default().into_iter().enumerate().take(usize::from(u8::MAX)) {
                v.push((ElementPoint::Corner(i as u8), q.to3(0.0)));
            }
            v
        }
        Some(ParameterKind::Linear { base, end, .. }) => {
            // The label's grip: the middle of its line, `offset` to the left of base → end.
            let offset =
                find(tags, "AcDbBlockLinearParameter", 140).and_then(|i| tags.get(i)).and_then(|t| t.value.trim().parse::<f64>().ok()).unwrap_or(0.0);
            let (a, b) = (base.xy(), end.xy());
            let u = b - a;
            let n = if u.len() > 1e-12 { Vec2::new(-u.y, u.x) * (1.0 / u.len()) } else { Vec2::ZERO };
            let mid = (a + b) * 0.5 + n * offset;
            vec![(ElementPoint::Base, *base), (ElementPoint::End, *end), (ElementPoint::Label, mid.to3(base.z))]
        }
        Some(ParameterKind::Point { at, .. }) => {
            let mut v = vec![(ElementPoint::At, *at)];
            v.extend(point_at(tags, "AcDbBlockPointParameter", 1011).map(|p| (ElementPoint::Label, p)));
            v
        }
        Some(ParameterKind::Visibility { at, .. } | ParameterKind::Lookup { at, .. }) => vec![(ElementPoint::At, *at)],
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dynblock::{ActionSpec, ParamPoint, ParameterSpec, add_action, add_parameter};

    fn v(x: f64, y: f64) -> Vec3 {
        Vec3::new(x, y, 0.0)
    }

    /// Erasing keeps the flags of the edges that stay (a graph from a file may set them).
    #[test]
    fn erasing_keeps_the_remaining_edges_flags() {
        let mut d = Drawing::default();
        let p = add_parameter(&mut d, "B", &ParameterSpec::Linear { base: v(0.0, 0.0), end: v(10.0, 0.0), label: None, label_offset: 0.0, grips: 2 })
            .unwrap();
        let a =
            add_action(&mut d, "B", &ActionSpec::Move { parameter: p, point: ParamPoint::End, selection: vec![Handle(1)], at: v(1.0, 1.0) }).unwrap();
        let mut g = graph(&d, "B").unwrap();
        for e in &mut g.edges {
            e.flags = 4;
        }
        let tags = g.tags();
        if let Some(o) = object_mut(&mut d, g.handle) {
            o.tags = tags;
        }
        assert_eq!(erase_elements(&mut d, "B", &[a]).unwrap(), [a]);
        let g = graph(&d, "B").unwrap();
        assert_eq!(g.edges.len(), 6, "the parameter's components and grips");
        assert!(g.edges.iter().all(|e| e.flags == 4), "{:?}", g.edges);
    }

    /// A linear parameter with only its end grip: moving it, or its endpoint, takes that grip along.
    #[test]
    fn a_lone_end_grip_follows_its_linear_parameter() {
        let mut d = Drawing::default();
        let p = add_parameter(&mut d, "B", &ParameterSpec::Linear { base: v(0.0, 0.0), end: v(10.0, 0.0), label: None, label_offset: 0.0, grips: 1 })
            .unwrap();
        let grip = |d: &Drawing| {
            let m = dynamic_block(d, "B").unwrap();
            let id = m.parameters.iter().find(|x| x.node == p).unwrap().grips.iter().copied().find(|g| *g != 0).unwrap();
            let h = m.grip_objects.iter().find(|(g, _)| *g == id).unwrap().1;
            let tags = &d.foreign.objects.iter().find(|o| o.handle == h).unwrap().tags;
            let dir_x = find(tags, "AcDbBlockLinearGrip", 140).and_then(|i| tags[i].value.trim().parse::<f64>().ok());
            (point_at(tags, "AcDbBlockGrip", 1010).unwrap(), dir_x)
        };
        move_element(&mut d, "B", p, v(5.0, 1.0)).unwrap();
        assert_eq!(grip(&d).0, v(15.0, 1.0));
        set_element_point(&mut d, "B", p, ElementPoint::End, v(5.0, 11.0)).unwrap();
        let (at, dir_x) = grip(&d);
        assert_eq!(at, v(5.0, 11.0));
        assert!(dir_x.is_some_and(|x| x.abs() < 1e-9), "the grip points along the new direction (0, 10): {dir_x:?}");
    }
}
