//! The ribbon's Text Editor tab while text is edited in place, as AutoCAD arranges it: Style
//! (the drawing's text styles, Annotative, the height, Mask), Formatting (Match, bold, italic,
//! strikethrough, underline, overline, stack, super- and subscript, case, the font, the colour),
//! Paragraph (Justification, Bullets and Numbering, Line Spacing, the alignment buttons), Insert
//! (Columns, Symbol, Field), Spell Check, Tools (Find & Replace), Options (More, Ruler) and
//! Close Text Editor. What the editor does not do yet is shown and greyed, as AutoCAD greys what
//! does not apply.

use egui::{Align2, Color32, FontId, Painter, Rect, RichText, Sense, Shape, Stroke, pos2, vec2};

use super::{
    FAMILIES, Flag, FormattingIcon, ListStyle, MTextColor, ParaAlign, SWATCHES, State, change, color32, current, flag_of, insert, state_id, toggle,
};
use crate::CadApp;
use crate::theme::Tokens;

/// The panel names' strip along the ribbon's bottom.
const TITLE_H: f32 = 20.0;
/// A tall button's width and its picture's size.
const LARGE_W: f32 = 54.0;
const LARGE_ICON: f32 = 32.0;

/// Whether the tab shows: text is being typed in place.
pub fn active(app: &CadApp) -> bool {
    super::open(app)
}

/// The tab in the ribbon's place, `height` tall.
pub fn show(app: &mut CadApp, ui: &mut egui::Ui, height: f32) {
    let t = Tokens::get();
    let ctx = ui.ctx().clone();
    let Some(mut st) = ctx.data_mut(|d| d.get_temp::<State>(state_id())) else { return };
    let Some(mt) = app.session.editing_mtext() else { return };
    let base_h = if mt.height > 0.0 { mt.height } else { 0.2 };
    let styles: Vec<String> = app.session.doc().map(|d| d.text_styles.iter().map(|s| s.name.clone()).collect()).unwrap_or_default();
    let mut refocus = false;
    egui::Panel::top("cc_home_bar").exact_size(height).frame(egui::Frame::NONE.fill(t.chrome)).show(ui, |ui| {
        let full = ui.max_rect();
        refocus = tab(ui, full, &mut st, &styles, &mt.style, base_h);
    });
    if refocus {
        ctx.memory_mut(|m| m.request_focus(super::edit_id()));
    }
    ctx.data_mut(|d| d.insert_temp(state_id(), st));
}

/// The tab's panels in `full`, for the text `st` (of text style `style`, `base_h` high) among
/// the drawing's `styles`. Returns whether the keyboard goes back to the text.
pub(super) fn tab(ui: &mut egui::Ui, full: Rect, st: &mut State, styles: &[String], style: &str, base_h: f64) -> bool {
    let mut refocus = false;
    let mut x = full.left();
    let mut next = |w: f32| {
        let r = Rect::from_min_size(pos2(x, full.top()), vec2(w, full.height()));
        x += w;
        r
    };
    let r = next(290.0);
    style_panel(ui, panel(ui, "Style", r), styles, style, st, base_h, &mut refocus);
    let r = next(318.0);
    formatting_panel(ui, panel(ui, "Formatting ▾", r), st, &mut refocus);
    let r = next(236.0);
    paragraph_panel(ui, panel(ui, "Paragraph ▾", r), st, base_h, &mut refocus);
    let r = next(170.0);
    insert_panel(ui, panel(ui, "Insert", r), st, &mut refocus);
    let r = next(128.0);
    let a = panel(ui, "Spell Check", r);
    large(ui, Rect::from_min_size(a.min, vec2(LARGE_W, a.height())), "Spell Check", false, false, glyph_spell);
    large(ui, Rect::from_min_size(a.min + vec2(LARGE_W + 8.0, 0.0), vec2(LARGE_W + 10.0, a.height())), "Edit Dictionaries", false, false, glyph_book);
    let r = next(70.0);
    let a = panel(ui, "Tools ▾", r);
    large(ui, a, "Find & Replace", false, false, glyph_find);
    let r = next(84.0);
    let a = panel(ui, "Options", r);
    small(ui, Rect::from_min_size(a.min, vec2(a.width(), 22.0)), "More ▾", false, false);
    if small(ui, Rect::from_min_size(a.min + vec2(0.0, 24.0), vec2(a.width(), 22.0)), "Ruler", true, st.ruler) {
        st.ruler = !st.ruler;
        refocus = true;
    }
    let r = next(90.0);
    let a = panel(ui, "Close", r);
    if large(ui, a, "Close Text Editor", true, false, glyph_check) {
        st.close = true;
    }
    refocus
}

/// A drop-down's caret after a label: a small filled triangle (painted, so no font needs it).
fn caret(p: &Painter, at: egui::Pos2, c: Color32) {
    p.add(Shape::convex_polygon(vec![pos2(at.x, at.y - 2.0), pos2(at.x + 7.0, at.y - 2.0), pos2(at.x + 3.5, at.y + 2.0)], c, Stroke::NONE));
}

/// `label` without its trailing " ▾", and whether it had one (the caret is painted after it).
fn split_caret(label: &str) -> (&str, bool) {
    label.strip_suffix(" ▾").map_or((label, false), |l| (l, true))
}

/// A panel's frame in `r`: its name along the bottom and a divider at its right; the area left
/// for its controls.
fn panel(ui: &egui::Ui, name: &str, r: Rect) -> Rect {
    let t = Tokens::get();
    let p = ui.painter();
    let title = Rect::from_min_max(pos2(r.left(), r.bottom() - TITLE_H), r.max);
    p.rect_filled(title, 0.0, t.chrome_dark);
    let (name, has_caret) = split_caret(name);
    let tr = p.text(title.center(), Align2::CENTER_CENTER, crate::i18n::t(name), FontId::proportional(12.5), t.text_dim);
    if has_caret {
        caret(p, pos2(tr.right() + 5.0, title.center().y), t.text_dim);
    }
    p.line_segment([pos2(r.right() - 0.5, r.top() + 4.0), pos2(r.right() - 0.5, r.bottom() - 4.0)], Stroke::new(1.0, t.border));
    Rect::from_min_max(r.min + vec2(6.0, 4.0), pos2(r.right() - 6.0, title.top() - 3.0))
}

/// A tall button: `paint` draws its picture over its label. Returns whether it was clicked.
fn large(ui: &mut egui::Ui, r: Rect, label: &str, enabled: bool, selected: bool, paint: fn(&Painter, Rect, Color32)) -> bool {
    let t = Tokens::get();
    let resp = ui.interact(r, ui.scope_id().with(("texteditor", label)), if enabled { Sense::click() } else { Sense::hover() });
    if selected {
        ui.painter().rect_filled(r, 2.0, t.tab_active);
    } else if enabled && resp.hovered() {
        ui.painter().rect_filled(r, 2.0, t.control_hover.gamma_multiply(0.6));
    }
    let color = if enabled { t.text } else { t.text_dim.gamma_multiply(0.6) };
    let ir = Rect::from_center_size(pos2(r.center().x, r.top() + 2.0 + LARGE_ICON / 2.0), vec2(LARGE_ICON, LARGE_ICON));
    paint(ui.painter(), ir, color);
    let (label, has_caret) = split_caret(label);
    let text = crate::i18n::t(label);
    let galley = ui.painter().layout(text.to_string(), FontId::proportional(12.0), color, r.width() + 8.0);
    let below = ir.bottom() + 3.0 + galley.size().y;
    ui.painter().galley(pos2(r.center().x - galley.size().x / 2.0, ir.bottom() + 3.0), galley, color);
    if has_caret {
        caret(ui.painter(), pos2(r.center().x - 3.5, below + 4.0), color);
    }
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, enabled, selected, text));
    enabled && resp.clicked()
}

/// A one-row button with its label; `selected` shows it pressed. Returns whether it was clicked.
fn small(ui: &mut egui::Ui, r: Rect, label: &str, enabled: bool, selected: bool) -> bool {
    let t = Tokens::get();
    let resp = ui.interact(r, ui.scope_id().with(("texteditor-small", label)), if enabled { Sense::click() } else { Sense::hover() });
    if selected {
        ui.painter().rect_filled(r, 2.0, t.tab_active);
        ui.painter().rect_stroke(r, 2.0, Stroke::new(1.0, t.accent), egui::StrokeKind::Inside);
    } else if enabled && resp.hovered() {
        ui.painter().rect_filled(r, 2.0, t.control_hover.gamma_multiply(0.6));
    }
    let color = if enabled { t.text } else { t.text_dim.gamma_multiply(0.6) };
    let (label, has_caret) = split_caret(label);
    let text = crate::i18n::t(label);
    let tr = ui.painter().text(pos2(r.left() + 6.0, r.center().y), Align2::LEFT_CENTER, text, FontId::proportional(13.0), color);
    if has_caret {
        caret(ui.painter(), pos2(tr.right() + 6.0, r.center().y), color);
    }
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, enabled, selected, text));
    enabled && resp.clicked()
}

/// A square icon button holding `glyph` (a letter drawn in its own style); returns a click.
fn glyph_button(ui: &mut egui::Ui, r: Rect, glyph: RichText, tip: &str, enabled: bool, selected: bool) -> bool {
    let t = Tokens::get();
    let resp = ui.interact(r, ui.scope_id().with(("texteditor-glyph", tip)), if enabled { Sense::click() } else { Sense::hover() });
    if selected {
        ui.painter().rect_filled(r, 2.0, t.tab_active);
    } else if enabled && resp.hovered() {
        ui.painter().rect_filled(r, 2.0, t.control_hover.gamma_multiply(0.6));
    }
    let color = if enabled { t.text } else { t.text_dim.gamma_multiply(0.5) };
    let galley =
        egui::WidgetText::from(glyph.color(color).size(17.0)).into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Body);
    ui.painter().galley(r.center() - galley.size() / 2.0, galley, color);
    let tip = crate::i18n::t(tip);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, enabled, selected, tip));
    let resp = resp.on_hover_text(tip);
    enabled && resp.clicked()
}

fn style_panel(ui: &mut egui::Ui, a: Rect, styles: &[String], current_style: &str, st: &mut State, base_h: f64, refocus: &mut bool) {
    let t = Tokens::get();
    // The drawing's text styles as swatches; the text's own is selected.
    let mut x = a.left();
    for name in styles.iter().take(2) {
        let r = Rect::from_min_size(pos2(x, a.top()), vec2(76.0, a.height()));
        let sw = Rect::from_min_size(r.min, vec2(76.0, a.height() - 18.0));
        ui.painter().rect_filled(sw, 0.0, Color32::WHITE);
        if name.eq_ignore_ascii_case(current_style) {
            ui.painter().rect_stroke(sw, 0.0, Stroke::new(2.0, t.accent), egui::StrokeKind::Inside);
        }
        ui.painter().text(sw.center(), Align2::CENTER_CENTER, "AaBb123", FontId::proportional(17.0), Color32::BLACK);
        ui.painter().text(pos2(r.center().x, r.bottom() - 8.0), Align2::CENTER_CENTER, name, FontId::proportional(12.0), t.text);
        x += 80.0;
    }
    // The gallery's scroll arrows, then Annotative, the height and Mask.
    let arrows = Rect::from_min_size(pos2(x, a.top()), vec2(12.0, a.height() - 18.0));
    ui.painter().rect_filled(arrows, 0.0, t.control);
    for (y, up) in [(arrows.top() + 8.0, true), (arrows.center().y, false), (arrows.bottom() - 8.0, false)] {
        let c = pos2(arrows.center().x, y);
        let pts = if up {
            vec![c + vec2(-3.0, 2.0), c + vec2(3.0, 2.0), c + vec2(0.0, -2.0)]
        } else {
            vec![c + vec2(-3.0, -2.0), c + vec2(3.0, -2.0), c + vec2(0.0, 2.0)]
        };
        ui.painter().add(Shape::convex_polygon(pts, t.text_dim, Stroke::NONE));
    }
    let col = Rect::from_min_max(pos2(arrows.right() + 6.0, a.top()), a.max);
    small(ui, Rect::from_min_size(col.min, vec2(col.width(), 22.0)), "Annotative", false, false);
    let hr = Rect::from_min_size(col.min + vec2(0.0, 24.0), vec2(col.width(), 22.0));
    let cur = current(st);
    let mut h = cur.height.unwrap_or(base_h);
    let changed = ui.scope_builder(egui::UiBuilder::new().max_rect(hr), |ui| super::height_field(ui, &mut h, base_h)).inner;
    if changed {
        let none = (h - base_h).abs() < 1e-9;
        change(st, |c| {
            c.height = (!none).then_some(h);
            c.height_rel = None;
        });
        *refocus = true;
    }
    small(ui, Rect::from_min_size(col.min + vec2(0.0, 48.0), vec2(col.width(), 22.0)), "Mask", false, false);
}

fn formatting_panel(ui: &mut egui::Ui, a: Rect, st: &mut State, refocus: &mut bool) {
    large(ui, Rect::from_min_size(a.min, vec2(LARGE_W - 8.0, a.height())), "Match", false, false, glyph_match);
    let cur = current(st);
    let g = 26.0;
    let gx = a.left() + LARGE_W;
    let at = |c: f32, r: f32| Rect::from_min_size(pos2(gx + c * g, a.top() + r * 24.0), vec2(g - 2.0, 22.0));
    for (c, r, flag, glyph, tip) in [
        (0.0, 0.0, Flag::Bold, RichText::new("B").strong(), "Bold"),
        (1.0, 0.0, Flag::Italic, RichText::new("I").italics(), "Italic"),
        (0.0, 1.0, Flag::Underline, RichText::new("U").underline(), "Underline"),
        (1.0, 1.0, Flag::Overline, RichText::new("O"), "Overline"),
    ] {
        if glyph_button(ui, at(c, r), glyph, tip, true, flag_of(&cur, flag)) {
            toggle(st, flag);
            *refocus = true;
        }
    }
    glyph_button(ui, at(2.0, 0.0), RichText::new("A").strikethrough(), "Strikethrough", false, false);
    glyph_button(ui, at(2.0, 1.0), RichText::new("b/a"), "Stack", false, false);
    // Superscript and subscript: an X with a small 2 raised or lowered by it.
    let dim = Tokens::get().text_dim.gamma_multiply(0.5);
    for (c, tip, dy) in [(0.0, "Superscript", -5.0), (1.0, "Subscript", 5.0)] {
        let r = at(c, 2.0);
        glyph_button(ui, r, RichText::new("X "), tip, false, false);
        ui.painter().text(r.center() + vec2(5.0, dy), Align2::CENTER_CENTER, "2", FontId::proportional(9.0), dim);
    }
    glyph_button(ui, at(2.0, 2.0), RichText::new("Aa"), "Change Case", false, false);
    // The font and the colour.
    let cx = gx + 3.0 * g + 6.0;
    let cw = a.right() - cx;
    let fr = Rect::from_min_size(pos2(cx, a.top()), vec2(cw, 22.0));
    let shown = cur.font.clone().unwrap_or_else(|| st.fmt.base_font.clone());
    ui.scope_builder(egui::UiBuilder::new().max_rect(fr), |ui| {
        egui::ComboBox::from_id_salt("texteditor_font")
            .width(cw - 4.0)
            .selected_text(shown.clone())
            .show_ui(ui, |ui| {
                for fam in FAMILIES.iter().map(ToString::to_string).chain(cur.font.clone().filter(|f| !FAMILIES.contains(&f.as_str()))) {
                    if ui.selectable_label(shown == fam, &fam).clicked() {
                        change(st, |c| c.font = Some(fam.clone()));
                        *refocus = true;
                    }
                }
            })
            .response
            .accessible_name(crate::tl!("Font"));
    });
    let colr = Rect::from_min_size(pos2(cx, a.top() + 24.0), vec2(cw, 22.0));
    let name = match cur.color {
        None => crate::tl!("ByBlock").to_string(),
        Some(MTextColor::Aci(v)) => cadcraft_color::Color::Index(u8::try_from(v).unwrap_or(7)).name(),
        Some(MTextColor::Rgb(v)) => format!("{},{},{}", v >> 16, (v >> 8) & 255, v & 255),
    };
    let swatch = cur.color.map_or(Color32::WHITE, color32);
    ui.scope_builder(egui::UiBuilder::new().max_rect(colr), |ui| {
        egui::ComboBox::from_id_salt("texteditor_color")
            .width(cw - 4.0)
            .selected_text(name.clone())
            .show_ui(ui, |ui| {
                if ui.selectable_label(cur.color.is_none(), crate::tl!("ByBlock")).clicked() {
                    change(st, |c| c.color = None);
                    *refocus = true;
                }
                for v in SWATCHES {
                    let label = RichText::new(cadcraft_color::Color::Index(u8::try_from(v).unwrap_or(7)).name()).color(color32(MTextColor::Aci(v)));
                    if ui.selectable_label(cur.color == Some(MTextColor::Aci(v)), label).clicked() {
                        change(st, |c| c.color = Some(MTextColor::Aci(v)));
                        *refocus = true;
                    }
                }
            })
            .response
            .accessible_name(crate::tl!("Text color"));
    });
    let _ = swatch;
    let lr = Rect::from_min_size(pos2(cx, a.top() + 48.0), vec2(cw, 22.0));
    small(ui, lr, "Use Current", false, false);
}

fn paragraph_panel(ui: &mut egui::Ui, a: Rect, st: &mut State, base_h: f64, refocus: &mut bool) {
    let range = st.sel.0.min(st.sel.1)..st.sel.0.max(st.sel.1);
    let para = st.fmt.para(st.fmt.paragraph_of(range.start));
    let jr = Rect::from_min_size(a.min, vec2(LARGE_W + 16.0, a.height() - 24.0));
    large(ui, jr, "Justification", false, false, glyph_justification);
    let col = Rect::from_min_max(pos2(a.left() + LARGE_W + 22.0, a.top()), a.max);
    // Bullets and Numbering: a bulleted or a numbered list of the selected paragraphs.
    let br = Rect::from_min_size(col.min, vec2(col.width(), 22.0));
    let resp = ui.interact(br, ui.scope_id().with("texteditor_bullets"), Sense::click());
    let t = Tokens::get();
    if resp.hovered() {
        ui.painter().rect_filled(br, 2.0, t.control_hover.gamma_multiply(0.6));
    }
    let tr = ui.painter().text(
        pos2(br.left() + 6.0, br.center().y),
        Align2::LEFT_CENTER,
        crate::tl!("Bullets and Numbering"),
        FontId::proportional(13.0),
        t.text,
    );
    caret(ui.painter(), pos2(tr.right() + 6.0, br.center().y), t.text);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, crate::tl!("Bullets and Numbering")));
    egui::Popup::menu(&resp).show(|ui| {
        if ui.button(crate::tl!("Bulleted")).clicked() {
            st.fmt.make_list(range.clone(), ListStyle::Bullet, 3.0 * base_h);
            *refocus = true;
        }
        if ui.button(crate::tl!("Numbered")).clicked() {
            st.fmt.make_list(range.clone(), ListStyle::Number, 3.0 * base_h);
            *refocus = true;
        }
    });
    small(ui, Rect::from_min_size(col.min + vec2(0.0, 24.0), vec2(col.width(), 22.0)), "Line Spacing ▾", false, false);
    // The alignment buttons along the bottom row.
    let mut x = a.left();
    let y = a.bottom() - 22.0;
    for (al, tip) in [(ParaAlign::Left, "Left"), (ParaAlign::Center, "Center"), (ParaAlign::Right, "Right"), (ParaAlign::Justify, "Justify")] {
        let r = Rect::from_min_size(pos2(x, y), vec2(26.0, 22.0));
        let on = para.align == al;
        let clicked =
            ui.scope_builder(egui::UiBuilder::new().max_rect(r), |ui| super::formatting_button(ui, FormattingIcon::Align(al), tip, on)).inner;
        if clicked {
            st.fmt.edit_paras(range.clone(), |p| p.align = if on { ParaAlign::Default } else { al });
            *refocus = true;
        }
        x += 28.0;
    }
}

fn insert_panel(ui: &mut egui::Ui, a: Rect, st: &mut State, refocus: &mut bool) {
    large(ui, Rect::from_min_size(a.min, vec2(LARGE_W, a.height())), "Columns ▾", false, false, glyph_columns);
    let sr = Rect::from_min_size(a.min + vec2(LARGE_W, 0.0), vec2(LARGE_W, a.height()));
    let resp = ui.interact(sr, ui.scope_id().with("texteditor_symbol"), Sense::click());
    let t = Tokens::get();
    if resp.hovered() {
        ui.painter().rect_filled(sr, 2.0, t.control_hover.gamma_multiply(0.6));
    }
    let ir = Rect::from_center_size(pos2(sr.center().x, sr.top() + 2.0 + LARGE_ICON / 2.0), vec2(LARGE_ICON, LARGE_ICON));
    ui.painter().text(ir.center(), Align2::CENTER_CENTER, "@", FontId::proportional(30.0), t.text);
    ui.painter().text(pos2(sr.center().x, ir.bottom() + 9.0), Align2::CENTER_CENTER, crate::tl!("Symbol"), FontId::proportional(12.0), t.text);
    caret(ui.painter(), pos2(sr.center().x - 3.5, ir.bottom() + 22.0), t.text);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, crate::tl!("Symbol")));
    egui::Popup::menu(&resp).show(|ui| {
        for (label, code) in [("Degree  %%d", "°"), ("Plus/Minus  %%p", "±"), ("Diameter  %%c", "⌀")] {
            if ui.button(crate::i18n::t(label)).clicked() {
                insert(st, code);
                *refocus = true;
            }
        }
    });
    large(ui, Rect::from_min_size(a.min + vec2(2.0 * LARGE_W, 0.0), vec2(LARGE_W, a.height())), "Field", false, false, glyph_field);
}

fn glyph_match(p: &Painter, r: Rect, c: Color32) {
    p.text(r.center() - vec2(4.0, 2.0), Align2::CENTER_CENTER, "A", FontId::proportional(28.0), c);
    p.add(Shape::convex_polygon(
        vec![r.center() + vec2(2.0, 6.0), r.center() + vec2(14.0, 0.0), r.center() + vec2(14.0, 10.0)],
        Color32::from_rgb(230, 200, 90),
        Stroke::NONE,
    ));
}
fn glyph_spell(p: &Painter, r: Rect, c: Color32) {
    p.text(pos2(r.center().x, r.top() + 8.0), Align2::CENTER_CENTER, "ABC", FontId::proportional(13.0), c);
    glyph_check(p, Rect::from_min_max(pos2(r.left() + 6.0, r.center().y), r.max), Color32::from_rgb(90, 220, 120));
}
fn glyph_book(p: &Painter, r: Rect, _c: Color32) {
    p.rect_filled(r.shrink2(vec2(8.0, 4.0)), 3.0, Color32::from_rgb(230, 100, 110));
}
fn glyph_find(p: &Painter, r: Rect, c: Color32) {
    p.circle_stroke(r.center() - vec2(3.0, 3.0), 11.0, Stroke::new(2.0, c));
    p.text(r.center() - vec2(3.0, 3.0), Align2::CENTER_CENTER, "A", FontId::proportional(14.0), c);
    p.line_segment([r.center() + vec2(5.0, 5.0), r.center() + vec2(13.0, 13.0)], Stroke::new(3.0, Color32::from_rgb(200, 150, 80)));
}
fn glyph_check(p: &Painter, r: Rect, _c: Color32) {
    let g = Color32::from_rgb(90, 220, 120);
    let s = r.height().min(r.width()) * 0.4;
    let c = r.center();
    p.add(Shape::line(vec![c + vec2(-s, 0.0), c + vec2(-s * 0.3, s * 0.7), c + vec2(s, -s * 0.8)], Stroke::new(5.0, g)));
}
fn glyph_justification(p: &Painter, r: Rect, c: Color32) {
    let b = r.shrink(4.0);
    p.rect_stroke(b, 0.0, Stroke::new(1.0, c), egui::StrokeKind::Middle);
    p.text(b.center(), Align2::CENTER_CENTER, "A", FontId::proportional(22.0), c);
}
fn glyph_columns(p: &Painter, r: Rect, c: Color32) {
    for i in 0..7 {
        let y = r.top() + 4.0 + i as f32 * 4.0;
        p.line_segment([pos2(r.left() + 4.0, y), pos2(r.right() - 4.0, y)], Stroke::new(1.0, c));
    }
}
fn glyph_field(p: &Painter, r: Rect, c: Color32) {
    p.rect_filled(Rect::from_min_size(r.center() - vec2(2.0, -2.0), vec2(16.0, 10.0)), 0.0, Color32::from_rgb(100, 170, 230));
    p.text(r.center() + vec2(8.0, -8.0), Align2::CENTER_CENTER, "A", FontId::proportional(15.0), c);
}
