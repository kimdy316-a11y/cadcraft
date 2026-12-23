//! Block Authoring Palettes: while the Block Editor is open, a palette down the left side with four
//! tabs along its edge, Parameters, Actions, Parameter Sets and Constraints, as drafters know them.
//! Each tool starts the authoring command with its type already chosen (BPARAMETER, BACTION, the
//! constraint commands); a parameter set adds its parameter and then starts its action on that
//! parameter. Tools CADCraft cannot author yet are shown greyed out and say so.

use egui::{Align2, FontId, Rect, Sense, Stroke, pos2, vec2};

use crate::CadApp;
use crate::icons::{self, Icon};
use crate::theme::Tokens;

/// The palette's tabs, in the order they run down its edge.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Tab {
    #[default]
    Parameters,
    Actions,
    ParameterSets,
    Constraints,
}

impl Tab {
    const ALL: [Tab; 4] = [Tab::Parameters, Tab::Actions, Tab::ParameterSets, Tab::Constraints];
    fn label(self) -> &'static str {
        match self {
            Tab::Parameters => "Parameters",
            Tab::Actions => "Actions",
            Tab::ParameterSets => "Parameter Sets",
            Tab::Constraints => "Constraints",
        }
    }
}

/// What a tool does when clicked.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Does {
    /// BPARAMETER with this type keyword.
    Parameter(&'static str),
    /// BACTION, answering "Select action type" with this keyword (empty: the parameter decides).
    Action(&'static str),
    /// A parameter, then an action on it (keyword as for `Action`).
    Set(&'static str, &'static str),
    /// A command started as typed.
    Command(&'static str),
    /// Not available yet.
    Later,
}

/// One tool: icon, label, what it does.
pub type Tool = (Icon, &'static str, Does);

use Does::{Action, Command, Later, Parameter, Set};

const PARAMETERS: &[Tool] = &[
    (Icon::Point, "Point", Parameter("pOint")),
    (Icon::DimLinear, "Linear", Parameter("Linear")),
    (Icon::DimAligned, "Polar", Parameter("Polar")),
    (Icon::Grid, "XY", Parameter("Xy")),
    (Icon::Rotate, "Rotation", Parameter("Rotation")),
    (Icon::Ortho, "Alignment", Parameter("Alignment")),
    (Icon::Mirror, "Flip", Parameter("Flip")),
    (Icon::Bulb, "Visibility", Parameter("Visibility")),
    (Icon::Table, "Lookup", Parameter("looKup")),
    (Icon::Osnap, "Basepoint", Parameter("Base")),
];

const ACTIONS: &[Tool] = &[
    (Icon::Move, "Move", Action("Move")),
    (Icon::Scale, "Scale", Action("Scale")),
    (Icon::Stretch, "Stretch", Action("sTretch")),
    (Icon::Stretch, "Polar Stretch", Action("Polar stretch")),
    (Icon::Rotate, "Rotate", Action("Rotate")),
    (Icon::Mirror, "Flip", Action("Flip")),
    (Icon::ArrayRect, "Array", Action("Array")),
    (Icon::Table, "Lookup", Action("")),
];

const SETS: &[Tool] = &[
    (Icon::Move, "Point Move", Set("pOint", "Move")),
    (Icon::Move, "Linear Move", Set("Linear", "Move")),
    (Icon::Stretch, "Linear Stretch", Set("Linear", "sTretch")),
    (Icon::ArrayRect, "Linear Array", Set("Linear", "Array")),
    (Icon::Move, "Linear Move Pair", Later),
    (Icon::Stretch, "Linear Stretch Pair", Later),
    (Icon::Move, "Polar Move", Set("Polar", "Move")),
    (Icon::Stretch, "Polar Stretch", Set("Polar", "Polar stretch")),
    (Icon::ArrayPolar, "Polar Array", Set("Polar", "Array")),
    (Icon::Move, "Polar Move Pair", Later),
    (Icon::Stretch, "Polar Stretch Pair", Later),
    (Icon::Move, "XY Move", Set("Xy", "Move")),
    (Icon::Move, "XY Move Pair", Later),
    (Icon::Move, "XY Move Box Set", Later),
    (Icon::Stretch, "XY Stretch Box Set", Later),
    (Icon::ArrayRect, "XY Array Box Set", Later),
    (Icon::Rotate, "Rotation Set", Set("Rotation", "Rotate")),
    (Icon::Mirror, "Flip Set", Set("Flip", "Flip")),
    (Icon::Bulb, "Visibility Set", Parameter("Visibility")),
    (Icon::Table, "Lookup Set", Set("looKup", "")),
];

const CONSTRAINTS: &[Tool] = &[
    (Icon::Horizontal, "Horizontal", Later),
    (Icon::Vertical, "Vertical", Later),
    (Icon::Perpendicular, "Perpendicular", Later),
    (Icon::Parallel, "Parallel", Later),
    (Icon::Tangent, "Tangent", Later),
    (Icon::Smooth, "Smooth", Later),
    (Icon::Collinear, "Collinear", Later),
    (Icon::Concentric, "Concentric", Later),
    (Icon::Coincident, "Coincident", Later),
    (Icon::Equal, "Equal", Later),
    (Icon::Symmetric, "Symmetric", Later),
    (Icon::Fix, "Fix", Later),
    (Icon::DimAligned, "Aligned", Later),
    (Icon::DimLinear, "Horizontal (constraint parameter)", Later),
    (Icon::DimLinear, "Vertical (constraint parameter)", Later),
    (Icon::DimAngular, "Angular", Later),
    (Icon::DimRadius, "Radial", Later),
    (Icon::DimDiameter, "Diameter", Later),
    (Icon::Table, "Block Table", Later),
];

/// The tools on tab `t`.
pub fn tools(t: Tab) -> &'static [Tool] {
    match t {
        Tab::Parameters => PARAMETERS,
        Tab::Actions => ACTIONS,
        Tab::ParameterSets => SETS,
        Tab::Constraints => CONSTRAINTS,
    }
}

/// A tool's steps still to come, answered as the command reaches them.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Script {
    #[default]
    Idle,
    /// BACTION is running: answer its action type with this keyword.
    ActionType(&'static str),
    /// A parameter set's BPARAMETER is running; when it ends with one parameter more than
    /// `before`, BACTION starts on the new parameter.
    SetParameter { before: usize, action: &'static str },
}

/// The palette's state.
#[derive(Default)]
pub struct State {
    pub tab: Tab,
    pub script: Script,
    /// A tool started from the palette is running: it skips the steps AutoCAD's palette tools
    /// skip (the number of grips, which takes its default, and where the action goes, which is
    /// beside its parameter). Typed BPARAMETER and BACTION still ask.
    pub palette_tool: bool,
}

/// The steps a palette tool answers with Enter (their defaults).
const SKIPPED: [&str; 2] = ["Enter number of grips", "Specify action location"];

const WIDTH: f32 = 230.0;
const TAB_W: f32 = 26.0;
const ROW_H: f32 = 40.0;

/// The block the editor is open on and whether it is the drawing itself (no authoring there).
fn editing(app: &CadApp) -> Option<(String, bool)> {
    let st = app.session.state().ok()?;
    st.block_edit.as_ref().map(|be| (be.name.clone(), be.current))
}

/// The block's parameters as the editor holds them: (count, the last one's property label).
fn parameters(app: &CadApp) -> (usize, Option<String>) {
    let Some((name, _)) = editing(app) else { return (0, None) };
    let Ok(st) = app.session.state() else { return (0, None) };
    let Some(m) = cadcraft_engine::doc::dynblock::dynamic_block(&st.doc, &name) else { return (0, None) };
    let label = m.parameters.last().and_then(|p| p.kind.labels().first().map(|l| l.to_string()));
    (m.parameters.len(), label)
}

/// Start what tool `does` does.
pub fn run(app: &mut CadApp, does: Does) {
    if app.session.prompting() {
        app.session.cancel();
    }
    app.authoring.script = Script::Idle;
    app.authoring.palette_tool = matches!(does, Parameter(_) | Action(_) | Set(..));
    match does {
        Parameter(kw) => start_with(app, "bparameter", kw),
        Action(kw) => {
            app.start("baction");
            if app.session.running.is_some() && !kw.is_empty() {
                app.authoring.script = Script::ActionType(kw);
            }
        }
        Set(param, action) => {
            let before = parameters(app).0;
            start_with(app, "bparameter", param);
            if app.session.running.is_some() {
                app.authoring.script = Script::SetParameter { before, action };
            }
        }
        Command(c) => app.start(c),
        Later => {}
    }
}

fn start_with(app: &mut CadApp, cmd: &str, kw: &str) {
    app.start(cmd);
    if app.session.running.is_some()
        && let Err(e) = app.session.input(cadcraft_engine::Input::Keyword(kw.into()))
    {
        app.session.echo(e.to_string());
    }
}

/// Called every frame: answer the next step of a running tool when its command asks for it.
pub fn tick(app: &mut CadApp) {
    skip_steps(app);
    match app.authoring.script.clone() {
        Script::Idle => {}
        Script::ActionType(kw) => {
            if app.session.running.is_none() {
                app.authoring.script = Script::Idle;
            } else if app.session.current_prompt().is_some_and(|p| p.message == "Select action type") {
                app.authoring.script = Script::Idle;
                if let Err(e) = app.session.input(cadcraft_engine::Input::Keyword(kw.into())) {
                    app.session.echo(e.to_string());
                }
            }
        }
        Script::SetParameter { before, action } => {
            if app.session.running.is_some() {
                return;
            }
            app.authoring.script = Script::Idle;
            let (count, label) = parameters(app);
            let Some(label) = label.filter(|_| count > before) else { return };
            app.start("baction");
            if app.session.running.is_none() {
                return;
            }
            if let Err(e) = app.session.input(cadcraft_engine::Input::Text(label)) {
                app.session.echo(e.to_string());
                return;
            }
            if !action.is_empty() {
                app.authoring.script = Script::ActionType(action);
                tick(app);
            }
        }
    }
}

/// Answer with Enter the steps a palette tool skips ([`SKIPPED`]); forget the palette tool once
/// nothing it started runs any more.
fn skip_steps(app: &mut CadApp) {
    if !app.authoring.palette_tool {
        return;
    }
    if app.session.running.is_none() {
        if app.authoring.script == Script::Idle {
            app.authoring.palette_tool = false;
        }
        return;
    }
    if app.session.current_prompt().is_some_and(|p| SKIPPED.contains(&p.message.as_str()))
        && let Err(e) = app.session.input(cadcraft_engine::Input::Enter)
    {
        app.session.echo(e.to_string());
    }
}

/// The palette down the left of the window while the Block Editor is open.
pub fn show(app: &mut CadApp, ui: &mut egui::Ui) {
    let Some((_, current)) = editing(app) else { return };
    let t = Tokens::get();
    let mut clicked: Option<Does> = None;
    egui::Panel::left("cc_block_authoring").exact_size(WIDTH).resizable(false).frame(egui::Frame::NONE.fill(t.chrome)).show(ui, |ui| {
        let full = ui.max_rect();
        let tabs = Rect::from_min_max(pos2(full.right() - TAB_W, full.top()), full.max);
        let list = Rect::from_min_max(full.min, pos2(tabs.left(), full.bottom()));
        // Title.
        let title = Rect::from_min_size(list.min, vec2(list.width(), 28.0));
        ui.painter().rect_filled(title, 0.0, t.chrome_dark);
        ui.painter().text(
            title.left_center() + vec2(10.0, 0.0),
            Align2::LEFT_CENTER,
            crate::tl!("Block Authoring Palettes"),
            FontId::proportional(12.5),
            t.text,
        );
        // Tabs down the right edge, their names turned to read upwards.
        let tab_h = (tabs.height() / 4.0).min(170.0);
        for (i, tab) in Tab::ALL.iter().enumerate() {
            let r = Rect::from_min_size(pos2(tabs.left(), tabs.top() + i as f32 * tab_h), vec2(TAB_W, tab_h - 2.0));
            let resp = ui.interact(r, ui.scope_id().with(("authoring_tab", i)), Sense::click());
            let selected = app.authoring.tab == *tab;
            let fill = if selected {
                t.tab_active
            } else if resp.hovered() {
                t.control_hover
            } else {
                t.chrome_dark
            };
            ui.painter().rect_filled(r, 2.0, fill);
            let galley = ui.painter().layout_no_wrap(crate::i18n::t(tab.label()).to_string(), FontId::proportional(12.5), t.text);
            let pos = pos2(r.center().x - galley.size().y / 2.0, r.center().y + galley.size().x / 2.0);
            ui.painter().add(egui::epaint::TextShape::new(pos, galley, t.text).with_angle(-std::f32::consts::FRAC_PI_2));
            icons::describe_control(ui, &resp, tab.label(), Some(selected), true);
            if resp.clicked() {
                app.authoring.tab = *tab;
            }
        }
        // The tools of the tab shown.
        let body = Rect::from_min_max(pos2(list.left(), title.bottom() + 4.0), list.max);
        ui.scope_builder(egui::UiBuilder::new().max_rect(body), |ui| {
            egui::ScrollArea::vertical().id_salt(("authoring_tools", app.authoring.tab as u8)).show(ui, |ui| {
                for (icon, label, does) in tools(app.authoring.tab) {
                    let enabled = !current && *does != Later;
                    let (r, resp) = ui.allocate_exact_size(vec2(body.width(), ROW_H), Sense::click());
                    if enabled && (resp.hovered() || resp.has_focus()) {
                        ui.painter().rect_filled(r, 3.0, t.control_hover.gamma_multiply(0.6));
                    }
                    let ir = Rect::from_center_size(pos2(r.left() + 26.0, r.center().y), vec2(26.0, 26.0));
                    icons::paint(ui.painter(), ir, *icon, !enabled);
                    let color = if enabled { t.text } else { t.text_dim.gamma_multiply(0.7) };
                    ui.painter().text(
                        pos2(r.left() + 52.0, r.center().y),
                        Align2::LEFT_CENTER,
                        crate::i18n::t(label),
                        FontId::proportional(13.5),
                        color,
                    );
                    let resp = resp.on_hover_text(if current {
                        crate::tl!("Parameters and actions go on a block; the editor is open on the drawing itself.")
                    } else if *does == Later {
                        crate::tl!("Not supported yet in this version")
                    } else {
                        crate::i18n::t(label)
                    });
                    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, crate::i18n::t(label)));
                    if enabled && resp.clicked() {
                        clicked = Some(*does);
                    }
                }
            });
        });
        ui.painter().line_segment([pos2(full.right() - 0.5, full.top()), pos2(full.right() - 0.5, full.bottom())], Stroke::new(1.0, t.border));
    });
    if let Some(d) = clicked {
        run(app, d);
    }
}

#[cfg(test)]
mod tests {
    use cadcraft_engine::Session;
    use cadcraft_engine::geom::Vec2;
    use serde_json::json;

    use super::*;
    use crate::Services;

    /// A drawing with block "Box" (a 10 × 5 rectangle) open in the Block Editor.
    fn editor() -> CadApp {
        let mut s = Session::new();
        let r = s.execute("rectang", &json!({ "p1": [0, 0], "p2": [10, 5] })).unwrap();
        let r = if r["handle"].is_null() { r["handles"][0].clone() } else { r["handle"].clone() };
        s.execute("block", &json!({ "name": "Box", "base": [0, 0], "handles": [r], "keep": "delete" })).unwrap();
        s.execute("bedit", &json!({ "name": "Box" })).unwrap();
        CadApp::new(s, Services::default())
    }

    fn prompt(app: &CadApp) -> String {
        app.session.current_prompt().map(|p| p.message).unwrap_or_default()
    }

    fn point(app: &mut CadApp, x: f64, y: f64) {
        app.session.input(cadcraft_engine::Input::Point(Vec2::new(x, y))).unwrap();
        tick(app);
    }

    #[test]
    fn the_linear_tool_starts_bparameter_at_its_first_point() {
        let mut app = editor();
        run(&mut app, Parameter("Linear"));
        assert_eq!(prompt(&app), "Specify start point");
    }

    #[test]
    fn the_point_move_set_adds_the_parameter_then_the_action_on_it() {
        let mut app = editor();
        run(&mut app, Set("pOint", "Move"));
        point(&mut app, 2.0, 2.0); // parameter location
        point(&mut app, 3.0, 3.0); // label location
        // Grips: Enter keeps the default.
        while app.session.running.as_ref().is_some_and(|r| r.id == "bparameter") {
            app.session.input(cadcraft_engine::Input::Enter).unwrap();
        }
        tick(&mut app);
        assert_eq!(parameters(&app).0, 1);
        assert_eq!(app.session.running.as_ref().map(|r| r.id.clone()).as_deref(), Some("baction"), "{}", prompt(&app));
        assert_ne!(prompt(&app), "Select parameter", "the new parameter is already chosen");
        assert_ne!(prompt(&app), "Select action type", "Move is already chosen");
    }

    #[test]
    fn the_rotation_set_adds_the_parameter_then_the_rotate_action_on_it() {
        let mut app = editor();
        run(&mut app, Set("Rotation", "Rotate"));
        point(&mut app, 0.0, 0.0); // base point
        point(&mut app, 5.0, 0.0); // radius
        app.session.input(cadcraft_engine::Input::Enter).unwrap(); // default angle
        app.session.input(cadcraft_engine::Input::Enter).unwrap(); // grips
        tick(&mut app);
        assert_eq!(parameters(&app).0, 1);
        assert_eq!(app.session.running.as_ref().map(|r| r.id.clone()).as_deref(), Some("baction"), "{}", prompt(&app));
        assert_ne!(prompt(&app), "Select parameter");
        assert_ne!(prompt(&app), "Select action type");
    }

    #[test]
    fn a_tool_not_ready_does_nothing() {
        let mut app = editor();
        run(&mut app, Later);
        assert!(app.session.running.is_none());
    }

    #[test]
    fn every_ready_parameter_keyword_is_one_bparameter_takes() {
        for (_, label, does) in PARAMETERS.iter().chain(SETS) {
            let kw = match does {
                Parameter(k) | Set(k, _) => *k,
                _ => continue,
            };
            let mut app = editor();
            run(&mut app, *does);
            assert!(app.session.running.is_some(), "{label}");
            assert_ne!(prompt(&app), "Enter parameter type", "{label}: {kw} was taken");
        }
    }
}
