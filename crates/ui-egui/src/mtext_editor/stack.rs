//! Stacked text in the in-place editor, as AutoCAD stacks it: typing a number, `/`, `#` or `^`
//! and a number, then any other character, stacks it (AutoStack: `/` a horizontal fraction, `#`
//! a diagonal one, `^` a tolerance). The stack shows stacked in the box with a lightning
//! button under it whose menu has Diagonal, Horizontal, Unstack and Stack Properties; the
//! Stack Properties dialog sets its upper and lower text, style, position and text size.
//!
//! A stack is one atom of the text ([`Formatted::replace_with_atom`]) written back as `\S…;`.
//! Its text size is the stack's share of the text height: 70% (AutoCAD's default) is the
//! renderer's own stack scale, other sizes are written as a relative height (`\H…x;`) on it.

use cadcraft_engine::mtext_edit::Formatted;
use egui::{Align2, Color32, FontId, Rect, Sense, Stroke, pos2, vec2};

use crate::CadApp;
use crate::win32;

/// The renderer's stacked text height, as a share of the text height (AutoCAD's 70%).
pub(super) const SCALE: f32 = 0.7;
/// Text size choices of Stack Properties, in percent.
const SIZES: [u32; 7] = [100, 90, 80, 75, 70, 66, 50];
/// Where the remembered Stack Properties defaults are kept (Defaults ▸ Save Current Settings).
const DEFAULTS_KEY: &str = "STACKDEFAULTS";

/// The kinds of stack and their separator.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Style {
    Horizontal,
    Diagonal,
    Tolerance,
}

impl Style {
    fn sep(self) -> char {
        match self {
            Style::Horizontal => '/',
            Style::Diagonal => '#',
            Style::Tolerance => '^',
        }
    }
    fn of(sep: char) -> Style {
        match sep {
            '#' => Style::Diagonal,
            '^' => Style::Tolerance,
            _ => Style::Horizontal,
        }
    }
    fn label(self) -> &'static str {
        match self {
            Style::Horizontal => "Fraction (Horizontal)",
            Style::Diagonal => "Fraction (Diagonal)",
            Style::Tolerance => "Tolerance",
        }
    }
}

/// A stack's text: upper, lower and how it is stacked.
#[derive(Clone, PartialEq, Debug)]
pub(super) struct Stack {
    pub upper: String,
    pub lower: String,
    pub style: Style,
}

/// The stack an atom's code (`\S3/4;`) holds.
pub(super) fn parse(code: &str) -> Option<Stack> {
    let body = code.strip_prefix("\\S")?;
    let body = body.strip_suffix(';').unwrap_or(body);
    let chars: Vec<char> = body.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        match chars[i] {
            '\\' => i += 2,
            c @ ('/' | '#' | '^') => {
                let upper: String = chars[..i].iter().collect();
                let lower: String = chars[i + 1..].iter().collect();
                return Some(Stack { upper: unescape(&upper), lower: unescape(&lower), style: Style::of(c) });
            }
            _ => i += 1,
        }
    }
    None
}

fn unescape(s: &str) -> String {
    let mut out = String::new();
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c == '\\' {
            out.extend(it.next());
        } else {
            out.push(c);
        }
    }
    out
}

fn escape(s: &str) -> String {
    s.chars()
        .filter(|c| !matches!(c, '\n' | '\r'))
        .flat_map(|c| if matches!(c, '/' | '#' | '^' | ';' | '\\') { vec!['\\', c] } else { vec![c] })
        .collect()
}

/// The atom code of a stack.
pub(super) fn code(s: &Stack) -> String {
    format!("\\S{}{}{};", escape(&s.upper), s.style.sep(), escape(&s.lower))
}

/// The stack at character `i` of the text, when there is one.
pub(super) fn at(fmt: &Formatted, i: usize) -> Option<Stack> {
    fmt.text().chars().nth(i).and_then(|c| fmt.atom(c)).and_then(parse)
}

fn numeric(c: char) -> bool {
    c.is_ascii_digit() || c == '.'
}

/// AutoStack after a character was typed at `caret - 1`: when it ends a number, a separator and
/// a number, those become a stack. Returns where the caret goes then.
pub(super) fn autostack(fmt: &mut Formatted, caret: usize, size: u32) -> Option<usize> {
    let chars: Vec<char> = fmt.text().chars().collect();
    let typed = *chars.get(caret.checked_sub(1)?)?;
    if numeric(typed) || matches!(typed, '/' | '#' | '^') || (typed as u32) >= cadcraft_engine::mtext_edit::ATOM_BASE {
        return None;
    }
    let end = caret - 1;
    let mut i = end;
    while i > 0 && numeric(chars[i - 1]) {
        i -= 1;
    }
    let lower_start = i;
    if lower_start == end || i == 0 || !matches!(chars[i - 1], '/' | '#' | '^') {
        return None;
    }
    let sep = chars[i - 1];
    i -= 1;
    let sep_at = i;
    while i > 0 && numeric(chars[i - 1]) {
        i -= 1;
    }
    if i == sep_at {
        return None;
    }
    let upper: String = chars[i..sep_at].iter().collect();
    let lower: String = chars[lower_start..end].iter().collect();
    let stack = Stack { upper, lower, style: Style::of(sep) };
    let at = fmt.replace_with_atom(i..end, &code(&stack))?;
    if size != 70 {
        set_size(fmt, at, size);
    }
    Some(at + 2)
}

/// The stack at `at`'s text size, in percent of the text height.
fn size_of(fmt: &Formatted, at: usize) -> u32 {
    let rel = fmt.fmt_at(at).height_rel.unwrap_or(1.0);
    (rel * f64::from(SCALE) * 100.0).round() as u32
}

/// The stack at `at` `percent` of the text height.
fn set_size(fmt: &mut Formatted, at: usize, percent: u32) {
    let before = fmt.fmt_at(at);
    let rel = f64::from(percent) / 100.0 / f64::from(SCALE);
    let base = match (before.height, before.height_rel) {
        (Some(h), Some(r)) if r > 0.0 => Some(h / r),
        (h, None) => h,
        _ => None,
    };
    fmt.edit(at..at + 1, |c| {
        if (rel - 1.0).abs() < 1e-6 {
            c.height_rel = None;
            c.height = base;
        } else {
            c.height_rel = Some(rel);
            c.height = base.map(|b| b * rel);
        }
    });
}

/// The text size new stacks get: the saved defaults' (Defaults > Save Current Settings), else 70%.
pub(super) fn default_size(app: &CadApp) -> u32 {
    app.ui.autocad_options.get(DEFAULTS_KEY).and_then(serde_json::Value::as_u64).map_or(70, |v| v.clamp(1, 1000) as u32)
}

/// Width on screen of a stack drawn for text `px` points high.
pub(super) fn width(ui: &egui::Ui, s: &Stack, px: f32) -> f32 {
    let f = FontId::proportional(px * SCALE);
    let w = |t: &str| ui.fonts_mut(|fo| fo.layout_no_wrap(t.to_string(), f.clone(), Color32::BLACK).size().x);
    let (u, l) = (w(&s.upper), w(&s.lower));
    match s.style {
        Style::Diagonal => u + l + px * 0.35,
        _ => u.max(l) + px * 0.2,
    }
}

/// Draw stack `s` in `r` (its place in the line), for text `px` points high.
pub(super) fn paint(p: &egui::Painter, r: Rect, s: &Stack, px: f32, color: Color32) {
    let f = FontId::proportional(px * SCALE);
    let mid = r.center().y;
    match s.style {
        Style::Diagonal => {
            p.text(pos2(r.left() + px * 0.05, mid), Align2::LEFT_BOTTOM, &s.upper, f.clone(), color);
            p.text(pos2(r.right() - px * 0.05, mid), Align2::RIGHT_TOP, &s.lower, f, color);
            let c = r.center();
            p.line_segment([c + vec2(-px * 0.18, px * 0.32), c + vec2(px * 0.18, -px * 0.32)], Stroke::new(1.0, color));
        }
        Style::Horizontal | Style::Tolerance => {
            p.text(pos2(r.center().x, mid - px * 0.04), Align2::CENTER_BOTTOM, &s.upper, f.clone(), color);
            p.text(pos2(r.center().x, mid + px * 0.04), Align2::CENTER_TOP, &s.lower, f, color);
            if s.style == Style::Horizontal {
                p.hline(r.x_range().shrink(px * 0.05), mid, Stroke::new(1.0, color));
            }
        }
    }
}

/// The lightning button under the stack at `at` (drawn at `r`, the stack's place) and its menu:
/// Diagonal, Horizontal, Unstack and Stack Properties. Returns a dialog to open.
pub(super) fn lightning(ui: &mut egui::Ui, fmt: &mut Formatted, at: usize, r: Rect) -> Option<Dialog> {
    let s = at_stack(fmt, at)?;
    let b = Rect::from_center_size(pos2(r.center().x, r.bottom() + 9.0), vec2(14.0, 14.0));
    let resp = ui.interact(b, ui.scope_id().with(("stack_options", at)), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "AutoStack options"));
    let p = ui.painter();
    p.rect_filled(b, 2.0, if resp.hovered() { Color32::from_rgb(0xFF, 0xF4, 0xD6) } else { Color32::from_gray(242) });
    p.rect_stroke(b, 2.0, Stroke::new(1.0, Color32::from_gray(160)), egui::StrokeKind::Inside);
    // A lightning bolt.
    let c = b.center();
    let bolt = [c + vec2(1.5, -5.5), c + vec2(-3.5, 1.0), c + vec2(0.0, 1.0), c + vec2(-1.5, 5.5), c + vec2(3.5, -1.0), c + vec2(0.0, -1.0)];
    p.add(egui::Shape::closed_line(bolt.to_vec(), Stroke::new(1.2, Color32::from_rgb(0xE8, 0x9A, 0x10))));
    let mut open = None;
    egui::Popup::menu(&resp).width(150.0).show(|ui| {
        let item = |ui: &mut egui::Ui, label: &str, checked: bool| -> bool {
            let (row, rr) = ui.allocate_exact_size(vec2(150.0, 22.0), Sense::click());
            rr.widget_info(|| egui::WidgetInfo::selected(egui::Role::MenuItem, true, checked, label));
            if rr.hovered() {
                ui.painter().rect_filled(row, 0.0, Color32::from_rgb(0xE5, 0xF1, 0xFB));
            }
            if checked {
                let c = pos2(row.left() + 12.0, row.center().y);
                ui.painter().line_segment([c + vec2(-4.0, 0.0), c + vec2(-1.0, 3.0)], Stroke::new(1.5, Color32::BLACK));
                ui.painter().line_segment([c + vec2(-1.0, 3.0), c + vec2(4.0, -3.0)], Stroke::new(1.5, Color32::BLACK));
            }
            ui.painter().text(pos2(row.left() + 26.0, row.center().y), Align2::LEFT_CENTER, label, FontId::proportional(12.0), Color32::BLACK);
            rr.clicked()
        };
        if item(ui, crate::tl!("Diagonal"), s.style == Style::Diagonal) {
            fmt.set_atom(at, &code(&Stack { style: Style::Diagonal, ..s.clone() }));
            ui.close();
        }
        if item(ui, crate::tl!("Horizontal"), s.style == Style::Horizontal) {
            fmt.set_atom(at, &code(&Stack { style: Style::Horizontal, ..s.clone() }));
            ui.close();
        }
        ui.separator();
        if item(ui, crate::tl!("Unstack"), false) {
            fmt.replace_with_text(at, &format!("{}{}{}", s.upper, s.style.sep(), s.lower));
            ui.close();
        }
        if item(ui, crate::tl!("Stack Properties"), false) {
            open = Some(Dialog::new(fmt, at, &s));
            ui.close();
        }
    });
    open
}

fn at_stack(fmt: &Formatted, i: usize) -> Option<Stack> {
    at(fmt, i)
}

/// The Stack Properties dialog's fields.
#[derive(Clone, Debug)]
pub(super) struct Dialog {
    at: usize,
    upper: String,
    lower: String,
    style: Style,
    size: u32,
}

impl Dialog {
    fn new(fmt: &Formatted, at: usize, s: &Stack) -> Dialog {
        Dialog { at, upper: s.upper.clone(), lower: s.lower.clone(), style: s.style, size: size_of(fmt, at) }
    }
}

/// Stack Properties, as AutoCAD lays it out: Text (Upper, Lower), Appearance (Style, Position,
/// Text size), OK, Cancel, Defaults and AutoStack. `false` when it closed.
pub(super) fn dialog(app: &mut CadApp, ctx: &egui::Context, fmt: &mut Formatted, d: &mut Dialog) -> bool {
    let styles = [Style::Horizontal, Style::Diagonal, Style::Tolerance];
    let style_items: Vec<String> = styles.iter().map(|s| crate::i18n::t(s.label()).to_string()).collect();
    let size_items: Vec<String> = SIZES.iter().map(|p| format!("{p}%")).collect();
    let mut done = None;
    let mut restore = false;
    let mut save = false;
    win32::with_light(ctx, || {
        let shown = win32::window_in(ctx, "stack_properties", crate::tl!("Stack Properties"), vec2(716.0, 540.0), egui::Order::Foreground, |w| {
            w.text(39.0, 110.0, "Text", true);
            w.text(53.0, 151.0, "Upper", true);
            w.edit([167.0, 125.0, 475.0, 175.0], &mut d.upper, "Upper", true);
            w.text(53.0, 211.0, "Lower", true);
            w.edit([167.0, 185.0, 475.0, 238.0], &mut d.lower, "Lower", true);
            w.text(39.0, 283.0, "Appearance", true);
            w.text(53.0, 336.0, "Style", true);
            if let Some(i) = w.combo([170.0, 312.0, 475.0, 359.0], "Style", crate::i18n::t(d.style.label()), &style_items, true, None) {
                d.style = styles[i];
            }
            w.text(53.0, 397.0, "Position", true);
            w.combo([170.0, 372.0, 394.0, 419.0], "Position", crate::tl!("Center"), &[crate::tl!("Center").to_string()], true, None);
            w.text(53.0, 460.0, "Text size", true);
            if let Some(i) = w.combo([172.0, 434.0, 323.0, 477.0], "Text size", &format!("{}%", d.size), &size_items, true, None) {
                d.size = SIZES[i];
            }
            if w.button([522.0, 98.0, 688.0, 145.0], "OK", true, true) {
                done = Some(true);
            }
            if w.button([522.0, 160.0, 688.0, 208.0], "Cancel", true, false) {
                done = Some(false);
            }
            // Defaults: Restore From Defaults and Save Current Settings.
            let menu_id = w.id("defaults_menu");
            if w.button([522.0, 287.0, 688.0, 333.0], "&Defaults \u{25BC}", true, false) {
                let open = w.ui.ctx().data(|m| m.get_temp::<bool>(menu_id)).unwrap_or(false);
                w.ui.ctx().data_mut(|m| m.insert_temp(menu_id, !open));
            }
            if w.ui.ctx().data(|m| m.get_temp::<bool>(menu_id)).unwrap_or(false) {
                let below = w.r(522.0, 333.0, 860.0, 333.0).left_top();
                egui::Area::new(menu_id.with("area")).order(egui::Order::Tooltip).fixed_pos(below).show(w.ui.ctx(), |ui| {
                    win32::frame().show(ui, |ui| {
                        if ui.button(crate::tl!("Restore From Defaults")).clicked() {
                            restore = true;
                        }
                        if ui.button(crate::tl!("Save Current Settings")).clicked() {
                            save = true;
                        }
                    });
                });
                if restore || save {
                    w.ui.ctx().data_mut(|m| m.insert_temp(menu_id, false));
                }
            }
            // The AutoStack Properties dialog it opens has not been seen yet.
            w.button([522.0, 353.0, 688.0, 401.0], "AutoStack...", false, false);
        });
        if let Some((_, true)) = shown {
            done = Some(false);
        }
    });
    if done.is_none() && crate::framework::escape_pressed(ctx) {
        done = Some(false);
    }
    if restore {
        d.size = default_size(app);
        d.style = Style::Horizontal;
    }
    if save {
        app.ui.autocad_options.insert(DEFAULTS_KEY.into(), serde_json::json!(d.size));
    }
    match done {
        Some(true) => {
            fmt.set_atom(d.at, &code(&Stack { upper: d.upper.clone(), lower: d.lower.clone(), style: d.style }));
            set_size(fmt, d.at, d.size);
            false
        }
        Some(false) => false,
        None => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fraction_typed_then_a_space_stacks() {
        let mut f = Formatted::from_contents("");
        f.set_text("3 3/4\"", &Default::default());
        let caret = autostack(&mut f, 6, 70).expect("stacked");
        assert_eq!(f.to_contents(), "3 \\S3/4;\"");
        assert_eq!(caret, 4);
        assert_eq!(at(&f, 2), Some(Stack { upper: "3".into(), lower: "4".into(), style: Style::Horizontal }));
    }

    #[test]
    fn only_numbers_stack() {
        for s in ["a/b ", "3/ ", "/4 ", "34 ", "3/4"] {
            let mut f = Formatted::from_contents("");
            f.set_text(s, &Default::default());
            assert_eq!(autostack(&mut f, s.chars().count(), 70), None, "{s}");
        }
        let mut f = Formatted::from_contents("");
        f.set_text("1#2 ", &Default::default());
        autostack(&mut f, 4, 70).unwrap();
        assert_eq!(f.to_contents(), "\\S1#2; ");
    }

    #[test]
    fn text_size_is_written_relative_to_the_seventy_percent_stack() {
        let mut f = Formatted::from_contents("x\\S3/4;");
        assert_eq!(size_of(&f, 1), 70);
        set_size(&mut f, 1, 100);
        assert_eq!(size_of(&f, 1), 100);
        assert!(f.to_contents().contains("\\H1.4286x;") || f.to_contents().contains("\\H1.42857"), "{}", f.to_contents());
        set_size(&mut f, 1, 70);
        assert_eq!(f.to_contents(), "x\\S3/4;");
    }

    #[test]
    fn codes_round_trip() {
        let s = Stack { upper: "1".into(), lower: "16".into(), style: Style::Diagonal };
        assert_eq!(parse(&code(&s)), Some(s));
        assert_eq!(parse("\\S+0.1^-0.2;").map(|s| s.style), Some(Style::Tolerance));
    }
}
