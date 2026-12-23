//! BACTIONSET and BACTIONRENAME: what the Block Editor's right-click menu on an action does, as in
//! AutoCAD. Action Selection Set > New Selection Set picks the action's objects again (a stretch's
//! frame first), Modify Selection Set adds to them or takes some away (Remove), and Rename Action
//! renames it. The action is made again with its new objects, where it was, under its own name.

use cadcraft_doc::Handle;
use cadcraft_doc::dynblock::{ActionKind, ParamPoint, dynamic_block, erase_elements, rename_element};
use cadcraft_geom::Vec2;
use serde_json::{Value, json};

use super::{ActionOpts, Followed, add, editing, followable, keyword, text_of};
use crate::cmd::curves::{KW, handle_value};
use crate::cmd::machines::{SelOutcome, SelectPhase};
use crate::cmd::{CommandSpec, bad, points_param, str_param};
use crate::{Accept, EngineError, Input, Interactive, Prompt, Result, Session, Step};

pub(super) fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("bactionset", "Action Selection Set", run_bactionset)
            .params(
                "{action: graph id or name, mode?: \"new\"|\"modify\" (default new), frame?: [[x,y],[x,y]] | polygon?: [[x,y]…] (stretch and polar stretch: the new frame; modify keeps the old one without), handles?: [objects] (new: its objects; modify: objects to add), remove?: [objects] (modify: objects to take away)} → {node, name} (editor coordinates)",
            )
            .enabled(super::authoring)
            .interactive(|_| Ok(Box::new(BactionsetM::default()))),
        CommandSpec::new("bactionrename", "Rename Action", run_rename)
            .params("{action: graph id or name, name} → {node, name}")
            .enabled(super::authoring),
        CommandSpec::new("bparametervalues", "Value Set", run_values)
            .params("{parameter: graph id, type: \"none\"|\"increment\"|\"list\", minimum?, maximum?, increment? (increment), list?: [values] (list); a rotation parameter's in degrees} → {node}")
            .enabled(super::authoring),
        CommandSpec::new("bparameterrename", "Rename Label", run_rename_label)
            .params("{parameter: graph id, which?: 0|1 (a polar parameter's angle, an XY parameter's vertical distance: 1), name} → {node, name}")
            .enabled(super::authoring),
    ]
}

/// What an existing action is made of, to make it again: (followed parameter, kind, point it
/// follows, objects, frame in editor coordinates, options, where it shows, name).
struct Existing {
    param: Followed,
    kind: &'static str,
    point: ParamPoint,
    selection: Vec<Handle>,
    frame: Vec<Vec2>,
    opts: ActionOpts,
    at: Vec2,
    name: String,
}

/// The action `v` names (graph id or name) in the block the editor shows.
fn existing(s: &Session, v: &Value) -> Result<(i32, Existing)> {
    let (block, base) = editing(s)?;
    let d = s.doc()?;
    let m = dynamic_block(d, &block).ok_or_else(|| bad("bactionset", "the block has no actions"))?;
    let a = m
        .actions
        .iter()
        .find(|a| match v {
            Value::Number(n) => n.as_i64() == Some(i64::from(a.node)),
            Value::String(t) => a.name.eq_ignore_ascii_case(t.trim()) || t.trim().parse::<i32>().ok() == Some(a.node),
            _ => false,
        })
        .ok_or_else(|| bad("bactionset", format!("no action {v} in the block")))?;
    let kind = match &a.kind {
        ActionKind::Move { .. } => "move",
        ActionKind::Stretch { .. } => "stretch",
        ActionKind::PolarStretch { .. } => "polarstretch",
        ActionKind::Scale { .. } => "scale",
        ActionKind::Rotate { .. } => "rotate",
        ActionKind::Flip => "flip",
        ActionKind::Array { .. } => "array",
        ActionKind::Lookup { .. } => return Err(bad("bactionset", "a lookup action has no objects")),
        ActionKind::Other { .. } => return Err(bad("bactionset", "this kind of action can't be changed here yet")),
    };
    let pnode = a.connections.first().map(|c| c.0).ok_or_else(|| bad("bactionset", "the action follows no parameter"))?;
    let param =
        followable(d, &block, base).into_iter().find(|f| f.node() == pnode).ok_or_else(|| bad("bactionset", "its parameter can't be followed"))?;
    // The point followed: which end each of its X and Y values come from.
    let from = |axis: char| a.connections.iter().map(|c| c.1.as_str()).find(|n| n.contains(axis)).map(|n| n.starts_with("Base"));
    let point = match (from('X'), from('Y')) {
        (Some(true), Some(true)) => ParamPoint::Base,
        (Some(true), Some(false)) => ParamPoint::BaseXEndY,
        (Some(false), Some(true)) => ParamPoint::EndXBaseY,
        _ => ParamPoint::End,
    };
    let mut opts = ActionOpts::default();
    let mut selection = a.selection.clone();
    let frame = match &a.kind {
        ActionKind::Stretch { frame, .. } => frame.iter().map(|q| *q - base).collect(),
        ActionKind::PolarStretch { frame, rotate_only, .. } => {
            opts.rotate_only = rotate_only.clone();
            selection.retain(|h| !rotate_only.contains(h));
            frame.iter().map(|q| *q - base).collect()
        }
        ActionKind::Array { column, row } => {
            (opts.column, opts.row) = (*column, *row);
            Vec::new()
        }
        _ => Vec::new(),
    };
    let e = Existing { param, kind, point, selection, frame, opts, at: a.at.xy() - base, name: a.name.clone() };
    Ok((a.node, e))
}

/// Make action `node` again from `e` with `selection` (and `frame`): the old one goes, the new
/// one takes its name. All or nothing.
fn remake(s: &mut Session, node: i32, e: &Existing, selection: &[Handle], frame: Vec<Vec2>) -> Result<Value> {
    let (block, _) = editing(s)?;
    if selection.is_empty() && e.opts.rotate_only.is_empty() {
        return Err(bad("bactionset", "an action needs objects to act on"));
    }
    let before = s.doc()?.clone();
    let mut d = before.clone();
    erase_elements(&mut d, &block, &[node]).map_err(|why| bad("bactionset", why))?;
    *s.doc_mut()? = d;
    let frame = matches!(e.kind, "stretch" | "polarstretch").then_some(frame);
    let made = add(s, &e.param, e.kind, e.point, selection, frame, Some(e.at), &e.opts).and_then(|r| {
        let new =
            r.get("node").and_then(Value::as_i64).and_then(|n| i32::try_from(n).ok()).ok_or_else(|| bad("bactionset", "the action wasn't made"))?;
        rename_element(s.doc_mut()?, &block, new, &e.name).map_err(|why| bad("bactionset", why))?;
        Ok(json!({ "node": new, "name": e.name }))
    });
    if made.is_err() {
        *s.doc_mut()? = before;
    }
    made
}

/// Move point `corner` of stretch action `node`'s frame to `to` (editor coordinates), as dragging
/// its grip does in AutoCAD: the action is made again with that frame and its objects. Its new
/// graph id.
pub(crate) fn move_frame_corner(s: &mut Session, node: i32, corner: u8, to: Vec2) -> Result<i32> {
    let (node, e) = existing(s, &json!(node))?;
    let mut frame = e.frame.clone();
    let slot = frame.get_mut(usize::from(corner)).ok_or_else(|| bad("bactionset", "the frame has no such corner"))?;
    *slot = to;
    let selection = e.selection.clone();
    let r = remake(s, node, &e, &selection, frame)?;
    r.get("node").and_then(Value::as_i64).and_then(|n| i32::try_from(n).ok()).ok_or_else(|| bad("bactionset", "the action wasn't made"))
}

fn handles(p: &Value, key: &str) -> Result<Vec<Handle>> {
    match p.get(key) {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::Array(a)) => a.iter().map(|v| handle_value(v).ok_or_else(|| bad("bactionset", format!("{v} is not an object handle")))).collect(),
        Some(v) => Err(bad("bactionset", format!("`{key}` is a list of handles, not {v}"))),
    }
}

fn run_bactionset(s: &mut Session, p: &Value) -> Result<Value> {
    let which = p.get("action").ok_or_else(|| bad("bactionset", "`action` (graph id or name) is required"))?;
    let (node, e) = existing(s, which)?;
    let modify = match str_param(p, "mode").map(str::to_ascii_lowercase).as_deref() {
        None | Some("new") => false,
        Some("modify") => true,
        Some(o) => return Err(bad("bactionset", format!("`mode` is \"new\" or \"modify\", not \"{o}\""))),
    };
    let given = points_param(p, "frame").or_else(|| points_param(p, "polygon"));
    let frame = match (given, modify) {
        (Some(f), _) => f,
        (None, true) => e.frame.clone(),
        (None, false) if matches!(e.kind, "stretch" | "polarstretch") => {
            return Err(bad("bactionset", "a new stretch selection needs `frame` or `polygon`"));
        }
        (None, false) => Vec::new(),
    };
    let add_ = handles(p, "handles")?;
    let remove = handles(p, "remove")?;
    let selection: Vec<Handle> = if modify {
        let mut all = e.selection.clone();
        all.extend(add_.iter().filter(|h| !e.selection.contains(h)));
        all.retain(|h| !remove.contains(h));
        all
    } else {
        add_
    };
    remake(s, node, &e, &selection, frame)
}

fn run_rename(s: &mut Session, p: &Value) -> Result<Value> {
    let (block, _) = editing(s)?;
    let which = p.get("action").ok_or_else(|| bad("bactionrename", "`action` (graph id or name) is required"))?;
    let name = str_param(p, "name").ok_or_else(|| bad("bactionrename", "`name` is required"))?.trim().to_string();
    let node = match which {
        Value::Number(n) => n.as_i64().and_then(|n| i32::try_from(n).ok()),
        Value::String(t) => {
            dynamic_block(s.doc()?, &block).and_then(|m| m.actions.iter().find(|a| a.name.eq_ignore_ascii_case(t.trim())).map(|a| a.node))
        }
        _ => None,
    }
    .ok_or_else(|| bad("bactionrename", format!("no action {which} in the block")))?;
    let mut d = s.doc()?.clone();
    rename_element(&mut d, &block, node, &name).map_err(|why| bad("bactionrename", why))?;
    *s.doc_mut()? = d;
    Ok(json!({ "node": node, "name": name }))
}

fn run_rename_label(s: &mut Session, p: &Value) -> Result<Value> {
    let (block, _) = editing(s)?;
    let node = p
        .get("parameter")
        .and_then(Value::as_i64)
        .and_then(|n| i32::try_from(n).ok())
        .ok_or_else(|| bad("bparameterrename", "`parameter`: a graph id"))?;
    let which = p.get("which").and_then(Value::as_u64).unwrap_or(0).min(1) as usize;
    let name = str_param(p, "name").ok_or_else(|| bad("bparameterrename", "`name` is required"))?.trim().to_string();
    let mut d = s.doc()?.clone();
    cadcraft_doc::dynblock::rename_label(&mut d, &block, node, which, &name).map_err(|why| bad("bparameterrename", why))?;
    *s.doc_mut()? = d;
    Ok(json!({ "node": node, "name": name }))
}

/// A parameter's value set, as AutoCAD's Properties sets it: no limits (just no negative
/// distance), an increment between a minimum and a maximum, or a list of values.
fn run_values(s: &mut Session, p: &Value) -> Result<Value> {
    use cadcraft_doc::dynblock::{ParameterKind, ValueSet, set_value_set};
    let (block, _) = editing(s)?;
    let node = p
        .get("parameter")
        .and_then(Value::as_i64)
        .and_then(|n| i32::try_from(n).ok())
        .ok_or_else(|| bad("bparametervalues", "`parameter`: a graph id"))?;
    let angle = dynamic_block(s.doc()?, &block)
        .and_then(|m| m.parameters.into_iter().find(|q| q.node == node))
        .is_some_and(|q| matches!(q.kind, ParameterKind::Rotation { .. }));
    // A rotation parameter's values are given in degrees and kept in radians.
    let unit = |v: f64| if angle { v.to_radians() } else { v };
    let num = |k: &str| p.get(k).and_then(Value::as_f64).filter(|v| v.is_finite()).map(unit);
    let set = match str_param(p, "type").map(str::to_ascii_lowercase).as_deref() {
        None | Some("none") => ValueSet {
            flags: if angle { 3 } else { 1 },
            minimum: 0.0,
            maximum: if angle { std::f64::consts::TAU } else { 0.0 },
            increment: 0.0,
            list: Vec::new(),
        },
        Some("increment") => {
            let increment =
                num("increment").filter(|v| *v > 0.0).ok_or_else(|| bad("bparametervalues", "`increment` greater than zero is required"))?;
            let (minimum, maximum) = (num("minimum"), num("maximum"));
            if let (Some(a), Some(b)) = (minimum, maximum)
                && a > b
            {
                return Err(bad("bparametervalues", "`minimum` is more than `maximum`"));
            }
            let flags = 4 | i32::from(minimum.is_some()) | (i32::from(maximum.is_some()) << 1);
            ValueSet { flags, minimum: minimum.unwrap_or(0.0), maximum: maximum.unwrap_or(0.0), increment, list: Vec::new() }
        }
        Some("list") => {
            let mut list: Vec<f64> = p
                .get("list")
                .and_then(Value::as_array)
                .ok_or_else(|| bad("bparametervalues", "`list`: the allowed values"))?
                .iter()
                .map(|v| v.as_f64().filter(|v| v.is_finite()).map(unit).ok_or_else(|| bad("bparametervalues", format!("{v} is not a number"))))
                .collect::<Result<_>>()?;
            list.sort_by(f64::total_cmp);
            list.dedup();
            if list.is_empty() {
                return Err(bad("bparametervalues", "the list needs a value"));
            }
            ValueSet { flags: 8, minimum: 0.0, maximum: 0.0, increment: 0.0, list }
        }
        Some(o) => return Err(bad("bparametervalues", format!("`type` is \"none\", \"increment\" or \"list\", not \"{o}\""))),
    };
    let mut d = s.doc()?.clone();
    set_value_set(&mut d, &block, node, &set).map_err(|why| bad("bparametervalues", why))?;
    *s.doc_mut()? = d;
    Ok(json!({ "node": node }))
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Stage {
    #[default]
    Action,
    Mode,
    Corner,
    Opposite,
    Polygon,
    Objects,
}

/// BACTIONSET typed or from the menu: the action (picked first, or asked by name), New or
/// Modify, a stretch's frame, then the objects.
#[derive(Default)]
struct BactionsetM {
    stage: Stage,
    node: i32,
    modify: bool,
    frame: Vec<Vec2>,
    select: SelectPhase,
}

impl BactionsetM {
    fn stretch(&self, s: &Session) -> bool {
        existing(s, &json!(self.node)).is_ok_and(|(_, e)| matches!(e.kind, "stretch" | "polarstretch"))
    }
    fn ask_objects(&mut self, s: &mut Session) -> Result<()> {
        let (_, e) = existing(s, &json!(self.node))?;
        self.select = SelectPhase { picked: if self.modify { e.selection } else { Vec::new() }, ..SelectPhase::default() };
        s.echo(if self.modify { "Select objects to add to the action, or Remove to take some away" } else { "Specify objects for the action" });
        self.stage = Stage::Objects;
        Ok(())
    }
    fn after_mode(&mut self, s: &mut Session) -> Result<()> {
        if self.stretch(s) {
            self.stage = Stage::Corner;
            Ok(())
        } else {
            self.ask_objects(s)
        }
    }
}

impl Interactive for BactionsetM {
    fn name(&self) -> &'static str {
        "BACTIONSET"
    }
    fn begin(&mut self, s: &mut Session) -> Result<Step> {
        // The action picked in the editor, as the menu leaves it.
        let picked = s.picked_elements();
        let actions: Vec<i32> = editing(s)
            .ok()
            .and_then(|(b, _)| dynamic_block(s.doc().ok()?, &b))
            .map(|m| m.actions.iter().map(|a| a.node).filter(|n| picked.contains(n)).collect())
            .unwrap_or_default();
        if let [one] = actions[..] {
            self.node = one;
            self.stage = Stage::Mode;
        }
        Ok(Step::Continue)
    }
    fn prompt(&self, _s: &Session) -> Prompt {
        match self.stage {
            Stage::Action => Prompt::new("Enter the action's name", Accept::TEXT),
            Stage::Mode => Prompt::new("Specify selection set for action object", KW).kw(&["New", "Modify"]).default("New"),
            Stage::Corner if self.modify => Prompt::new("Specify first corner of stretch frame or Enter to keep it", Accept::POINT).kw(&["CPolygon"]),
            Stage::Corner => Prompt::new("Specify first corner of stretch frame", Accept::POINT).kw(&["CPolygon"]),
            Stage::Opposite => match self.frame.first() {
                Some(c) => Prompt::new("Specify opposite corner", Accept::POINT).corner(*c),
                None => Prompt::new("Specify opposite corner", Accept::POINT),
            },
            Stage::Polygon => {
                Prompt::new(if self.frame.is_empty() { "Specify first polygon point" } else { "Specify endpoint of line" }, Accept::POINT)
                    .base_opt(self.frame.last().copied())
            }
            Stage::Objects => self.select.prompt(),
        }
    }
    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        if matches!(i, Input::Cancel) {
            return Ok(Step::Cancel);
        }
        match self.stage {
            Stage::Action => match &i {
                Input::Text(t) | Input::Keyword(t) => {
                    self.node = existing(s, &json!(t))?.0;
                    self.stage = Stage::Mode;
                }
                Input::Enter => return Ok(Step::Cancel),
                _ => {}
            },
            Stage::Mode => {
                let answer = match &i {
                    Input::Enter => Some("New"),
                    _ => text_of(&i).and_then(|t| keyword(t, &[("New", "N"), ("Modify", "M")])),
                };
                match answer {
                    Some("Modify") => self.modify = true,
                    Some(_) => self.modify = false,
                    None => return Err(EngineError::Other("Enter New or Modify.".into())),
                }
                self.after_mode(s)?;
            }
            Stage::Corner => match &i {
                Input::Point(p) => {
                    self.frame = vec![*p];
                    self.stage = Stage::Opposite;
                }
                Input::Enter if self.modify => {
                    self.frame.clear();
                    self.ask_objects(s)?;
                }
                _ => {
                    if text_of(&i).and_then(|t| keyword(t, &[("CPolygon", "CP")])).is_some() {
                        self.frame.clear();
                        self.stage = Stage::Polygon;
                    }
                }
            },
            Stage::Opposite => {
                if let Input::Point(p) = i {
                    self.frame.push(p);
                    s.echo("Specify objects to stretch");
                    self.ask_objects(s)?;
                }
            }
            Stage::Polygon => match &i {
                Input::Point(p) if self.frame.len() < cadcraft_doc::dynblock::MAX_ACTION_ITEMS => self.frame.push(*p),
                Input::Enter if self.frame.len() >= 3 => self.ask_objects(s)?,
                Input::Enter => s.echo("A polygon needs three or more points."),
                _ => {}
            },
            Stage::Objects => match self.select.feed(s, &i)? {
                SelOutcome::More => {}
                SelOutcome::Empty => return Ok(Step::Cancel),
                SelOutcome::Done(hs) => {
                    let (node, e) = existing(s, &json!(self.node))?;
                    let frame = if self.frame.len() >= 2 { std::mem::take(&mut self.frame) } else { e.frame.clone() };
                    remake(s, node, &e, &hs, frame)?;
                    return Ok(Step::Done);
                }
            },
        }
        Ok(Step::Continue)
    }
    /// The stretch frame being picked, dashed blue as BACTION draws it.
    fn preview_objects(&self, s: &Session, cursor: Vec2) -> Vec<cadcraft_doc::Entity> {
        let frame = match (self.stage, self.frame.first()) {
            (Stage::Opposite, Some(c)) => vec![*c, Vec2::new(cursor.x, c.y), cursor, Vec2::new(c.x, cursor.y)],
            (Stage::Polygon, Some(_)) => self.frame.iter().copied().chain([cursor]).collect(),
            _ => return Vec::new(),
        };
        super::dashed_outline(s, &frame)
    }
}
