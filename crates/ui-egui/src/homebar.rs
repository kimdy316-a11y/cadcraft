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
    /// A column of up to three icon-only split buttons: each row's arrow lists its commands, the
    /// one picked last shows and runs from the button.
    Splits(&'static [&'static [Cmd]]),
    /// The current layer drop-down over two rows of layer buttons.
    LayerStack,
    /// The colour, lineweight and linetype drop-downs.
    PropsStack,
    /// A column of up to three rows: style drop-downs, a search field, a row of buttons.
    Rows(&'static [Row]),
}

/// One row of an [`Item::Rows`] column.
#[derive(Debug)]
pub enum Row {
    Combo(Combo),
    /// A search field with its placeholder.
    Field(&'static str),
    /// Buttons side by side, icon and label (an empty label shows the icon only).
    Buttons(&'static [Cmd]),
}

/// What a ribbon drop-down lists and sets.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Combo {
    /// The current text style (TEXTSTYLE).
    TextStyle,
    /// The current text height (TEXTSIZE).
    TextHeight,
    /// The current dimension style (DIMSTYLE).
    DimStyle,
    /// The layer new dimensions go on (DIMLAYER: Use Current or a layer).
    DimLayer,
    /// The current multileader style (CMLEADERSTYLE).
    MLeaderStyle,
    /// The layer new multileaders go on (Use Current).
    LeaderLayer,
    /// The current table style (CTABLESTYLE).
    TableStyle,
    /// The drawing's named views.
    NamedView,
    /// What Export saves.
    ExportWhat,
    /// The page setup Export uses.
    ExportSetup,
}

pub struct Panel {
    pub name: &'static str,
    pub items: &'static [Item],
}

use Item::{Icons, Large, LayerStack, PropsStack, Rows, Small, Splits};

pub const PANELS: &[Panel] = &[
    Panel {
        name: "Draw",
        items: &[
            Large((Icon::Line, "line", "Line")),
            Large((Icon::Polyline, "pline", "Polyline")),
            Large((Icon::Circle, "circle", "Circle")),
            Large((Icon::Arc, "arc", "Arc")),
            Splits(&[
                &[(Icon::Rectangle, "rectang", "Rectangle"), (Icon::Polygon, "polygon", "Polygon")],
                &[
                    (Icon::EllipseCenter, "ellipse.center", "Center"),
                    (Icon::Ellipse, "ellipse.axis", "Axis, End"),
                    (Icon::EllipseArc, "ellipse.arc", "Elliptical Arc"),
                ],
                &[(Icon::Hatch, "hatch", "Hatch")],
            ]),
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
    Panel { name: "Layers", items: &[Large((Icon::LayerProps, "layer", "Layer Properties")), LayerStack] },
    Panel {
        name: "Block",
        items: &[
            Large((Icon::Insert, "insert", "Insert")),
            Small(&[
                (Icon::BlockCreate, "block", "Create"),
                (Icon::BlockEdit, "bedit", "Edit"),
                (Icon::EditAttributes, "eattedit", "Edit Attributes"),
            ]),
        ],
    },
    Panel { name: "Properties", items: &[Large((Icon::MatchProp, "matchprop", "Match Properties")), PropsStack] },
    Panel {
        name: "Groups",
        items: &[
            Large((Icon::Group, "group", "Group")),
            Icons(&[(Icon::Ungroup, "ungroup", "Ungroup"), (Icon::GroupEdit, "groupedit", "Group Edit")]),
        ],
    },
    Panel {
        name: "Utilities",
        items: &[
            Large((Icon::Measure, "measuregeom", "Measure")),
            Icons(&[
                (Icon::QuickSelect, "qselect", "Quick Select"),
                (Icon::SelectAll, "selectall", "Select All"),
                (Icon::Calculator, "quickcalc", "QuickCalc"),
            ]),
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
const LARGE_W: f32 = 42.0;
const LARGE_ICON: f32 = 30.0;
const SMALL_ICON: f32 = 18.0;
const ROW_H: f32 = 24.0;
const ICON_BTN: f32 = 24.0;
const PAD: f32 = 4.0;
/// Small buttons' labels.
const SMALL_FONT: f32 = 12.0;
/// A column of drop-down rows.
const ROWS_W: f32 = 230.0;

/// How wide `text` is drawn at `size` points, in the interface's own fonts (Korean and Chinese
/// glyphs are wider than Latin ones).
fn text_w(ui: &egui::Ui, text: &str, size: f32) -> f32 {
    ui.painter().layout_no_wrap(text.to_string(), FontId::proportional(size), egui::Color32::WHITE).size().x
}

fn small_width(ui: &egui::Ui, labels: &[&str]) -> f32 {
    let longest = labels.iter().map(|l| text_w(ui, crate::i18n::t(l), SMALL_FONT)).fold(0.0, f32::max);
    SMALL_ICON + 9.0 + longest
}

/// A large button is wide enough for its longest word, so a label only ever breaks between words,
/// and wider still when it would take more than two lines under the icon.
fn large_width(ui: &egui::Ui, label: &str) -> f32 {
    let text = crate::i18n::t(label);
    let longest = text.split_whitespace().map(|w| text_w(ui, w, 12.0)).fold(0.0, f32::max);
    let mut w = (longest + 8.0).max(LARGE_W);
    let whole = text_w(ui, text, 12.0) + 8.0;
    while w < whole {
        let rows = ui.painter().layout(text.to_string(), FontId::proportional(12.0), egui::Color32::WHITE, w - 2.0).rows.len();
        if rows <= 2 {
            break;
        }
        w += 4.0;
    }
    w
}

/// How much room a panel gets. When the window is too narrow for every panel at full size, the
/// panels shrink from the right, a step at a time, as the classic ribbon does: small buttons lose
/// their labels, then large buttons become small ones, then a panel folds into one button that
/// opens it below the bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Fit {
    Full,
    /// Small buttons show their icons only.
    Compact,
    /// Large buttons are icon buttons too.
    Mini,
    /// One button with the panel's name.
    Folded,
}

/// What a panel shows at a [`Fit`], left to right.
#[derive(Clone, Debug)]
enum Shown {
    Large(Cmd),
    Small(Vec<Cmd>),
    Icons(Vec<Cmd>),
    Splits(Vec<&'static [Cmd]>),
    LayerStack,
    PropsStack,
    Rows(&'static [Row]),
    /// The folded panel's button: its first command's icon over the panel's name.
    Folded(Icon),
}

/// The first command icon of a panel (the folded button shows it).
fn panel_icon(p: &Panel) -> Icon {
    p.items
        .iter()
        .find_map(|i| match i {
            Large(c) => Some(c.0),
            Small(cmds) | Icons(cmds) => cmds.first().map(|c| c.0),
            Splits(rows) => rows.first().and_then(|r| r.first()).map(|c| c.0),
            LayerStack | PropsStack | Rows(_) => None,
        })
        .unwrap_or(Icon::Properties)
}

/// Large buttons turned into icons stack three to a column.
fn flush(out: &mut Vec<Shown>, pending: &mut Vec<Cmd>) {
    for chunk in pending.chunks(3) {
        out.push(Shown::Icons(chunk.to_vec()));
    }
    pending.clear();
}

fn shown(p: &Panel, fit: Fit) -> Vec<Shown> {
    if fit == Fit::Folded {
        return vec![Shown::Folded(panel_icon(p))];
    }
    let mut out = Vec::new();
    let mut pending: Vec<Cmd> = Vec::new();
    for item in p.items {
        if let Large(c) = item
            && fit >= Fit::Mini
        {
            pending.push(*c);
            continue;
        }
        flush(&mut out, &mut pending);
        out.push(match item {
            Large(c) => Shown::Large(*c),
            Small(cmds) if fit >= Fit::Compact => Shown::Icons(cmds.to_vec()),
            Small(cmds) => Shown::Small(cmds.to_vec()),
            Icons(cmds) => Shown::Icons(cmds.to_vec()),
            Splits(rows) => Shown::Splits(rows.to_vec()),
            LayerStack => Shown::LayerStack,
            PropsStack => Shown::PropsStack,
            Rows(rows) => Shown::Rows(rows),
        });
    }
    flush(&mut out, &mut pending);
    out
}

fn shown_width(ui: &egui::Ui, item: &Shown, name: &str) -> f32 {
    match item {
        Shown::Large(c) => large_width(ui, c.2),
        Shown::Small(cmds) => small_width(ui, &cmds.iter().map(|c| c.2).collect::<Vec<_>>()),
        Shown::Icons(_) => ICON_BTN + 2.0,
        Shown::Splits(_) => ICON_BTN + SPLIT_ARROW_W + 2.0,
        Shown::LayerStack => crate::homebar_props::LAYER_W.max(4.0 * (ICON_BTN + 2.0) + 4.0 + small_width(ui, &["Make Current", "Match Layer"])),
        Shown::PropsStack => crate::homebar_props::PROPS_W,
        Shown::Rows(_) => ROWS_W,
        Shown::Folded(_) => large_width(ui, name) + 8.0,
    }
}

/// The width a panel needs at `fit`.
pub fn panel_width_at(ui: &egui::Ui, p: &Panel, fit: Fit) -> f32 {
    let items = shown(p, fit);
    let sum: f32 = items.iter().map(|i| shown_width(ui, i, p.name)).sum();
    let names = text_w(ui, crate::i18n::t(p.name), 12.5) + 20.0;
    (sum + PAD * (items.len() as f32 + 1.0)).max(names)
}

/// The width a panel needs at full size.
pub fn panel_width(ui: &egui::Ui, p: &Panel) -> f32 {
    panel_width_at(ui, p, Fit::Full)
}

/// How each panel fits in `width`: full size while they all fit, else shrunk from the right as
/// the classic ribbon does. The panels after the four drawing panels go first, each losing its
/// labels and then folding into a button; then Draw, Modify, Annotation and Layers lose their
/// labels, then their large buttons, and last they fold too.
pub fn fits(ui: &egui::Ui, width: f32) -> Vec<Fit> {
    fits_for(ui, PANELS, 4, width)
}

/// [`fits`] for a tab's `panels`, the first `keep` of them keeping their size longest.
pub fn fits_for(ui: &egui::Ui, panels: &[Panel], keep: usize, width: f32) -> Vec<Fit> {
    let n = panels.len();
    let keep = keep.min(n);
    let right: Vec<usize> = (keep..n).rev().collect();
    let left: Vec<usize> = (0..keep).rev().collect();
    let plan: Vec<(usize, Fit)> = right
        .iter()
        .flat_map(|&i| [(i, Fit::Compact), (i, Fit::Folded)])
        .chain(left.iter().map(|&i| (i, Fit::Compact)))
        .chain(left.iter().map(|&i| (i, Fit::Mini)))
        .chain(left.iter().map(|&i| (i, Fit::Folded)))
        .collect();
    let mut fits = vec![Fit::Full; n];
    let mut widths: Vec<f32> = panels.iter().map(|p| panel_width_at(ui, p, Fit::Full)).collect();
    for (i, step) in plan {
        if widths.iter().sum::<f32>() <= width {
            break;
        }
        if let (Some(f), Some(w), Some(p)) = (fits.get_mut(i), widths.get_mut(i), panels.get(i)) {
            let narrower = panel_width_at(ui, p, step);
            if narrower < *w {
                *f = step;
                *w = narrower;
            }
        }
    }
    fits
}

/// The Home bar, when shown and a drawing is open; while the Block Editor is open, the Block
/// Editor's own bar in its place, as AutoCAD's ribbon shows its Block Editor tab.
pub fn show(app: &mut CadApp, ui: &mut egui::Ui) {
    let t = Tokens::get();
    if crate::canvas::blockedit::editing(app).is_some() {
        egui::Panel::top("cc_home_bar").exact_size(HEIGHT).frame(egui::Frame::NONE.fill(t.chrome)).show(ui, |ui| editor_bar(app, ui));
        return;
    }
    // A Test Block window: AutoCAD's Test Block tab, Close Test Block.
    if let Some(block) = app.session.state().ok().and_then(|st| st.test_block.clone()) {
        egui::Panel::top("cc_home_bar").exact_size(HEIGHT).frame(egui::Frame::NONE.fill(t.chrome)).show(ui, |ui| test_bar(app, ui, &block));
        return;
    }
    // Hatches selected: the Hatch Editor tab holds the bar's place while they are.
    if crate::hatcheditor::active(app) {
        crate::hatcheditor::show(app, ui, HEIGHT);
        return;
    }
    // Text typed in place: the Text Editor tab holds the bar's place until it closes.
    if crate::mtext_editor::ribbon::active(app) {
        crate::mtext_editor::ribbon::show(app, ui, HEIGHT);
        return;
    }
    // HATCH running: the Hatch Creation bar holds the bar's place until it ends.
    if crate::hatchbar::active(app) {
        crate::hatchbar::show(app, ui, HEIGHT);
        return;
    }
    let mut clicked: Option<&'static str> = None;
    // The tab picked in the tab row: Home's panels, or another tab's.
    let panels = crate::ribbon_tabs::panels(app).unwrap_or(PANELS);
    let data = crate::homebar_props::read(app);
    let mut changes = Vec::new();
    let flyout_id = egui::Id::unique("home_bar_flyout");
    let mut flyout: Option<usize> = ui.ctx().data(|d| d.get_temp(flyout_id)).flatten();
    let mut bar_bottom = 0.0;
    let mut folded_rects: Vec<(usize, Rect)> = Vec::new();
    egui::Panel::top("cc_home_bar").exact_size(HEIGHT).frame(egui::Frame::NONE.fill(t.chrome)).show(ui, |ui| {
        let full = ui.max_rect();
        bar_bottom = full.bottom();
        let fits = if std::ptr::eq(panels, PANELS) { fits(ui, full.width()) } else { fits_for(ui, panels, 0, full.width()) };
        let widths: Vec<f32> = panels.iter().zip(&fits).map(|(p, f)| panel_width_at(ui, p, *f)).collect();
        let total: f32 = widths.iter().sum();
        egui::ScrollArea::horizontal().id_salt("home_bar_scroll").show(ui, |ui| {
            let (area, _) = ui.allocate_exact_size(vec2(total.max(full.width()), HEIGHT), Sense::hover());
            let mut x = area.left();
            for (i, ((p, fit), w)) in panels.iter().zip(&fits).zip(&widths).enumerate() {
                let r = Rect::from_min_size(pos2(x, area.top()), vec2(*w, HEIGHT));
                match panel(ui, p, *fit, r, &data, &mut changes) {
                    Some(FOLDED) => flyout = if flyout == Some(i) { None } else { Some(i) },
                    Some(c) => clicked = Some(c),
                    None => {}
                }
                if *fit == Fit::Folded {
                    folded_rects.push((i, r));
                }
                x += w;
            }
        });
    });
    flyout = show_flyout(ui, panels, (flyout, &folded_rects), bar_bottom, &data, &mut changes, &mut clicked);
    ui.ctx().data_mut(|d| d.insert_temp(flyout_id, flyout));
    if let Some(c) = clicked {
        app.start(c);
    }
    for c in changes {
        crate::homebar_props::apply(app, &data, c);
    }
}

/// A panel's frame in `r`: its name along the bottom and a divider on its right; the area left
/// for its buttons.
fn frame(ui: &egui::Ui, name: &str, r: Rect) -> Rect {
    let t = Tokens::get();
    let painter = ui.painter();
    let title = Rect::from_min_max(pos2(r.left(), r.bottom() - TITLE_H), r.max);
    painter.rect_filled(title, 0.0, t.chrome_dark);
    painter.text(title.center(), Align2::CENTER_CENTER, crate::i18n::t(name), FontId::proportional(12.5), t.text_dim);
    painter.line_segment([pos2(r.right() - 0.5, r.top() + 4.0), pos2(r.right() - 0.5, r.bottom() - 4.0)], Stroke::new(1.0, t.border));
    Rect::from_min_max(r.min + vec2(0.0, 3.0), pos2(r.right(), title.top() - 2.0))
}

/// A folded panel, opened: the whole panel below its button, until a command starts or the
/// pointer presses elsewhere. Returns the panel still open.
fn show_flyout(
    ui: &egui::Ui,
    panels: &'static [Panel],
    (open, folded): (Option<usize>, &[(usize, Rect)]),
    bar_bottom: f32,
    data: &crate::homebar_props::BarData,
    changes: &mut Vec<crate::homebar_props::Change>,
    clicked: &mut Option<&'static str>,
) -> Option<usize> {
    let t = Tokens::get();
    let i = open?;
    // The window grew and the panel unfolded: nothing to open.
    let (p, at) = panels.get(i).zip(folded.iter().find(|(j, _)| *j == i).map(|(_, r)| *r))?;
    let w = panel_width(ui, p);
    let area = egui::Area::new(egui::Id::unique("home_bar_flyout_area")).order(egui::Order::Foreground).fixed_pos(pos2(at.left(), bar_bottom)).show(
        ui.ctx(),
        |ui| {
            egui::Frame::NONE.fill(t.chrome).stroke(Stroke::new(1.0, t.border)).show(ui, |ui| {
                let (r, _) = ui.allocate_exact_size(vec2(w, HEIGHT), Sense::hover());
                if let Some(c) = panel(ui, p, Fit::Full, r, data, changes) {
                    *clicked = Some(c);
                }
            });
        },
    );
    let away = ui.ctx().input(|inp| inp.pointer.any_pressed())
        && ui.ctx().pointer_interact_pos().is_some_and(|pos| !area.response.rect.contains(pos) && !at.contains(pos));
    (clicked.is_none() && !away && changes.is_empty()).then_some(i)
}

/// What [`panel`] returns when the folded panel's button was clicked.
const FOLDED: &str = "\u{0}folded";

/// One panel in `r` at `fit`: its buttons, its name along the bottom and a divider on its right.
fn panel(
    ui: &mut egui::Ui,
    p: &Panel,
    fit: Fit,
    r: Rect,
    data: &crate::homebar_props::BarData,
    changes: &mut Vec<crate::homebar_props::Change>,
) -> Option<&'static str> {
    let body = frame(ui, p.name, r);
    let mut x = body.left() + PAD;
    let mut clicked = None;
    for item in shown(p, fit) {
        let w = shown_width(ui, &item, p.name);
        let col = Rect::from_min_size(pos2(x, body.top()), vec2(w, body.height()));
        let hit = match &item {
            Shown::Large(c) => large(ui, *c, col),
            Shown::Small(cmds) => column(ui, cmds, col, true),
            Shown::Icons(cmds) => column(ui, cmds, col, false),
            Shown::Splits(rows) => split_column(ui, rows, col),
            Shown::LayerStack => {
                let mut hit = None;
                crate::homebar_props::layer_stack(ui, data, col, changes, &mut hit);
                hit
            }
            Shown::PropsStack => {
                crate::homebar_props::props_stack(ui, data, col, changes);
                None
            }
            Shown::Rows(rows) => crate::ribbon_rows::rows(ui, rows, col, data, changes),
            Shown::Folded(icon) => folded(ui, *icon, p.name, col).then_some(FOLDED),
        };
        if hit.is_some() {
            clicked = hit;
        }
        x += w + PAD;
    }
    clicked
}

/// A folded panel's button: its icon over its name and a small arrow; true when clicked.
fn folded(ui: &mut egui::Ui, icon: Icon, name: &'static str, col: Rect) -> bool {
    let t = Tokens::get();
    let (_, clicked) = button(ui, col, (icon, name, name));
    let ir = Rect::from_center_size(pos2(col.center().x, col.top() + 4.0 + LARGE_ICON / 2.0), vec2(LARGE_ICON, LARGE_ICON));
    icons::paint(ui.painter(), ir, icon, false);
    let galley = ui.painter().layout(crate::i18n::t(name).to_string(), FontId::proportional(12.0), t.text, col.width() - 2.0);
    let top = ir.bottom() + 3.0;
    let h = galley.size().y;
    ui.painter().galley(pos2(col.center().x - galley.size().x / 2.0, top), galley, t.text);
    // The arrow under the name says it opens.
    let y = top + h + 5.0;
    let c = col.center().x;
    ui.painter().add(egui::Shape::convex_polygon(vec![pos2(c - 4.0, y - 2.0), pos2(c + 4.0, y - 2.0), pos2(c, y + 2.0)], t.text_dim, Stroke::NONE));
    clicked
}

/// A button's hover and focus look, its accessible name and its tooltip; `Some(command)` when clicked.
fn button(ui: &mut egui::Ui, rect: Rect, cmd: Cmd) -> (egui::Response, bool) {
    let t = Tokens::get();
    // A command CADCraft does not run yet is shown greyed and does nothing, as AutoCAD greys
    // what does not apply.
    let enabled = crate::ribbon_tabs::runs(cmd.1);
    let resp = ui.interact(rect, ui.scope_id().with(("home", cmd.1, cmd.2)), if enabled { Sense::click() } else { Sense::hover() });
    if enabled && (resp.hovered() || resp.has_focus()) {
        ui.painter().rect_filled(rect, 3.0, t.control_hover.gamma_multiply(0.6));
    }
    if resp.has_focus() {
        ui.painter().rect_stroke(rect.shrink(1.0), 3.0, Stroke::new(1.0, t.accent), egui::StrokeKind::Inside);
    }
    icons::describe_control(ui, &resp, cmd.2, None, false);
    let resp = resp.on_hover_text(format!("{} ({})", crate::i18n::t(cmd.2), cmd.1.to_ascii_uppercase()));
    let clicked = enabled && resp.clicked();
    (resp, clicked)
}

fn large(ui: &mut egui::Ui, cmd: Cmd, col: Rect) -> Option<&'static str> {
    let t = Tokens::get();
    let (_, clicked) = button(ui, col, cmd);
    let enabled = crate::ribbon_tabs::runs(cmd.1);
    let color = if enabled { t.text } else { t.text_dim.gamma_multiply(0.6) };
    let icon = Rect::from_center_size(pos2(col.center().x, col.top() + 4.0 + LARGE_ICON / 2.0), vec2(LARGE_ICON, LARGE_ICON));
    icons::paint(ui.painter(), icon, cmd.0, !enabled);
    // The label under the icon, on two lines when it is two words that don't fit on one.
    let label = crate::i18n::t(cmd.2);
    let font = FontId::proportional(12.0);
    let galley = ui.painter().layout(label.to_string(), font, color, col.width() - 2.0);
    ui.painter().galley(pos2(col.center().x - galley.size().x / 2.0, icon.bottom() + 4.0), galley, color);
    clicked.then_some(cmd.1)
}

/// An icon-only button in `rect`; true when clicked.
pub(crate) fn icon_button(ui: &mut egui::Ui, rect: Rect, cmd: Cmd) -> bool {
    let (_, hit) = button(ui, rect, cmd);
    icons::paint(ui.painter(), Rect::from_center_size(rect.center(), vec2(SMALL_ICON, SMALL_ICON)), cmd.0, false);
    hit
}

/// A small button in `rect`, icon and label; true when clicked.
pub(crate) fn labelled_button(ui: &mut egui::Ui, rect: Rect, cmd: Cmd) -> bool {
    let t = Tokens::get();
    let (_, hit) = button(ui, rect, cmd);
    let icon = Rect::from_center_size(pos2(rect.left() + 3.0 + SMALL_ICON / 2.0, rect.center().y), vec2(SMALL_ICON, SMALL_ICON));
    icons::paint(ui.painter(), icon, cmd.0, false);
    ui.painter().text(
        pos2(icon.right() + 5.0, rect.center().y),
        Align2::LEFT_CENTER,
        crate::i18n::t(cmd.2),
        FontId::proportional(SMALL_FONT),
        t.text,
    );
    hit
}

fn column(ui: &mut egui::Ui, cmds: &[Cmd], col: Rect, labels: bool) -> Option<&'static str> {
    let t = Tokens::get();
    let mut clicked = None;
    let gap = ((col.height() - ROW_H * 3.0) / 2.0).max(0.0);
    for (i, cmd) in cmds.iter().enumerate() {
        let y = col.top() + i as f32 * (ROW_H + gap);
        let rect = Rect::from_min_size(pos2(col.left(), y), vec2(col.width(), ROW_H));
        let (_, hit) = button(ui, rect, *cmd);
        let enabled = crate::ribbon_tabs::runs(cmd.1);
        let icon = Rect::from_center_size(pos2(rect.left() + 3.0 + SMALL_ICON / 2.0, rect.center().y), vec2(SMALL_ICON, SMALL_ICON));
        icons::paint(ui.painter(), icon, cmd.0, !enabled);
        if labels {
            let color = if enabled { t.text } else { t.text_dim.gamma_multiply(0.6) };
            ui.painter().text(
                pos2(icon.right() + 5.0, rect.center().y),
                Align2::LEFT_CENTER,
                crate::i18n::t(cmd.2),
                FontId::proportional(SMALL_FONT),
                color,
            );
        }
        if hit {
            clicked = Some(cmd.1);
        }
    }
    clicked
}

/// The width of a split button's arrow part.
const SPLIT_ARROW_W: f32 = 13.0;

/// A column of split buttons in `col`: each row's button runs the command last picked from its
/// list (the first at the start), its arrow opens the list. The command to start, if any.
fn split_column(ui: &mut egui::Ui, rows: &[&'static [Cmd]], col: Rect) -> Option<&'static str> {
    let t = Tokens::get();
    let mut clicked = None;
    let gap = ((col.height() - ROW_H * 3.0) / 2.0).max(0.0);
    for (i, row) in rows.iter().enumerate() {
        let Some(first) = row.first() else { continue };
        let memory = egui::Id::unique(("home_split", first.1));
        let chosen = ui.ctx().data(|d| d.get_temp::<usize>(memory)).unwrap_or(0).min(row.len() - 1);
        let cmd = row[chosen];
        let y = col.top() + i as f32 * (ROW_H + gap);
        let main = Rect::from_min_size(pos2(col.left(), y), vec2(ICON_BTN + 2.0, ROW_H));
        let (_, hit) = button(ui, main, cmd);
        let icon = Rect::from_center_size(pos2(main.left() + 3.0 + SMALL_ICON / 2.0, main.center().y), vec2(SMALL_ICON, SMALL_ICON));
        icons::paint(ui.painter(), icon, cmd.0, false);
        if hit {
            clicked = Some(cmd.1);
        }
        if row.len() < 2 {
            continue;
        }
        // The arrow: the row's commands, each with its icon and name.
        let arrow = Rect::from_min_size(pos2(main.right(), y), vec2(SPLIT_ARROW_W, ROW_H));
        let resp = ui.interact(arrow, ui.scope_id().with(("home_split_arrow", first.1)), Sense::click());
        if resp.hovered() || resp.has_focus() {
            ui.painter().rect_filled(arrow, 3.0, t.control_hover.gamma_multiply(0.6));
        }
        let c = arrow.center();
        ui.painter().add(egui::Shape::convex_polygon(
            vec![pos2(c.x - 3.5, c.y - 1.5), pos2(c.x + 3.5, c.y - 1.5), pos2(c.x, c.y + 2.5)],
            t.text_dim,
            Stroke::NONE,
        ));
        let name = format!("{} {}", crate::i18n::t(cmd.2), crate::i18n::t("options"));
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
        egui::Popup::from_toggle_button_response(&resp).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            ui.set_min_width(170.0);
            for (j, alt) in row.iter().enumerate() {
                let (r, item) = ui.allocate_exact_size(vec2(ui.available_width().max(170.0), 26.0), Sense::click());
                if item.hovered() || j == chosen {
                    ui.painter().rect_filled(r, 2.0, if item.hovered() { t.control_hover } else { t.control_hover.gamma_multiply(0.4) });
                }
                let ir = Rect::from_center_size(pos2(r.left() + 6.0 + SMALL_ICON / 2.0, r.center().y), vec2(SMALL_ICON, SMALL_ICON));
                icons::paint(ui.painter(), ir, alt.0, false);
                let label = crate::i18n::t(alt.2).to_string();
                ui.painter().text(pos2(ir.right() + 8.0, r.center().y), Align2::LEFT_CENTER, &label, FontId::proportional(SMALL_FONT + 0.5), t.text);
                item.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
                if item.clicked() {
                    ui.ctx().data_mut(|d| d.insert_temp(memory, j));
                    clicked = Some(alt.1);
                    ui.close();
                }
            }
        });
    }
    clicked
}

/// What a Block Editor bar button does.
#[derive(Clone, Debug, PartialEq)]
enum Act {
    /// Start a command as typed (its prompts follow).
    Start(&'static str),
    /// Run a command at once with no parameters.
    Run(&'static str),
    /// An authoring palette tool.
    Tool(crate::authoring::Does),
    ToggleAuthoring,
    ToggleBvmode,
    SetState(String),
}

/// A Block Editor bar button in `rect`, big (icon over label) or small (icon, label beside);
/// dimmed and inert when not `enabled`, filled while `selected`. Whether it was clicked.
#[allow(clippy::too_many_arguments)]
fn tool(ui: &mut egui::Ui, rect: Rect, icon: Icon, label: &str, tip: &str, enabled: bool, selected: bool, big: bool) -> bool {
    let t = Tokens::get();
    let resp = ui.interact(rect, ui.scope_id().with(("editor", label)), if enabled { Sense::click() } else { Sense::hover() });
    if selected {
        ui.painter().rect_filled(rect, 3.0, t.tab_active);
    } else if enabled && (resp.hovered() || resp.has_focus()) {
        ui.painter().rect_filled(rect, 3.0, t.control_hover.gamma_multiply(0.6));
    }
    let text = crate::i18n::t(label);
    let color = if enabled { t.text } else { t.text_dim.gamma_multiply(0.7) };
    if big {
        let ir = Rect::from_center_size(pos2(rect.center().x, rect.top() + 4.0 + LARGE_ICON / 2.0), vec2(LARGE_ICON, LARGE_ICON));
        icons::paint(ui.painter(), ir, icon, !enabled);
        let galley = ui.painter().layout(text.to_string(), FontId::proportional(12.0), color, rect.width() - 2.0);
        ui.painter().galley(pos2(rect.center().x - galley.size().x / 2.0, ir.bottom() + 4.0), galley, color);
    } else {
        let ir = Rect::from_center_size(pos2(rect.left() + 3.0 + SMALL_ICON / 2.0, rect.center().y), vec2(SMALL_ICON, SMALL_ICON));
        icons::paint(ui.painter(), ir, icon, !enabled);
        ui.painter().text(pos2(ir.right() + 6.0, rect.center().y), Align2::LEFT_CENTER, text, FontId::proportional(13.0), color);
    }
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, enabled, selected, text));
    let resp = resp.on_hover_text(crate::i18n::t(tip));
    enabled && resp.clicked()
}

/// The Block Editor's bar: Open/Save, Manage, Action Parameters, Visibility and Close, as
/// AutoCAD's Block Editor tab arranges them.
/// The Test Block window's bar: the block tested, and Close Test Block (closes the window, back
/// to the Block Editor; nothing done here is kept).
fn test_bar(app: &mut CadApp, ui: &mut egui::Ui, block: &str) {
    let t = Tokens::get();
    let full = ui.max_rect();
    let label = block.to_string();
    let name_w = text_w(ui, &label, 13.0).max(text_w(ui, crate::i18n::t("Test Block"), 12.5)) + 24.0;
    let r = Rect::from_min_size(full.min, vec2(name_w, HEIGHT));
    let body = frame(ui, "Test Block", r);
    ui.painter().text(body.center(), Align2::CENTER_CENTER, &label, FontId::proportional(13.0), t.accent);
    let w = large_width(ui, "Close Test Block");
    let b = Rect::from_min_size(pos2(r.right() + PAD, full.top() + 3.0), vec2(w, HEIGHT - TITLE_H - 5.0));
    let close = tool(ui, b, Icon::Close, "Close Test Block", "Close the Test Block window and go back to the Block Editor", true, false, true);
    frame(ui, "Close", Rect::from_min_max(pos2(r.right(), full.top()), pos2(b.right() + PAD, full.top() + HEIGHT)));
    if close {
        app.request_close(None);
    }
}

fn editor_bar(app: &mut CadApp, ui: &mut egui::Ui) {
    let Some((name, unsaved)) = crate::canvas::blockedit::editing(app) else { return };
    let t = Tokens::get();
    let current = name == cadcraft_engine::blockedit::CURRENT_DRAWING;
    let vis = crate::canvas::blockedit::states(app, ui.ctx());
    let has_vis = vis.is_some();
    let bvmode = app.session.settings.bvmode;
    let full = ui.max_rect();
    let mut act: Option<Act> = None;
    let mut x = full.left();
    let body_h = HEIGHT - TITLE_H - 5.0;
    let big = |ui: &mut egui::Ui, x: &mut f32, icon: Icon, label: &str, tip: &str, enabled: bool, selected: bool, a: Act, act: &mut Option<Act>| {
        let w = large_width(ui, label);
        let r = Rect::from_min_size(pos2(*x, full.top() + 3.0), vec2(w, body_h));
        if tool(ui, r, icon, label, tip, enabled, selected, true) {
            *act = Some(a);
        }
        *x += w + PAD;
    };
    // The block being edited and whether it has changes not saved yet.
    let label = if unsaved { format!("{name} \u{25cf}") } else { name.clone() };
    let name_w = text_w(ui, &label, 13.0).max(text_w(ui, crate::i18n::t("Block Editor"), 12.5)) + 24.0;
    let r = Rect::from_min_size(pos2(x, full.top()), vec2(name_w, HEIGHT));
    let body = frame(ui, "Block Editor", r);
    ui.painter().text(body.center(), Align2::CENTER_CENTER, &label, FontId::proportional(13.0), if unsaved { t.warn } else { t.accent });
    x = r.right();
    // Open/Save.
    let start = x;
    x += PAD;
    big(ui, &mut x, Icon::BlockEdit, "Edit Block", "Edit another block (BEDIT)", true, false, Act::Start("bedit"), &mut act);
    big(ui, &mut x, Icon::Save, "Save Block", "Save the block (BSAVE)", unsaved, false, Act::Run("bsave"), &mut act);
    big(ui, &mut x, Icon::SaveAs, "Save Block As", "Save the block under another name (BSAVEAS)", !current, false, Act::Start("bsaveas"), &mut act);
    big(
        ui,
        &mut x,
        Icon::Preview,
        "Test Block",
        "Try the block's grips in a Test Block window (BTESTBLOCK)",
        !current,
        false,
        Act::Run("btestblock"),
        &mut act,
    );
    frame(ui, "Open/Save", Rect::from_min_max(pos2(start, full.top()), pos2(x, full.top() + HEIGHT)));
    // Manage.
    let start = x;
    x += PAD;
    big(
        ui,
        &mut x,
        Icon::Blocks,
        "Authoring Palettes",
        "Show or hide the Block Authoring Palettes",
        true,
        app.ui.show_authoring,
        Act::ToggleAuthoring,
        &mut act,
    );
    frame(ui, "Manage", Rect::from_min_max(pos2(start, full.top()), pos2(x, full.top() + HEIGHT)));
    // Action Parameters.
    let start = x;
    x += PAD;
    use crate::authoring::Does;
    big(ui, &mut x, Icon::Point, "Point", "Add a point parameter (BPARAMETER)", !current, false, Act::Tool(Does::Parameter("pOint")), &mut act);
    big(
        ui,
        &mut x,
        Icon::DimLinear,
        "Linear",
        "Add a linear parameter (BPARAMETER)",
        !current,
        false,
        Act::Tool(Does::Parameter("Linear")),
        &mut act,
    );
    big(ui, &mut x, Icon::Move, "Move", "Add a move action (BACTION)", !current, false, Act::Tool(Does::Action("Move")), &mut act);
    big(ui, &mut x, Icon::Stretch, "Stretch", "Add a stretch action (BACTION)", !current, false, Act::Tool(Does::Action("sTretch")), &mut act);
    big(ui, &mut x, Icon::AttDef, "Attribute Definition", "Define an attribute (ATTDEF)", !current, false, Act::Start("attdef"), &mut act);
    frame(ui, "Action Parameters", Rect::from_min_max(pos2(start, full.top()), pos2(x, full.top() + HEIGHT)));
    // Visibility.
    let start = x;
    x += PAD;
    big(ui, &mut x, Icon::Bulb, "Visibility States", "Manage the visibility states (BVSTATE)", has_vis, false, Act::Start("bvstate"), &mut act);
    let col_w = (small_width(ui, &["Make Visible"]) + small_width(ui, &["Make Invisible"])).max(small_width(ui, &["Visibility Mode"])).max(180.0);
    // Three rows of 22 points fit the panel: the list, the two buttons, the mode.
    let row_h = 22.0;
    let combo = Rect::from_min_size(pos2(x, full.top() + 3.0), vec2(col_w, row_h));
    ui.scope_builder(egui::UiBuilder::new().max_rect(combo), |ui| {
        ui.add_enabled_ui(has_vis, |ui| {
            let shown = vis.as_ref().map_or_else(|| crate::i18n::t("(no visibility states)").to_string(), |v| v.current.clone());
            let resp = egui::ComboBox::from_id_salt("block_editor_state").selected_text(shown).width(col_w - 4.0).show_ui(ui, |ui| {
                if let Some(v) = &vis {
                    for n in &v.names {
                        if ui.selectable_label(*n == v.current, n.as_str()).clicked() && *n != v.current {
                            act = Some(Act::SetState(n.clone()));
                        }
                    }
                }
            });
            resp.response.on_hover_text(crate::tl!("The visibility state the editor shows"));
        });
    });
    let rows: [(Icon, &str, &str, bool, Act); 3] = [
        (Icon::Bulb, "Make Visible", "Show objects in this visibility state (BVSHOW)", false, Act::Start("bvshow")),
        (Icon::BulbOff, "Make Invisible", "Hide objects in this visibility state (BVHIDE)", false, Act::Start("bvhide")),
        (Icon::LayerIso, "Visibility Mode", "Show the objects this visibility state hides, dimmed (BVMODE)", bvmode, Act::ToggleBvmode),
    ];
    // Under the list: Make Visible and Make Invisible side by side, then Visibility Mode.
    for (i, (icon, label, tip, selected, a)) in rows.into_iter().enumerate() {
        let r = if i < 2 {
            Rect::from_min_size(pos2(x + i as f32 * col_w / 2.0, combo.bottom() + 2.0), vec2(col_w / 2.0, row_h))
        } else {
            Rect::from_min_size(pos2(x, combo.bottom() + 4.0 + row_h), vec2(col_w, row_h))
        };
        if tool(ui, r, icon, label, tip, has_vis, selected, false) {
            act = Some(a);
        }
    }
    x += col_w + PAD;
    frame(ui, "Visibility", Rect::from_min_max(pos2(start, full.top()), pos2(x, full.top() + HEIGHT)));
    // Close.
    let start = x;
    x += PAD;
    big(ui, &mut x, Icon::Close, "Close Block Editor", "Close the Block Editor (BCLOSE)", true, false, Act::Start("bclose"), &mut act);
    frame(ui, "Close", Rect::from_min_max(pos2(start, full.top()), pos2(x, full.top() + HEIGHT)));
    match act {
        Some(Act::Start(c)) => app.start(c),
        Some(Act::Run(c)) => {
            let _ = app.run(c, serde_json::json!({}));
        }
        Some(Act::Tool(d)) => crate::authoring::run(app, d),
        Some(Act::ToggleAuthoring) => app.ui.show_authoring = !app.ui.show_authoring,
        Some(Act::ToggleBvmode) => {
            let _ = app.run("setvar", serde_json::json!({ "name": "BVMODE", "value": i32::from(!bvmode) }));
        }
        Some(Act::SetState(n)) => {
            let _ = app.run("bvstate", serde_json::json!({ "set": n }));
        }
        None => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every button names a command the app knows (an engine command, alias or the app's own);
    /// on the other tabs, a button that doesn't is one the ribbon greys, and every greyed one is
    /// really unknown.
    #[test]
    fn every_button_starts_a_known_command() {
        let mut missing = Vec::new();
        let mut greyed_but_known = Vec::new();
        let tabs = [
            PANELS,
            crate::ribbon_tabs::INSERT,
            crate::ribbon_tabs::ANNOTATE,
            crate::ribbon_tabs::VIEW,
            crate::ribbon_tabs::MANAGE,
            crate::ribbon_tabs::OUTPUT,
            crate::ribbon_tabs::LAYOUT,
        ];
        for p in tabs.iter().flat_map(|t| t.iter()) {
            for item in p.items {
                let cmds: Vec<Cmd> = match item {
                    Large(c) => vec![*c],
                    Small(cs) | Icons(cs) => cs.to_vec(),
                    Splits(rows) => rows.iter().flat_map(|r| r.iter().copied()).collect(),
                    LayerStack => ["layoff", "layiso", "layfrz", "laylck", "laymcur", "layon", "layulk", "layerp", "laymch"]
                        .into_iter()
                        .map(|id| (Icon::LayerProps, id, id))
                        .collect(),
                    PropsStack => Vec::new(),
                    Rows(rows) => rows.iter().flat_map(|r| if let Row::Buttons(cs) = r { cs.to_vec() } else { Vec::new() }).collect(),
                };
                for (_, id, _) in cmds {
                    let known = cadcraft_engine::cmd::find_command(&cadcraft_engine::cmd::resolve_alias(id)).is_some()
                        || crate::menus::is_ui_command(id)
                        || matches!(id, "layer" | "qselect" | "quickcalc" | "block" | "bedit" | "eattedit");
                    let greyed = !crate::ribbon_tabs::runs(id);
                    if !known && !greyed {
                        missing.push(id);
                    }
                    if known && greyed {
                        greyed_but_known.push(id);
                    }
                }
            }
        }
        assert!(missing.is_empty(), "unknown commands: {missing:?}");
        assert!(greyed_but_known.is_empty(), "greyed though CADCraft runs them: {greyed_but_known:?}");
    }
}
