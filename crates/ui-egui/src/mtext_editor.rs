//! The in-place MTEXT editor, as AutoCAD edits text: while MTEXT (or a multileader) asks for its
//! text, the text is typed on the drawing at its location and size, on a light box with a width
//! tab over its top-left corner and a grip at its bottom-right; the ribbon shows the Text Editor
//! tab ([`ribbon`]) with the formatting (font, height, bold, italic, underline, overline, colour,
//! alignment, lists, symbols) and Close Text Editor, and the Ruler there shows the ruler for the
//! paragraph's indents and tab stops. The text and its formats live in the engine's
//! [`cadcraft_engine::mtext_edit::Formatted`]; this file only draws and forwards edits. TEXTEDIT
//! (and so a double-click) on an existing MTEXT opens it here with its contents (#842).

use std::sync::Arc;

use cadcraft_engine::mtext_edit::{CharFmt, Flag, Formatted, ListStyle, MTextColor, ParaAlign, TabKind};
use egui::text::{CCursor, CCursorRange, LayoutJob};
use egui::{Align2, Color32, FontId, Rect, Sense, Shape, Stroke, TextFormat, pos2, vec2};

use crate::CadApp;
use crate::theme::Tokens;

/// The ribbon's Text Editor tab while text is edited in place.
pub mod ribbon;
/// Stacked fractions and tolerances: AutoStack, the lightning menu and Stack Properties.
mod stack;

/// The text is shown at its own size in the drawing, as AutoCAD shows it, within these.
const SHOWN_MIN_PX: f32 = 6.0;
const SHOWN_MAX_PX: f32 = 600.0;
/// Families the font list offers besides the one set in the text.
const FAMILIES: [&str; 6] = ["Arial", "Times New Roman", "Courier New", "Verdana", "Georgia", "Calibri"];
/// The standard colours (ACI 1..=7) of the colour menu.
const SWATCHES: [u16; 7] = [1, 2, 3, 4, 5, 6, 7];
/// Ruler snap, in text heights.
const SNAP: f64 = 0.25;
/// The in-place box: the width tab's height over its top-left corner, its fill and edge (the
/// light box AutoCAD edits text on, the text in black on it).
const TAB_H: f32 = 13.0;
const BOX_FILL: Color32 = Color32::from_gray(214);
const BOX_EDGE: Color32 = Color32::from_gray(150);
const BOX_TEXT: Color32 = Color32::BLACK;

/// The width tab over the box's top-left corner: a light key with a left and a right arrow.
fn width_tab(p: &egui::Painter, r: Rect) {
    p.rect_filled(r, 1.0, Color32::from_gray(222));
    p.rect_stroke(r, 1.0, Stroke::new(1.0, BOX_EDGE), egui::StrokeKind::Inside);
    let (c, s) = (r.center(), r.height() * 0.28);
    let dark = Color32::from_gray(90);
    p.add(Shape::convex_polygon(vec![pos2(c.x - 1.5, c.y - s), pos2(c.x - 1.5, c.y + s), pos2(c.x - 1.5 - s * 1.6, c.y)], dark, Stroke::NONE));
    p.add(Shape::convex_polygon(vec![pos2(c.x + 1.5, c.y - s), pos2(c.x + 1.5 + s * 1.6, c.y), pos2(c.x + 1.5, c.y + s)], dark, Stroke::NONE));
}

/// The resize grip in the box's bottom-right corner: two short diagonal strokes.
fn grip(p: &egui::Painter, r: Rect) {
    let c = r.right_bottom() - vec2(2.0, 2.0);
    for d in [5.0, 9.0] {
        p.line_segment([pos2(c.x - d, c.y), pos2(c.x, c.y - d)], Stroke::new(1.0, Color32::from_gray(130)));
    }
}

/// A box as wide as its longest line (and the caret), for a text without a set width.
fn fitted_width(ui: &egui::Ui, st: &State, px: f32) -> f32 {
    // Kept codes count as what they show (a stack as its wider part, a dimension's value as
    // the value), never as their placeholder characters, which no font has.
    let shown: String = st
        .fmt
        .text()
        .chars()
        .map(|c| match atom_shown(&st.fmt, c, st.measured.as_deref()) {
            Some(Shown::Text(t)) => t,
            Some(Shown::Stack(s)) => (if s.upper.chars().count() >= s.lower.chars().count() { s.upper } else { s.lower }) + " ",
            None if st.fmt.atom(c).is_some() => " ".into(),
            None => c.to_string(),
        })
        .collect();
    let widest = shown
        .split('\n')
        .map(|line| ui.fonts_mut(|f| f.layout_no_wrap(line.to_string(), FontId::proportional(px), BOX_TEXT).size().x))
        .fold(0.0, f32::max);
    widest + px * 0.6 + 10.0
}

/// Keep the actual diameter character in editable text even without optional fonts.
/// This original circle-and-slash rasterizer is a last fallback, after installed fonts.
pub(crate) fn install_diameter_glyph(ctx: &egui::Context) {
    ctx.add_glyph_rasterizer(egui::GlyphRasterizer::new("cadcraft::diameter", |request| {
        if request.cluster != "⌀" || !request.font_size_px.is_finite() || !(1.0..=1024.0).contains(&request.font_size_px) {
            return None;
        }
        let size = request.font_size_px;
        let side = (size * 0.8).ceil() as usize + 2;
        let center = vec2(1.0 + size * 0.4, 1.0 + size * 0.4);
        let radius = size * 0.3;
        let half_stroke = (size * 0.05).max(1.0) * 0.5;
        let start = center + vec2(-radius, radius);
        let segment = vec2(2.0 * radius, -2.0 * radius);
        let mut pixels = Vec::with_capacity(side * side);
        for y in 0..side {
            for x in 0..side {
                let point = vec2(x as f32 + 0.5, y as f32 + 0.5);
                let ring_distance = ((point - center).length() - radius).abs();
                let along = ((point - start).dot(segment) / segment.length_sq()).clamp(0.0, 1.0);
                let slash_distance = (point - (start + segment * along)).length();
                let alpha = ((half_stroke + 0.5 - ring_distance.min(slash_distance)).clamp(0.0, 1.0) * 255.0).round() as u8;
                pixels.push(Color32::from_white_alpha(alpha));
            }
        }
        Some(egui::RasterizedGlyph {
            bitmap: egui::GlyphBitmap {
                image: egui::ColorImage::new([side, side], pixels),
                offset_px: vec2(0.0, -size * 0.8 - 1.0),
                is_color: false,
            },
            advance_px: size * 0.85 + 2.0,
        })
    }));
}

#[derive(Clone)]
struct State {
    fmt: Formatted,
    /// Format of the next typed character when nothing is selected.
    typing: CharFmt,
    /// Caret the `typing` format was set for.
    typing_at: usize,
    /// The ribbon's Close Text Editor was clicked: the editor finishes on its next pass.
    close: bool,
    /// The ribbon's Ruler is on: the ruler shows over the box.
    ruler: bool,
    /// The box's size on screen last pass, to place it by its attachment point.
    box_size: Option<egui::Vec2>,
    /// Selection (characters) of the last frame, for toolbar actions of this one.
    sel: (usize, usize),
    /// A caret position to set on the text box in the next frame (after a toolbar insertion).
    caret: Option<usize>,
    /// The text box has had keyboard focus: it takes it once when the editor opens, so typing
    /// goes into the text, not to the command line.
    focused: bool,
    /// Esc was pressed: the Unsaved Changes question is open.
    asking: bool,
    /// The MTEXT the state was made for (its insertion point and contents when it opened): a
    /// state kept for another one is not reused, so one MTEXT's text never goes to the next.
    target: Option<(cadcraft_engine::geom::Vec3, String)>,
    /// A dimension's measured value, shown where its text has `<>` (an atom of the text).
    measured: Option<String>,
    /// Text size new stacks get, in percent (Stack Properties' saved defaults).
    stack_size: u32,
    /// The Stack Properties dialog, while it is open.
    stack_dialog: Option<stack::Dialog>,
    /// The stack AutoStack made last: its lightning button stays while typing goes on after it.
    last_stack: Option<usize>,
    /// The colour the text is drawn in: the object's (black for white, on the light box).
    ink: Color32,
}

/// The colour of the text being edited, as AutoCAD shows it in its editor: the object's colour
/// (its layer's when ByLayer), white as black on the light box; a new text, the current colour.
fn ink(app: &CadApp) -> Color32 {
    use cadcraft_engine::doc::color::Color;
    let Ok(d) = app.session.doc() else { return BOX_TEXT };
    let handle = app.session.text_editor().and_then(|e| cadcraft_engine::doc::Handle::parse_hex(&e.key));
    let common = handle.and_then(|h| d.entity(h)).map_or_else(|| app.session.current_common(), |e| e.common.clone());
    let color = match common.color {
        Color::ByLayer => d.layer(&common.layer).map_or(Color::Index(7), |l| l.color),
        c => c,
    };
    let rgb = match color {
        Color::Index(i) if i != 7 => cadcraft_color::aci_rgb(i),
        Color::True(rgb) => rgb,
        _ => return BOX_TEXT,
    };
    Color32::from_rgb(rgb.0, rgb.1, rgb.2)
}

fn state_id() -> egui::Id {
    egui::Id::unique("mtext_editor_state")
}

fn edit_id() -> egui::Id {
    egui::Id::unique("mtext_editor_text")
}

/// The ACI index or true colour as a screen colour.
fn color32(c: MTextColor) -> Color32 {
    let rgb = match c {
        MTextColor::Aci(v) => cadcraft_color::aci_rgb(u8::try_from(v).unwrap_or(7)),
        MTextColor::Rgb(v) => cadcraft_color::Rgb((v >> 16) as u8, (v >> 8) as u8, v as u8),
    };
    Color32::from_rgb(rgb.0, rgb.1, rgb.2)
}

/// A run's screen colour: `default` (the theme's text) when it has no inline colour or is ByLayer.
fn run_color32(c: Option<MTextColor>, default: Color32) -> Color32 {
    match c {
        None | Some(MTextColor::Aci(256)) => default,
        Some(c) => color32(c),
    }
}

/// Whether the editor is open: a command edits an MTEXT in place and asks for its text.
pub fn open(app: &CadApp) -> bool {
    app.session.editing_mtext().is_some() && app.session.current_prompt().is_some_and(|p| p.accept.text && !p.accept.point)
}

/// Show the editor while MTEXT, or TEXTEDIT on an MTEXT, collects its text; clears its state
/// when neither is running.
pub fn show(app: &mut CadApp, ctx: &egui::Context) {
    let mtext = app.session.editing_mtext();
    let asking = app.session.current_prompt().is_some_and(|p| p.accept.text && !p.accept.point);
    let (Some(mt), true) = (mtext, asking) else {
        ctx.data_mut(|d| d.remove::<State>(state_id()));
        return;
    };
    let t = Tokens::get();
    let (rect, scale) = app.canvas.xf.map_or((ctx.content_rect(), 20.0), |x| (x.rect, x.scale.max(1e-6)));
    let target = (mt.insert, mt.contents.clone());
    let kept = ctx.data_mut(|d| d.get_temp::<State>(state_id())).filter(|st| st.target.as_ref() == Some(&target));
    let mut st = kept.unwrap_or_else(|| {
        // An existing MTEXT (TEXTEDIT) starts with its contents and their formats.
        let mut fmt = if mt.contents.is_empty() { Formatted::default() } else { Formatted::from_contents_with_height(&mt.contents, Some(mt.height)) };
        if let Some(f) = app.session.doc().ok().and_then(|d| d.text_style(&mt.style).map(|s| s.font.clone())) {
            // A family name, not a font file (`txt.shx`, `arial.ttf`).
            if !f.is_empty() && !f.contains('.') {
                fmt.base_font = f;
            }
        }
        // A dimension's text shows its measured value where `<>` stands (or alone), as one
        // field, as AutoCAD shows it.
        let measured = match app.session.text_editor().map(|e| e.kind) {
            Some(cadcraft_engine::EditorKind::Dimension { measured }) => Some(measured),
            _ => None,
        };
        if measured.is_some() {
            let chars: Vec<char> = fmt.text().chars().collect();
            if let Some(i) = chars.windows(2).position(|w| w == ['<', '>']) {
                fmt.replace_with_atom(i..i + 2, "<>");
            }
        }
        // An existing text opens with the caret at its end; a dimension's before its text, so
        // what is typed goes in front of the value, as in AutoCAD.
        let caret = if measured.is_some() { Some(0) } else { (!fmt.is_empty()).then(|| fmt.len()) };
        State {
            fmt,
            typing: CharFmt::default(),
            typing_at: 0,
            close: false,
            ruler: false,
            box_size: None,
            sel: (0, 0),
            caret,
            focused: false,
            asking: false,
            target: Some(target.clone()),
            measured,
            stack_size: 70,
            stack_dialog: None,
            last_stack: None,
            ink: BOX_TEXT,
        }
    });
    st.stack_size = stack::default_size(app);
    let base_h = if mt.height > 0.0 { mt.height } else { 0.2 };
    let px = ((base_h * scale) as f32).clamp(SHOWN_MIN_PX, SHOWN_MAX_PX);
    st.ink = ink(app);
    let width = if mt.width > 0.0 { ((mt.width * scale) as f32).clamp(280.0, rect.width().max(280.0) * 0.9) } else { 380.0 };
    // The box's top-left corner on screen, so the box sits at the text's attachment point (a
    // multileader's text left-middle at the end of its landing); its size is last pass's.
    // Rotation is ignored while editing.
    let code = usize::from(mt.attach.clamp(1, 9) - 1);
    let (col, row) = ((code % 3) as f32, (code / 3) as f32);
    let size = st.box_size.unwrap_or(vec2(width.min(60.0), px * 1.3 + 2.0));
    let at = app.canvas.xf.map_or(rect.center(), |x| x.to_screen(cadcraft_geom::Vec2::new(mt.insert.x, mt.insert.y)));
    let at = at - vec2(col * size.x / 2.0, row * size.y / 2.0);
    let max_x = (rect.right() - size.x - 8.0).max(rect.left());
    let pos = pos2(at.x.clamp(rect.left(), max_x), at.y.clamp(rect.top() + TAB_H, (rect.bottom() - 40.0).max(rect.top() + TAB_H)));
    // In place, as AutoCAD edits text: the text at the drawing's size on a light box at its
    // location, a width tab over the box's top-left corner and a grip at its bottom-right; the
    // formatting is in the ribbon's Text Editor tab ([`ribbon`]).
    let mut done = if std::mem::take(&mut st.close) { Done::Ok } else { Done::No };
    // Under a dialog it opened (Stack Properties, the Unsaved Changes question).
    let order = if st.stack_dialog.is_some() || st.asking { egui::Order::Middle } else { egui::Order::Foreground };
    let area = egui::Area::new(egui::Id::unique("mtext_editor_area")).order(order).fixed_pos(pos2(pos.x, pos.y - TAB_H)).show(ctx, |ui| {
        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
        let fitted = if mt.width > 0.0 { width } else { fitted_width(ui, &st, px) };
        if st.ruler {
            ruler(ui, &mut st, px, fitted.max(120.0), base_h);
        } else {
            let (tab, _) = ui.allocate_exact_size(vec2(26.0, TAB_H), Sense::hover());
            width_tab(ui.painter(), tab);
        }
        let inner = egui::Frame::NONE.fill(BOX_FILL).stroke(Stroke::new(1.0, BOX_EDGE)).show(ui, |ui| {
            ui.set_width(fitted);
            text_box(ui, &mut st, base_h, px, fitted, &t);
        });
        grip(ui.painter(), inner.response.rect);
        st.box_size = Some(inner.response.rect.size());
    });
    // Esc or Ctrl+Enter while a shortcut is being recorded is the recorder's.
    let recording = crate::keys::recording(ctx);
    let leader = app.session.running.as_ref().is_some_and(|r| r.id == "mleader");
    // A click on the drawing outside the box ends the editing and keeps the text, as AutoCAD's
    // does (counted from the frame after the editor opened, not the click that opened it).
    let outside = st.focused
        && ctx.input(|i| {
            i.pointer.primary_pressed()
                && i.pointer.interact_pos().is_some_and(|p| !area.response.rect.expand(4.0).contains(p) && app.canvas.xf.is_some_and(|x| x.rect.contains(p)))
        })
        // On the drawing itself, not on a menu or a window over it.
        && ctx.input(|i| i.pointer.interact_pos()).and_then(|p| ctx.layer_id_at(p)).is_none_or(|l| l.order == egui::Order::Background);
    if let Some(mut d) = st.stack_dialog.take() {
        // Stack Properties takes the keys (its Esc is its Cancel) while it is open.
        if stack::dialog(app, ctx, &mut st.fmt, &mut d) {
            st.stack_dialog = Some(d);
        } else {
            // Closed: typing goes back into the text.
            st.focused = false;
        }
    } else if st.asking {
        // The question's own answer; Esc there is Cancel (back to the text).
        done = unsaved_question(app, ctx, &mut st);
    } else if !recording && crate::framework::escape_pressed(ctx) {
        // Esc with text typed, or on a leader (which can go without text), asks whether to keep
        // it, unless the choice was made for always.
        let worth = leader || !st.fmt.is_empty() && st.fmt.to_contents() != mt.contents;
        done = match (worth, app.ui.mtext_escape) {
            (false, _) | (true, Some(false)) => Done::Cancel,
            (true, Some(true)) => Done::Ok,
            (true, None) => {
                st.asking = true;
                Done::No
            }
        };
    } else if !recording && ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::Enter)) || outside {
        done = Done::Ok;
    }
    match done {
        Done::No => {
            ctx.data_mut(|d| d.insert_temp(state_id(), st));
        }
        Done::Ok => {
            ctx.data_mut(|d| d.remove::<State>(state_id()));
            // The editor holds the whole contents: one input, then Enter ends MTEXT's text entry.
            // Emptied while editing an existing MTEXT: it keeps its text (Enter), as TEXTEDIT
            // keeps it for an empty answer, and for one left unchanged (no undo step).
            let textedit = app.session.running.as_ref().is_some_and(|r| r.id == "textedit");
            let contents = st.fmt.to_contents();
            let unchanged = textedit && Formatted::leaves_unchanged(&mt.contents, Some(mt.height), &contents);
            if !st.fmt.is_empty() && !unchanged {
                let _ = app.session.input(cadcraft_engine::Input::Text(contents));
            } else if textedit || leader {
                // A leader kept without text: Enter places it with none.
                let _ = app.session.input(cadcraft_engine::Input::Enter);
            }
            if app.session.running.as_ref().is_some_and(|r| r.id == "mtext") {
                let _ = app.session.input(cadcraft_engine::Input::Enter);
            }
        }
        Done::Cancel => {
            ctx.data_mut(|d| d.remove::<State>(state_id()));
            app.session.cancel();
        }
    }
}

/// The Unsaved Changes question after Esc ([`crate::line_editor::unsaved_changes`]): Yes keeps
/// the text (a leader is placed even without any), No drops it and ends the command, Cancel goes
/// back to the text.
fn unsaved_question(app: &mut CadApp, ctx: &egui::Context, st: &mut State) -> Done {
    use crate::line_editor::Answer;
    match crate::line_editor::unsaved_changes(app, ctx) {
        None => Done::No,
        Some(a) => {
            st.asking = false;
            match a {
                Answer::Yes => Done::Ok,
                Answer::No => Done::Cancel,
                Answer::Back => Done::No,
            }
        }
    }
}

#[derive(PartialEq)]
enum Done {
    No,
    Ok,
    Cancel,
}

/// Change the selected characters' format, or the next typed ones' when nothing is selected.
fn change(st: &mut State, f: impl Fn(&mut CharFmt)) {
    let (a, b) = st.sel;
    if a == b {
        f(&mut st.typing);
    } else {
        st.fmt.edit(a.min(b)..a.max(b), f);
    }
}

fn current(st: &State) -> CharFmt {
    let (a, b) = st.sel;
    if a == b { st.typing.clone() } else { st.fmt.fmt_at(a.min(b)) }
}

fn toggle(st: &mut State, flag: Flag) {
    let (a, b) = st.sel;
    if a == b {
        let on = !flag_of(&st.typing, flag);
        change(st, |c| set_flag(c, flag, on));
    } else {
        st.fmt.toggle(a.min(b)..a.max(b), flag);
    }
}

fn flag_of(c: &CharFmt, f: Flag) -> bool {
    match f {
        Flag::Bold => c.bold,
        Flag::Italic => c.italic,
        Flag::Underline => c.underline,
        Flag::Overline => c.overline,
    }
}

fn set_flag(c: &mut CharFmt, f: Flag, on: bool) {
    match f {
        Flag::Bold => c.bold = on,
        Flag::Italic => c.italic = on,
        Flag::Underline => c.underline = on,
        Flag::Overline => c.overline = on,
    }
}

/// The paragraph alignment buttons' marks, drawn as lines so they need no font.
enum FormattingIcon {
    Align(ParaAlign),
}

/// Glyph-only MTEXT toolbar button: paints `icon`, exposes `label` as its accessible name and tooltip, and returns whether it was clicked.
fn formatting_button(ui: &mut egui::Ui, icon: FormattingIcon, label: &str, selected: bool) -> bool {
    let response = ui
        .add(egui::Button::new(" ").selected(selected).min_size(vec2(22.0, ui.spacing().interact_size.y)))
        .accessible_name(label)
        .on_hover_text(label);
    let painter = ui.painter();
    let c = response.rect.center();
    let color = if response.enabled() { ui.visuals().text_color() } else { ui.visuals().weak_text_color() };
    let stroke = Stroke::new(1.2, color);
    match icon {
        FormattingIcon::Align(align) => {
            for row in 0..3 {
                let width = if row == 1 && align != ParaAlign::Justify { 8.0 } else { 14.0 };
                let x = match align {
                    ParaAlign::Center => -width / 2.0,
                    ParaAlign::Right => 7.0 - width,
                    _ => -7.0,
                };
                let y = (row as f32 - 1.0) * 4.0;
                painter.line_segment([c + vec2(x, y), c + vec2(x + width, y)], stroke);
            }
        }
    }
    response.clicked()
}

/// The Text Editor tab's height field. It has no visible caption, so the AccessKit label carries
/// the meaning of its hover tooltip; a tooltip alone leaves an unnamed spin button.
fn height_field(ui: &mut egui::Ui, height: &mut f64, base_h: f64) -> bool {
    ui.add(egui::DragValue::new(height).speed(base_h * 0.02).range(base_h * 0.05..=base_h * 50.0).max_decimals(4))
        .on_hover_text(crate::tl!("Text height"))
        .accessible_name(crate::tl!("Text height"))
        .changed()
}

fn insert(st: &mut State, s: &str) {
    let (a, b) = (st.sel.0.min(st.sel.1), st.sel.0.max(st.sel.1));
    let chars: Vec<char> = st.fmt.text().chars().collect();
    let new: String = chars.iter().take(a).chain(s.chars().collect::<Vec<_>>().iter()).chain(chars.iter().skip(b)).collect();
    if st.fmt.set_text(&new, &st.typing.clone()) {
        let at = a + s.chars().count();
        st.sel = (at, at);
        st.typing_at = at;
        st.caret = Some(at);
    }
}

/// The ruler: `px` points per text height (`base_h` drawing units); paragraph indents and tab
/// stops are in drawing units, as `\p` codes are.
fn ruler(ui: &mut egui::Ui, st: &mut State, px: f32, width: f32, base_h: f64) {
    let t = Tokens::get();
    let range = st.sel.0.min(st.sel.1)..st.sel.0.max(st.sel.1);
    let p = st.fmt.para(st.fmt.paragraph_of(range.start));
    let (rect, bg) = ui.allocate_exact_size(vec2(width, 20.0), Sense::click());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, t.control);
    let tick = |u: f64| rect.left() + (u as f32) * px;
    let x_of = |v: f64| tick(v / base_h);
    let units = (f64::from(width) / f64::from(px)).floor() as i32;
    for u in 0..=units.clamp(0, 400) {
        let x = tick(f64::from(u));
        let major = u % 5 == 0;
        painter.line_segment([pos2(x, rect.bottom() - if major { 7.0 } else { 3.0 }), pos2(x, rect.bottom())], Stroke::new(1.0, t.text_faint));
        if major && u > 0 {
            painter.text(pos2(x + 2.0, rect.top() + 1.0), Align2::LEFT_TOP, u.to_string(), FontId::proportional(8.0), t.text_faint);
        }
    }
    let to_units = |x: f32| ((f64::from(x - rect.left()) / f64::from(px) / SNAP).round() * SNAP).clamp(0.0, 400.0) * base_h;
    // Tab stops: an L at the stop; a right-click removes one.
    for (pos, _kind) in &p.tabs {
        let x = x_of(*pos);
        painter.add(Shape::line(
            vec![pos2(x, rect.bottom() - 9.0), pos2(x, rect.bottom() - 2.0), pos2(x + 4.0, rect.bottom() - 2.0)],
            Stroke::new(1.5, t.accent),
        ));
    }
    let hover = bg.hover_pos();
    // Indent markers: the first line's above, the left indent's below.
    let first_abs = p.left + p.first;
    let mut drag = None;
    for (k, (u, up)) in [(first_abs, false), (p.left, true)].into_iter().enumerate() {
        let x = x_of(u);
        let y = if up { rect.bottom() - 1.0 } else { rect.top() + 1.0 };
        let dir = if up { -1.0 } else { 1.0 };
        let hit = Rect::from_center_size(pos2(x, y + dir * 4.0), vec2(10.0, 10.0));
        let r = ui.interact(hit, ui.scope_id().with(("mtext_indent", k)), Sense::drag());
        let col = if r.hovered() || r.dragged() { t.accent } else { t.icon };
        painter.add(Shape::convex_polygon(vec![pos2(x - 4.0, y), pos2(x + 4.0, y), pos2(x, y + dir * 8.0)], col, Stroke::NONE));
        if r.dragged()
            && let Some(m) = r.interact_pointer_pos()
        {
            drag = Some((k, to_units(m.x)));
        }
    }
    if let Some((k, u)) = drag {
        if k == 0 {
            st.fmt.set_indents(range.clone(), u - p.left, p.left);
        } else {
            st.fmt.set_indents(range.clone(), p.first, u);
        }
    } else if bg.clicked()
        && let Some(m) = hover
    {
        st.fmt.add_tab(range.clone(), to_units(m.x), TabKind::Left);
    } else if bg.secondary_clicked()
        && let Some(m) = hover
    {
        st.fmt.remove_tab(range, to_units(m.x), 0.6 * base_h);
    }
    bg.on_hover_text(crate::tl!("Click the ruler to add a tab stop, right-click to remove one"));
}

/// MTEXT editor area with the formatted preview; restores a pending caret position before laying text out with `base_h`, `px`, `width` and the theme tokens.
fn text_box(ui: &mut egui::Ui, st: &mut State, base_h: f64, px: f32, width: f32, t: &Tokens) {
    let id = edit_id();
    if let Some(at) = st.caret.take() {
        let mut s = egui::TextEdit::load_state(ui.ctx(), id).unwrap_or_default();
        s.cursor.set_char_range(Some(CCursorRange::one(CCursor::new(at))));
        s.store(ui.ctx(), id);
    }
    let fmt = st.fmt.clone();
    let measured = st.measured.clone();
    // The box is light whatever the theme; the text shows in its own colour on it, as AutoCAD
    // shows it.
    let _ = t;
    let default_color = st.ink;
    let mut layouter = move |ui: &egui::Ui, text: &dyn egui::TextBuffer, wrap: f32| -> Arc<egui::Galley> {
        let mut job = LayoutJob::default();
        job.wrap.max_width = wrap;
        let s = text.as_str();
        let mut run = String::new();
        let mut cur: Option<CharFmt> = None;
        let flush = |job: &mut LayoutJob, run: &mut String, f: &CharFmt| {
            if run.is_empty() {
                return;
            }
            let size = f.height.map_or(px, |h| (px * (h / base_h) as f32).clamp(6.0, 120.0));
            let color = run_color32(f.color, default_color);
            job.append(
                run,
                0.0,
                TextFormat {
                    font_id: FontId::proportional(size),
                    color,
                    italics: f.italic,
                    underline: if f.underline { Stroke::new(1.0, color) } else { Stroke::NONE },
                    // The editor has one weight of each font: bold is shown wider.
                    extra_letter_spacing: if f.bold { size * 0.06 } else { 0.0 },
                    ..TextFormat::default()
                },
            );
            run.clear();
        };
        for (i, c) in s.chars().enumerate() {
            let f = fmt.fmt_at(i);
            // A stack or a dimension's value takes the room it is drawn in later (one space
            // widened to it, so the text keeps one character per atom).
            if let Some(shown) = atom_shown(&fmt, c, measured.as_deref()) {
                if let Some(p) = cur.take() {
                    flush(&mut job, &mut run, &p);
                }
                let size = f.height.map_or(px, |h| (px * (h / base_h) as f32).clamp(6.0, 120.0));
                let font = FontId::proportional(size);
                let w = match &shown {
                    Shown::Stack(st) => stack::width(ui, st, size),
                    Shown::Text(t) => ui.fonts_mut(|fo| fo.layout_no_wrap(t.clone(), font.clone(), Color32::BLACK).size().x),
                };
                let space = ui.fonts_mut(|fo| fo.layout_no_wrap(" ".into(), font.clone(), Color32::BLACK).size().x);
                job.append(" ", (w - space).max(0.0), TextFormat { font_id: font, ..TextFormat::default() });
                continue;
            }
            if cur.as_ref() != Some(&f) {
                if let Some(p) = &cur {
                    flush(&mut job, &mut run, p);
                }
                cur = Some(f);
            }
            // Any other kept code holds its place as a space.
            run.push(if fmt.atom(c).is_some() { ' ' } else { c });
        }
        if let Some(p) = &cur {
            flush(&mut job, &mut run, p);
        }
        ui.fonts_mut(|f| f.layout_job(job))
    };
    let mut buf = st.fmt.text().to_string();
    let out = egui::TextEdit::multiline(&mut buf)
        .id(id)
        .desired_width(width)
        .desired_rows(1)
        .frame(egui::Frame::NONE)
        .text_color(st.ink)
        .margin(egui::Margin::symmetric(3, 1))
        .lock_focus(true)
        .char_limit(cadcraft_engine::mtext_edit::MAX_CHARS)
        .layouter(&mut layouter)
        .show(ui);
    out.response.response.clone().accessible_name(crate::tl!("Text"));
    // On opening, and while the text is empty, the editor takes the focus; a field of the toolbar
    // the user clicked keeps it.
    let free = !crate::framework::widget_has_keyboard(ui.ctx());
    if !out.response.has_focus() && (!st.focused || (buf.is_empty() && st.fmt.is_empty() && free)) {
        out.response.request_focus();
    }
    st.focused = true;
    if out.response.changed() {
        let typing = st.typing.clone();
        st.fmt.set_text(&buf, &typing);
        // AutoStack: a number, `/`, `#` or `^`, a number and then another character stack.
        if let Some(r) = out.cursor_range
            && r.primary.index == r.secondary.index
            && let Some(caret) = stack::autostack(&mut st.fmt, r.primary.index.0, st.stack_size)
        {
            st.caret = Some(caret);
            st.sel = (caret, caret);
            st.last_stack = Some(caret - 2);
        }
    }
    paint_atoms(ui, st, &out, base_h, px);
    if let Some(r) = out.cursor_range {
        let (a, b) = (r.primary.index.0, r.secondary.index.0);
        st.sel = (a, b);
        if a == b {
            if out.response.changed() {
                st.typing_at = a;
            } else if a != st.typing_at {
                // The caret moved: typing continues the formatting of the character before it.
                st.typing = st.fmt.fmt_at(a.saturating_sub(1));
                st.typing_at = a;
            }
        }
    }
}

/// What an atom of the text shows in the box.
enum Shown {
    Stack(stack::Stack),
    Text(String),
}

fn atom_shown(fmt: &Formatted, c: char, measured: Option<&str>) -> Option<Shown> {
    let code = fmt.atom(c)?;
    if code == "<>" {
        return measured.map(|m| Shown::Text(m.to_string()));
    }
    stack::parse(code).map(Shown::Stack)
}

/// Draw the stacks and a dimension's value in the room the layout left for them; a stack next to
/// the caret gets its lightning button (AutoStack options).
fn paint_atoms(ui: &mut egui::Ui, st: &mut State, out: &egui::text_edit::TextEditOutput, base_h: f64, px: f32) {
    let chars: Vec<char> = st.fmt.text().chars().collect();
    let mut dialog = None;
    for (i, c) in chars.iter().enumerate() {
        let Some(shown) = atom_shown(&st.fmt, *c, st.measured.as_deref()) else { continue };
        let f = st.fmt.fmt_at(i);
        let size = f.height.map_or(px, |h| (px * (h / base_h) as f32).clamp(6.0, 120.0));
        // The room laid out for it ends where the next character starts.
        let w = match &shown {
            Shown::Stack(s) => stack::width(ui, s, size),
            Shown::Text(t) => ui.fonts_mut(|fo| fo.layout_no_wrap(t.clone(), FontId::proportional(size), Color32::BLACK).size().x),
        };
        let b = out.galley.pos_from_cursor(CCursor::new(i + 1));
        let r = Rect::from_min_max(out.galley_pos + vec2(b.min.x - w, b.min.y), out.galley_pos + b.max.to_vec2());
        let color = run_color32(f.color, st.ink);
        match shown {
            Shown::Text(t) => {
                // The measured value as a field, shaded as AutoCAD shades it.
                ui.painter().rect_filled(r, 0.0, Color32::from_rgba_unmultiplied(0x80, 0x80, 0xC0, 90));
                ui.painter().text(pos2(r.left(), r.center().y), Align2::LEFT_CENTER, t, FontId::proportional(size), color);
            }
            Shown::Stack(s) => {
                stack::paint(ui.painter(), r, &s, size, color);
                let (lo, hi) = (st.sel.0.min(st.sel.1), st.sel.0.max(st.sel.1));
                let near = if lo == hi { lo == i || lo == i + 1 || st.last_stack == Some(i) } else { lo <= i && i < hi };
                if near && let Some(d) = stack::lightning(ui, &mut st.fmt, i, r) {
                    dialog = Some(d);
                }
            }
        }
    }
    if dialog.is_some() {
        st.stack_dialog = dialog;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cadcraft_engine::Session;
    use egui::accesskit::Role;
    use egui_kittest::Harness;
    use egui_kittest::kittest::{NodeT, Queryable};

    use crate::Services;

    /// A state for a new, empty text.
    fn empty() -> State {
        State {
            fmt: Formatted::default(),
            typing: CharFmt::default(),
            typing_at: 0,
            close: false,
            ruler: false,
            box_size: None,
            sel: (0, 0),
            caret: None,
            focused: false,
            asking: false,
            target: None,
            measured: None,
            stack_size: 70,
            stack_dialog: None,
            last_stack: None,
            ink: BOX_TEXT,
        }
    }

    /// The Text Editor tab over the in-place text box, as the window shows them.
    fn tab_and_box(ctx: impl FnOnce(&egui::Context) + 'static) -> Harness<'static, State> {
        let mut harness = Harness::builder().with_size(vec2(1500.0, 300.0)).with_context_setup(ctx).build_ui_state(
            |ui, state| {
                let full = Rect::from_min_size(ui.max_rect().min, vec2(1500.0, 98.0));
                ui.allocate_rect(full, Sense::hover());
                if ribbon::tab(ui, full, state, &["Standard".to_string()], "Standard", 2.5) {
                    ui.ctx().memory_mut(|m| m.request_focus(edit_id()));
                }
                text_box(ui, state, 2.5, 20.0, 1000.0, &Tokens::get());
            },
            empty(),
        );
        harness.run();
        harness
    }

    /// Symbol ▸ Diameter inserts U+2300 into both the formatted text and `to_contents()`, puts
    /// the caret after it, and leaves no unnamed widget.
    #[test]
    fn diameter_insertion_keeps_real_text_and_renders_without_optional_fonts() {
        let mut harness = tab_and_box(install_diameter_glyph);
        harness.get_by_role_and_label(Role::Button, "Symbol").click();
        harness.run();
        harness.get_by_label_contains("Diameter").click();
        harness.run();
        assert_eq!(harness.state().fmt.text(), "⌀");
        assert_eq!(harness.state().fmt.to_contents(), "⌀");
        assert_eq!(harness.state().sel, (1, 1));
        assert!(harness.unnamed_widgets().is_empty());
    }

    /// With the text empty, a click on the height field keeps the focus there; the editor doesn't
    /// take it back.
    #[test]
    fn an_empty_editor_leaves_the_focus_on_the_height_field() {
        let mut harness = tab_and_box(|_| {});
        assert!(harness.ctx.memory(|m| m.has_focus(edit_id())), "the editor opens with the focus");
        harness.get_by_role_and_label(Role::SpinButton, "Text height").click();
        harness.run();
        harness.run();
        assert!(!harness.ctx.memory(|m| m.has_focus(edit_id())), "the height field keeps the focus");
    }

    /// The Text Editor tab's controls are found by their names under the harness's bundled fonts,
    /// and none is unnamed; Close Text Editor asks the editor to finish.
    #[test]
    fn the_text_editor_tab_names_its_controls_and_closes_the_editor() {
        let mut harness = tab_and_box(|_| {});
        for name in [
            "Bold",
            "Italic",
            "Underline",
            "Overline",
            "Font",
            "Text color",
            "Left",
            "Center",
            "Right",
            "Justify",
            "Bullets and Numbering",
            "Symbol",
            "Ruler",
            "Close Text Editor",
        ] {
            assert!(harness.query_by_label(name).is_some(), "missing semantic control {name}");
        }
        assert!(harness.unnamed_widgets().is_empty(), "unnamed controls: {:?}", harness.unnamed_widgets());
        harness.get_by_label("Close Text Editor").click();
        harness.run();
        assert!(harness.state().close, "Close Text Editor finishes the text");
    }

    /// The height DragValue has no visible caption, so its AccessKit label must be set explicitly.
    /// Bundled fonts only: no system face can mask a missing glyph in the harness.
    #[test]
    fn height_field_is_named_for_accessibility_under_bundled_fonts() {
        let mut harness = Harness::builder().with_size(vec2(360.0, 80.0)).build_ui(|ui| {
            let mut height = 2.5;
            height_field(ui, &mut height, 2.5);
        });
        harness.run();
        let field = harness.get_by_role_and_label(Role::SpinButton, "Text height");
        assert_eq!(field.accesskit_node().label().as_deref(), Some("Text height"));
        assert!(harness.unnamed_widgets().is_empty(), "unnamed controls: {:?}", harness.unnamed_widgets());
    }

    #[test]
    fn editor_opens_only_for_mtext_text_entry_and_finishes_with_formatted_contents() {
        let ctx = egui::Context::default();
        crate::framework::install_headless(&ctx);
        let mut app = CadApp::new(Session::new(), Services::default());
        let frame = |app: &mut CadApp| {
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1200.0, 800.0))), ..Default::default() };
            for _ in 0..2 {
                let mut out = ctx.run_ui(input.clone(), |ui| show(app, ui.ctx()));
                out.textures_delta.clear();
            }
        };
        frame(&mut app);
        assert!(ctx.data_mut(|d| d.get_temp::<State>(state_id())).is_none());
        app.start("mtext");
        assert!(app.session.editing_mtext().is_none(), "no box yet");
        app.session.input(cadcraft_engine::Input::Point(cadcraft_geom::Vec2::new(1.0, 1.0))).unwrap();
        app.session.input(cadcraft_engine::Input::Point(cadcraft_geom::Vec2::new(6.0, 0.0))).unwrap();
        let m = app.session.editing_mtext().expect("box known");
        assert!((m.width - 5.0).abs() < 1e-9, "{}", m.width);
        frame(&mut app);
        let mut st = ctx.data_mut(|d| d.get_temp::<State>(state_id())).expect("editor open");
        st.fmt.set_text("hello", &CharFmt::default());
        st.fmt.toggle(0..5, Flag::Bold);
        let contents = st.fmt.to_contents();
        app.session.input(cadcraft_engine::Input::Text(contents.clone())).unwrap();
        app.session.input(cadcraft_engine::Input::Enter).unwrap();
        let d = app.session.doc().unwrap();
        let found = d.model.iter().any(|e| matches!(&e.kind, cadcraft_engine::doc::EntityKind::MText(m) if m.contents == contents));
        assert!(found, "{contents}");
    }

    /// #842: TEXTEDIT on an existing MTEXT (what a double-click starts) opens it in the editor
    /// with its text and formats; finishing writes the edited contents back to that MTEXT.
    /// TEXTEDIT moving on to another MTEXT between two frames (Enter keeps the first, a point picks
    /// the next) opens the next one with its own text, never the first one's.
    #[test]
    fn textedit_on_the_next_mtext_does_not_keep_the_first_ones_text() {
        let ctx = egui::Context::default();
        crate::framework::install_headless(&ctx);
        let mut app = CadApp::new(Session::new(), Services::default());
        let frame = |app: &mut CadApp| {
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1200.0, 800.0))), ..Default::default() };
            for _ in 0..2 {
                let mut out = ctx.run_ui(input.clone(), |ui| show(app, ui.ctx()));
                out.textures_delta.clear();
            }
        };
        app.run("mtext", serde_json::json!({ "at": [0, 20], "text": "first one", "height": 2.5, "width": 20 })).unwrap();
        app.run("mtext", serde_json::json!({ "at": [0, 60], "text": "second one", "height": 2.5, "width": 20 })).unwrap();
        app.start("textedit");
        app.session.input(cadcraft_engine::Input::Point(cadcraft_geom::Vec2::new(1.0, 19.0))).unwrap();
        frame(&mut app);
        assert_eq!(ctx.data_mut(|d| d.get_temp::<State>(state_id())).expect("editor open").fmt.text(), "first one");
        // Both inputs between two frames: the first MTEXT kept as it is, then the second picked.
        app.session.input(cadcraft_engine::Input::Enter).unwrap();
        app.session.input(cadcraft_engine::Input::Point(cadcraft_geom::Vec2::new(1.0, 59.0))).unwrap();
        assert!(app.session.editing_mtext().is_some_and(|m| m.contents.contains("second")), "TEXTEDIT is on the second MTEXT");
        frame(&mut app);
        assert_eq!(ctx.data_mut(|d| d.get_temp::<State>(state_id())).expect("editor open").fmt.text(), "second one");
    }

    #[test]
    fn textedit_opens_an_existing_mtext_with_its_contents() {
        let ctx = egui::Context::default();
        crate::framework::install_headless(&ctx);
        let mut app = CadApp::new(Session::new(), Services::default());
        let frame = |app: &mut CadApp| {
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1200.0, 800.0))), ..Default::default() };
            for _ in 0..2 {
                let mut out = ctx.run_ui(input.clone(), |ui| show(app, ui.ctx()));
                out.textures_delta.clear();
            }
        };
        app.run("mtext", serde_json::json!({ "at": [0, 20], "text": "{\\fArial|b1;first}\\Psecond", "height": 2.5, "width": 20 })).unwrap();
        let h = app.session.doc().unwrap().model.last().unwrap().handle;
        app.start("textedit");
        let at = cadcraft_geom::Vec2::new(1.0, 19.0);
        app.session.input(cadcraft_engine::Input::Point(at)).unwrap();
        let m = app.session.editing_mtext().expect("an MTEXT to edit");
        assert!(m.contents.contains("second"), "{}", m.contents);
        frame(&mut app);
        let st = ctx.data_mut(|d| d.get_temp::<State>(state_id())).expect("editor open");
        assert_eq!(st.fmt.text(), "first\nsecond");
        assert!(st.fmt.fmt_at(0).bold && !st.fmt.fmt_at(7).bold, "formats kept");
        let mut st = st;
        st.fmt.set_text("first\nsecond\nthird", &CharFmt::default());
        app.session.input(cadcraft_engine::Input::Text(st.fmt.to_contents())).unwrap();
        frame(&mut app);
        assert!(ctx.data_mut(|d| d.get_temp::<State>(state_id())).is_none(), "editor closed");
        match &app.session.doc().unwrap().entity(h).unwrap().kind {
            cadcraft_engine::doc::EntityKind::MText(m) => assert!(m.contents.contains("third") && m.contents.contains("b1"), "{}", m.contents),
            _ => panic!(),
        }
    }

    /// A multileader's text with a relative height code (`\H2x;`) opens in the editor at twice
    /// its text height, so saving it back keeps the bigger letters.
    #[test]
    fn a_relative_height_in_a_multileaders_text_is_kept() {
        let ctx = egui::Context::default();
        crate::framework::install_headless(&ctx);
        let mut app = CadApp::new(Session::new(), Services::default());
        let frame = |app: &mut CadApp| {
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1200.0, 800.0))), ..Default::default() };
            for _ in 0..2 {
                let mut out = ctx.run_ui(input.clone(), |ui| show(app, ui.ctx()));
                out.textures_delta.clear();
            }
        };
        app.run("mleader", serde_json::json!({ "points": [[16, -10], [20, -5]], "text": "{\\H2x;big} small" })).unwrap();
        let (at, height) = app
            .session
            .doc()
            .unwrap()
            .model
            .iter()
            .find_map(|e| {
                if let cadcraft_engine::doc::EntityKind::MLeader(m) = &e.kind { m.text.as_ref().map(|t| (t.insert.xy(), t.height)) } else { None }
            })
            .unwrap();
        app.start("textedit");
        app.session.input(cadcraft_engine::Input::Point(at + cadcraft_geom::Vec2::new(0.5, -0.05))).unwrap();
        assert!(app.session.editing_mtext().is_some(), "the multileader's text is being edited");
        frame(&mut app);
        let st = ctx.data_mut(|d| d.get_temp::<State>(state_id())).expect("editor open");
        assert_eq!(st.fmt.text(), "big small");
        let big = st.fmt.fmt_at(0).height.expect("the relative height is kept");
        assert!((big - 2.0 * height).abs() < 1e-9, "{big} for a {height} text");
        assert_eq!(st.fmt.fmt_at(5).height, None, "the rest keeps the text's height");
    }

    /// A Thai MTEXT, which the canvas draws from a Thai fallback font, opens in the editor in
    /// letters, not boxes: the app's interface fonts take the face drawing text takes for a
    /// character they lack. Both interface families do, so Thai typed at the command line or in a
    /// layer name (proportional) and a FIND result (monospace) are letters too (#2949). Runs where
    /// a Thai face is found (CI embeds craft-fonts' Noto Sans Thai).
    #[test]
    fn thai_text_opens_in_the_editor_without_boxes() {
        let thai = "แบบขยายผนังห้องน้ำ ชั้นที่ ๒";
        let letters: Vec<char> = thai.chars().filter(|c| !c.is_whitespace()).collect();
        if letters.iter().any(|c| cadcraft_fonts::ttf::fallback_for(*c).is_none()) {
            return;
        }
        let ctx = egui::Context::default();
        crate::framework::install_headless(&ctx);
        let mut app = CadApp::new(Session::new(), Services::default());
        app.run("mtext", serde_json::json!({ "at": [0, 20], "text": thai, "height": 2.5, "width": 40 })).unwrap();
        app.start("textedit");
        app.session.input(cadcraft_engine::Input::Point(cadcraft_geom::Vec2::new(1.0, 19.0))).unwrap();
        // Real app frames: the fonts are the ones the app installs.
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1200.0, 800.0))), ..Default::default() };
        for _ in 0..2 {
            let mut out = ctx.run_ui(input.clone(), |ui| {
                app.logic(ui.ctx());
                app.ui(ui);
            });
            out.textures_delta.clear();
        }
        assert_eq!(ctx.data_mut(|d| d.get_temp::<State>(state_id())).expect("editor open").fmt.text(), thai);
        let mut missing = Vec::new();
        ctx.fonts_mut(|f| {
            for font in [FontId::proportional(13.0), FontId::monospace(13.0)] {
                missing.extend(letters.iter().filter(|c| !f.has_glyph(&font, **c)).map(|c| format!("{:?} {c}", font.family)));
            }
        });
        assert!(missing.is_empty(), "drawn as boxes: {missing:?}");
    }
}
