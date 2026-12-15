//! The Home bar: a row of labelled panels under the tool bar (Draw, Modify, Annotation, Layers,
//! Block, Properties, Groups, Utilities, Clipboard) with large and small command buttons, in the
//! arrangement drafters know from the classic Home tab. Every button starts its command as if typed.

use egui::{Align2, FontId, Rect, Sense, Stroke, pos2, vec2};

use crate::CadApp;
use crate::icons::{self, Icon};
use crate::theme::Tokens;

/// One command: icon, command id (as typed), label.
pub type Cmd = (Icon, &'static str, &'static str);

/// What a panel holds, left to right.
pub enum Item {
    /// A tall button: icon over its label.
    Large(Cmd),
    /// A column of up to three small buttons, icon and label.
    Small(&'static [Cmd]),
    /// A column of up to three icon-only buttons.
    Icons(&'static [Cmd]),
}

pub struct Panel {
    pub name: &'static str,
    pub items: &'static [Item],
}

use Item::{Icons, Large, Small};

pub const PANELS: &[Panel] = &[
    Panel {
        name: "Draw",
        items: &[
            Large((Icon::Line, "line", "Line")),
            Large((Icon::Polyline, "pline", "Polyline")),
            Large((Icon::Circle, "circle", "Circle")),
            Large((Icon::Arc, "arc", "Arc")),
            Icons(&[(Icon::Rectangle, "rectang", "Rectangle"), (Icon::Ellipse, "ellipse", "Ellipse"), (Icon::Hatch, "hatch", "Hatch")]),
        ],
    },
    Panel {
        name: "Modify",
        items: &[
            Small(&[(Icon::Move, "move", "Move"), (Icon::Copy, "copy", "Copy"), (Icon::Stretch, "stretch", "Stretch")]),
            Small(&[(Icon::Rotate, "rotate", "Rotate"), (Icon::Mirror, "mirror", "Mirror"), (Icon::Scale, "scale", "Scale")]),
            Small(&[(Icon::Trim, "trim", "Trim"), (Icon::Fillet, "fillet", "Fillet"), (Icon::ArrayRect, "arrayrect", "Array")]),
            Icons(&[(Icon::Erase, "erase", "Erase"), (Icon::Explode, "explode", "Explode"), (Icon::Offset, "offset", "Offset")]),
        ],
    },
    Panel {
        name: "Annotation",
        items: &[
            Large((Icon::MText, "mtext", "Text")),
            Large((Icon::DimAligned, "dim", "Dimension")),
            Small(&[(Icon::DimLinear, "dimlinear", "Linear"), (Icon::MLeader, "mleader", "Leader"), (Icon::Table, "table", "Table")]),
        ],
    },
    Panel {
        name: "Layers",
        items: &[
            Large((Icon::LayerProps, "layer", "Layer Properties")),
            Icons(&[(Icon::LayerOff, "layoff", "Layer Off"), (Icon::LayerIso, "layiso", "Isolate"), (Icon::LayerFreeze, "layfrz", "Freeze")]),
            Icons(&[(Icon::LayerLock, "laylck", "Lock"), (Icon::Bulb, "layon", "Turn All Layers On"), (Icon::Unlock, "layulk", "Unlock")]),
            Small(&[(Icon::MakeCurrent, "laymcur", "Make Current"), (Icon::LayerMatch, "laymch", "Match Layer"), (Icon::LayerPrev, "layerp", "Previous")]),
        ],
    },
    Panel {
        name: "Block",
        items: &[
            Large((Icon::Insert, "insert", "Insert")),
            Small(&[(Icon::BlockCreate, "block", "Create"), (Icon::BlockEdit, "bedit", "Edit"), (Icon::EditAttributes, "eattedit", "Edit Attributes")]),
        ],
    },
    Panel { name: "Properties", items: &[Large((Icon::MatchProp, "matchprop", "Match Properties"))] },
    Panel {
        name: "Groups",
        items: &[Large((Icon::Group, "group", "Group")), Icons(&[(Icon::Ungroup, "ungroup", "Ungroup"), (Icon::GroupEdit, "groupedit", "Group Edit")])],
    },
    Panel {
        name: "Utilities",
        items: &[
            Large((Icon::Measure, "measuregeom", "Measure")),
            Icons(&[(Icon::QuickSelect, "qselect", "Quick Select"), (Icon::SelectAll, "selectall", "Select All"), (Icon::Calculator, "quickcalc", "QuickCalc")]),
        ],
    },
    Panel {
        name: "Clipboard",
        items: &[Large((Icon::Paste, "pasteclip", "Paste")), Icons(&[(Icon::Cut, "cutclip", "Cut"), (Icon::ClipCopy, "copyclip", "Copy Clip")])],
    },
];

/// A saved workspace without the setting shows the bar.
pub fn shown_by_default() -> bool {
    true
}

/// The bar's height: the buttons' area and the panel names under it.
pub const HEIGHT: f32 = 98.0;
const TITLE_H: f32 = 20.0;
const LARGE_W: f32 = 52.0;
const LARGE_ICON: f32 = 30.0;
const SMALL_ICON: f32 = 18.0;
const ROW_H: f32 = 24.0;
const ICON_BTN: f32 = 24.0;
const PAD: f32 = 6.0;

fn small_width(cmds: &[Cmd]) -> f32 {
    let longest = cmds.iter().map(|c| crate::i18n::t(c.2).chars().count()).max().unwrap_or(0) as f32;
    SMALL_ICON + 10.0 + longest * 7.2
}

/// A large button is wide enough for its longest word, so a label only ever breaks between words.
fn large_width(cmd: &Cmd) -> f32 {
    let longest = crate::i18n::t(cmd.2).split_whitespace().map(|w| w.chars().count()).max().unwrap_or(0) as f32;
    (longest * 7.4 + 12.0).max(LARGE_W)
}

fn item_width(item: &Item) -> f32 {
    match item {
        Large(c) => large_width(c),
        Small(cmds) => small_width(cmds),
        Icons(_) => ICON_BTN + 4.0,
    }
}

/// The width a panel needs.
pub fn panel_width(p: &Panel) -> f32 {
    let items: f32 = p.items.iter().map(item_width).sum();
    let names = crate::i18n::t(p.name).chars().count() as f32 * 7.5 + 20.0;
    (items + PAD * (p.items.len() as f32 + 1.0)).max(names)
}

/// The Home bar, when shown and a drawing is open.
pub fn show(app: &mut CadApp, ui: &mut egui::Ui) {
    let t = Tokens::get();
    let mut clicked: Option<&'static str> = None;
    egui::Panel::top("cc_home_bar").exact_size(HEIGHT).frame(egui::Frame::NONE.fill(t.chrome)).show(ui, |ui| {
        let full = ui.max_rect();
        let total: f32 = PANELS.iter().map(panel_width).sum();
        egui::ScrollArea::horizontal().id_salt("home_bar_scroll").show(ui, |ui| {
            let (area, _) = ui.allocate_exact_size(vec2(total.max(full.width()), HEIGHT), Sense::hover());
            let mut x = area.left();
            for p in PANELS {
                let w = panel_width(p);
                let r = Rect::from_min_size(pos2(x, area.top()), vec2(w, HEIGHT));
                if let Some(c) = panel(ui, p, r) {
                    clicked = Some(c);
                }
                x += w;
            }
        });
    });
    if let Some(c) = clicked {
        app.start(c);
    }
}

/// One panel in `r`: its buttons, its name along the bottom and a divider on its right.
fn panel(ui: &mut egui::Ui, p: &Panel, r: Rect) -> Option<&'static str> {
    let t = Tokens::get();
    let painter = ui.painter().clone();
    let title = Rect::from_min_max(pos2(r.left(), r.bottom() - TITLE_H), r.max);
    painter.rect_filled(title, 0.0, t.chrome_dark);
    painter.text(title.center(), Align2::CENTER_CENTER, crate::i18n::t(p.name), FontId::proportional(12.5), t.text_dim);
    painter.line_segment([pos2(r.right() - 0.5, r.top() + 4.0), pos2(r.right() - 0.5, r.bottom() - 4.0)], Stroke::new(1.0, t.border));
    let body = Rect::from_min_max(r.min + vec2(0.0, 3.0), pos2(r.right(), title.top() - 2.0));
    let mut x = body.left() + PAD;
    let mut clicked = None;
    for item in p.items {
        let w = item_width(item);
        let col = Rect::from_min_size(pos2(x, body.top()), vec2(w, body.height()));
        let hit = match item {
            Large(c) => large(ui, *c, col),
            Small(cmds) => column(ui, cmds, col, true),
            Icons(cmds) => column(ui, cmds, col, false),
        };
        if hit.is_some() {
            clicked = hit;
        }
        x += w + PAD;
    }
    clicked
}

/// A button's hover and focus look, its accessible name and its tooltip; `Some(command)` when clicked.
fn button(ui: &mut egui::Ui, rect: Rect, cmd: Cmd) -> (egui::Response, bool) {
    let t = Tokens::get();
    let resp = ui.interact(rect, ui.scope_id().with(("home", cmd.1)), Sense::click());
    if resp.hovered() || resp.has_focus() {
        ui.painter().rect_filled(rect, 3.0, t.control_hover.gamma_multiply(0.6));
    }
    if resp.has_focus() {
        ui.painter().rect_stroke(rect.shrink(1.0), 3.0, Stroke::new(1.0, t.accent), egui::StrokeKind::Inside);
    }
    icons::describe_control(ui, &resp, cmd.2, None, false);
    let resp = resp.on_hover_text(format!("{} ({})", crate::i18n::t(cmd.2), cmd.1.to_ascii_uppercase()));
    let clicked = resp.clicked();
    (resp, clicked)
}

fn large(ui: &mut egui::Ui, cmd: Cmd, col: Rect) -> Option<&'static str> {
    let t = Tokens::get();
    let (_, clicked) = button(ui, col, cmd);
    let icon = Rect::from_center_size(pos2(col.center().x, col.top() + 4.0 + LARGE_ICON / 2.0), vec2(LARGE_ICON, LARGE_ICON));
    icons::paint(ui.painter(), icon, cmd.0, false);
    // The label under the icon, on two lines when it is two words that don't fit on one.
    let label = crate::i18n::t(cmd.2);
    let font = FontId::proportional(12.0);
    let galley = ui.painter().layout(label.to_string(), font, t.text, col.width() - 2.0);
    ui.painter().galley(pos2(col.center().x - galley.size().x / 2.0, icon.bottom() + 4.0), galley, t.text);
    clicked.then_some(cmd.1)
}

fn column(ui: &mut egui::Ui, cmds: &[Cmd], col: Rect, labels: bool) -> Option<&'static str> {
    let t = Tokens::get();
    let mut clicked = None;
    let gap = ((col.height() - ROW_H * 3.0) / 2.0).max(0.0);
    for (i, cmd) in cmds.iter().enumerate() {
        let y = col.top() + i as f32 * (ROW_H + gap);
        let rect = Rect::from_min_size(pos2(col.left(), y), vec2(col.width(), ROW_H));
        let (_, hit) = button(ui, rect, *cmd);
        let icon = Rect::from_center_size(pos2(rect.left() + 3.0 + SMALL_ICON / 2.0, rect.center().y), vec2(SMALL_ICON, SMALL_ICON));
        icons::paint(ui.painter(), icon, cmd.0, false);
        if labels {
            ui.painter().text(pos2(icon.right() + 6.0, rect.center().y), Align2::LEFT_CENTER, crate::i18n::t(cmd.2), FontId::proportional(13.0), t.text);
        }
        if hit {
            clicked = Some(cmd.1);
        }
    }
    clicked
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every button names a command the app knows (an engine command, alias or the app's own).
    #[test]
    fn every_button_starts_a_known_command() {
        let mut missing = Vec::new();
        for p in PANELS {
            for item in p.items {
                let cmds: Vec<Cmd> = match item {
                    Large(c) => vec![*c],
                    Small(cs) | Icons(cs) => cs.to_vec(),
                };
                for (_, id, _) in cmds {
                    let known = cadcraft_engine::cmd::find_command(&cadcraft_engine::cmd::resolve_alias(id)).is_some()
                        || crate::menus::is_ui_command(id)
                        || matches!(id, "layer" | "qselect" | "quickcalc" | "block" | "bedit" | "eattedit");
                    if !known {
                        missing.push(id);
                    }
                }
            }
        }
        assert!(missing.is_empty(), "unknown commands: {missing:?}");
    }
}
