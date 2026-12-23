//! Object snaps as AutoCAD LT sets them: the list that opens from the arrow beside the status
//! bar's Object Snap button, and the Drafting Settings dialog with its Object Snap tab.
//!
//! The list names the fourteen running snaps in AutoCAD's order, each with a check when it is on
//! and a picture of what it finds; clicking one turns it on or off and leaves the list open, and
//! Object Snap Settings... opens Drafting Settings on Object Snap. The button itself turns all
//! running snaps on and off, as F3 does.
//!
//! The dialog is light, laid out from a 150 % capture of AutoCAD's: the tab strip scrolled so
//! Object Snap shows with its neighbours, the two On check boxes, the Object Snap modes group with
//! each mode's AutoSnap marker, Select All and Clear All, the tracking note, and Options..., OK,
//! Cancel and Help. Changes show at once; Cancel and × put back what was set when it opened.

use cadcraft_engine::snap::mode;
use egui::{Align2, Color32, FontId, Pos2, Rect, Sense, Shape, Stroke, pos2, vec2};

use crate::CadApp;
use crate::win32::{self, Dlg};

/// The list's colours, from AutoCAD's dark status bar menu.
const MENU_BG: Color32 = Color32::from_rgb(0x48, 0x4E, 0x5C);
const MENU_HOVER: Color32 = Color32::from_rgb(0x29, 0x31, 0x3E);
const MENU_LINE: Color32 = Color32::from_rgb(0x1E, 0x27, 0x38);
const MENU_TEXT: Color32 = Color32::from_rgb(0xF5, 0xF5, 0xF5);
/// The pictures' lines and their marked points.
const ICON_LINE: Color32 = Color32::from_rgb(0xC8, 0xCD, 0xD6);
const ICON_MARK: Color32 = Color32::from_rgb(0xE0, 0x8C, 0x5A);
/// The list's width and row height (points).
const MENU_WIDTH: f32 = 174.0;
const MENU_ROW: f32 = 24.7;

/// The id of the status bar list.
pub fn list_id() -> egui::Id {
    egui::Id::unique("osnap_status_list")
}

/// Whether the status bar's object snap list is open.
pub fn list_open(ctx: &egui::Context) -> bool {
    egui::Popup::is_id_open(ctx, list_id())
}

/// Turn running snap `bit` on or off. Turning one on also turns running snaps on, as picking it
/// from AutoCAD's list does.
fn flip(app: &mut CadApp, bit: u32) {
    let s = &mut app.session.settings;
    s.osmode ^= bit;
    if s.osmode & bit != 0 {
        s.osmode &= !mode::OFF;
    }
}

/// The status bar list under the arrow `arrow`, its left edge at the Object Snap button's.
pub fn status_list(app: &mut CadApp, arrow: &egui::Response, button: Rect) {
    let popup = egui::Popup::from_toggle_button_response(arrow)
        .id(list_id())
        .kind(egui::PopupKind::Menu)
        .anchor(button.union(arrow.rect))
        .align(egui::RectAlign::TOP_START)
        .gap(1.0)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .frame(egui::Frame::NONE.fill(MENU_BG).stroke(Stroke::new(1.0, MENU_LINE)))
        .accessible_name(crate::tl!("Object Snap"));
    popup.show(|ui| {
        let rows = mode::ALL.len() as f32;
        let height = 6.0 + rows * MENU_ROW + 9.0 + MENU_ROW + 4.0;
        let (rect, _) = ui.allocate_exact_size(vec2(MENU_WIDTH, height), Sense::hover());
        let p = ui.painter().clone();
        let mut y = rect.top() + 6.0;
        for (bit, name) in mode::ALL {
            let row = Rect::from_min_size(pos2(rect.left() + 2.0, y), vec2(MENU_WIDTH - 4.0, MENU_ROW));
            let on = app.session.settings.osmode & bit != 0;
            let resp = ui.interact(row, list_id().with(bit), Sense::click());
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, on, crate::i18n::t(name)));
            if resp.hovered() {
                p.rect_filled(row, 0.0, MENU_HOVER);
            }
            if on {
                check_mark(&p, pos2(rect.left() + 10.0, row.center().y));
            }
            menu_icon(&p, Rect::from_center_size(pos2(rect.left() + 28.0, row.center().y), vec2(17.0, 17.0)), bit);
            p.text(pos2(rect.left() + 43.0, row.center().y), Align2::LEFT_CENTER, crate::i18n::t(name), FontId::proportional(12.0), MENU_TEXT);
            if resp.clicked() {
                flip(app, bit);
            }
            y += MENU_ROW;
        }
        y += 4.0;
        p.hline(rect.x_range().shrink(2.0), y, Stroke::new(1.0, MENU_LINE));
        y += 5.0;
        let row = Rect::from_min_size(pos2(rect.left() + 2.0, y), vec2(MENU_WIDTH - 4.0, MENU_ROW));
        let label = crate::tl!("Object Snap Settings...");
        let resp = ui.interact(row, list_id().with("settings"), Sense::click());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::MenuItem, true, label));
        if resp.hovered() {
            p.rect_filled(row, 0.0, MENU_HOVER);
        }
        p.text(pos2(rect.left() + 21.0, row.center().y), Align2::LEFT_CENTER, label, FontId::proportional(12.0), MENU_TEXT);
        if resp.clicked() {
            app.ui.dsettings_tab = Some(2);
            app.start("ui.dialog.dsettings");
            ui.close();
        }
    });
}

/// The list's check mark, centred at `c`.
fn check_mark(p: &egui::Painter, c: Pos2) {
    let st = Stroke::new(1.6, MENU_TEXT);
    p.line(vec![c + vec2(-4.0, 0.0), c + vec2(-1.3, 3.0), c + vec2(4.0, -3.5)], st);
}

/// The list's picture of snap `bit` in `r`: what it snaps to in light lines, the point found
/// marked.
fn menu_icon(p: &egui::Painter, r: Rect, bit: u32) {
    let line = Stroke::new(1.0, ICON_LINE);
    let mark = Stroke::new(1.0, ICON_MARK);
    let at = |x: f32, y: f32| pos2(r.left() + x * r.width(), r.top() + y * r.height());
    let square = |c: Pos2, h: f32, st: Stroke| {
        p.rect_stroke(Rect::from_center_size(c, vec2(2.0 * h, 2.0 * h)), 0.0, st, egui::StrokeKind::Middle);
    };
    match bit {
        mode::END => {
            p.line_segment([at(0.2, 0.8), at(0.8, 0.2)], line);
            square(at(0.2, 0.8), 2.5, mark);
            square(at(0.8, 0.2), 2.5, mark);
        }
        mode::MID => {
            p.line_segment([at(0.05, 0.95), at(0.95, 0.05)], line);
            square(at(0.5, 0.5), 2.5, line);
        }
        mode::CEN => {
            p.circle_stroke(r.center(), r.width() * 0.45, line);
            square(r.center(), 2.0, line);
        }
        mode::GCEN => {
            square(r.center(), r.width() * 0.42, line);
            square(r.center(), 2.0, line);
        }
        mode::NOD => square(r.center(), 2.0, line),
        mode::QUA => {
            p.circle_stroke(r.center(), r.width() * 0.4, mark);
            for (x, y) in [(0.5, 0.1), (0.9, 0.5), (0.5, 0.9), (0.1, 0.5)] {
                square(at(x, y), 1.8, mark);
            }
        }
        mode::INT => {
            p.line_segment([at(0.05, 0.1), at(0.95, 0.9)], line);
            p.line_segment([at(0.95, 0.1), at(0.05, 0.9)], line);
            square(r.center(), 2.5, mark);
        }
        mode::EXT => {
            p.line_segment([at(0.0, 0.5), at(0.45, 0.5)], line);
            p.extend(Shape::dotted_line(&[at(0.55, 0.5), at(1.0, 0.5)], ICON_LINE, 2.5, 0.5));
        }
        mode::INS => {
            p.rect_stroke(Rect::from_min_max(at(0.05, 0.2), at(0.7, 0.75)), 0.0, mark, egui::StrokeKind::Middle);
            p.circle_stroke(at(0.72, 0.72), r.width() * 0.2, line);
            square(at(0.1, 0.75), 1.8, mark);
        }
        mode::PER => {
            p.line_segment([at(0.0, 0.6), at(1.0, 0.6)], line);
            p.line_segment([at(0.5, 0.05), at(0.5, 0.95)], line);
            square(at(0.5, 0.6), 2.5, line);
        }
        mode::TAN => {
            p.circle_stroke(at(0.55, 0.6), r.width() * 0.36, line);
            p.line_segment([at(0.0, 0.45), at(0.4, 0.0)], line);
            square(at(0.3, 0.25), 2.3, mark);
        }
        mode::NEA => {
            p.line_segment([at(0.05, 0.95), at(0.5, 0.2)], line);
            p.line_segment([at(0.5, 0.2), at(0.95, 0.95)], line);
            square(at(0.35, 0.45), 2.2, mark);
            square(at(0.75, 0.6), 2.2, mark);
        }
        mode::APP => {
            p.line_segment([at(0.05, 0.1), at(0.95, 0.9)], line);
            p.line_segment([at(0.95, 0.1), at(0.05, 0.9)], line);
            square(r.center(), 3.0, line);
        }
        _ => {
            p.line_segment([at(0.05, 0.75), at(0.6, 0.05)], line);
            p.line_segment([at(0.35, 0.95), at(0.95, 0.25)], line);
        }
    }
}

/// The dialog's AutoSnap marker for snap `bit`, centred at `c`, in black lines (AutoCAD draws each
/// mode's marker beside its check box).
fn marker(p: &egui::Painter, c: Pos2, bit: u32) {
    let s = 5.3;
    let st = Stroke::new(1.0, win32::TEXT);
    let sq = |h: f32| Rect::from_center_size(c, vec2(2.0 * h, 2.0 * h));
    let x = |h: f32| {
        p.line_segment([c + vec2(-h, -h), c + vec2(h, h)], st);
        p.line_segment([c + vec2(h, -h), c + vec2(-h, h)], st);
    };
    match bit {
        mode::END => {
            p.rect_stroke(sq(s), 0.0, st, egui::StrokeKind::Middle);
        }
        mode::MID => {
            p.add(Shape::closed_line(vec![c + vec2(0.0, -s), c + vec2(s, s * 0.85), c + vec2(-s, s * 0.85)], st));
        }
        mode::CEN | mode::GCEN => {
            p.circle_stroke(c, s, st);
        }
        mode::NOD => {
            p.circle_stroke(c, s, st);
            x(s * 0.7);
        }
        mode::QUA => {
            p.add(Shape::closed_line(vec![c + vec2(0.0, -s), c + vec2(s, 0.0), c + vec2(0.0, s), c + vec2(-s, 0.0)], st));
        }
        mode::INT => {
            x(s);
        }
        mode::EXT => {
            p.line_segment([c + vec2(-s, 0.0), c + vec2(-1.5, 0.0)], st);
            for i in 0..3 {
                let x0 = c.x + 0.5 + i as f32 * 2.0;
                p.line_segment([pos2(x0, c.y), pos2(x0 + 0.8, c.y)], st);
            }
        }
        mode::INS => {
            p.line(
                vec![c + vec2(-s, -s), c + vec2(0.0, -s), c + vec2(0.0, 0.0), c + vec2(s, 0.0), c + vec2(s, s), c + vec2(-s, s), c + vec2(-s, -s)],
                st,
            );
        }
        mode::PER => {
            p.line(vec![c + vec2(-s, -s), c + vec2(-s, s), c + vec2(s, s)], st);
            p.line(vec![c + vec2(-s, 0.0), c + vec2(0.0, 0.0), c + vec2(0.0, s)], st);
        }
        mode::TAN => {
            p.circle_stroke(c + vec2(0.0, 1.0), s * 0.8, st);
            p.line_segment([c + vec2(-s, -s + 0.5), c + vec2(s, -s + 0.5)], st);
        }
        mode::NEA => {
            p.line(vec![c + vec2(-s, -s), c + vec2(s, -s), c + vec2(-s, s), c + vec2(s, s), c + vec2(-s, -s)], st);
        }
        mode::APP => {
            p.rect_stroke(sq(s), 0.0, st, egui::StrokeKind::Middle);
            x(s);
        }
        _ => {
            p.line_segment([c + vec2(-s, s * 0.6), c + vec2(-0.5, -s)], st);
            p.line_segment([c + vec2(0.5, s), c + vec2(s, -s * 0.6)], st);
        }
    }
}

/// The tabs, in order, with their widths in the capture.
const TABS: [(&str, f32); 6] = [
    ("Snap and Grid", 112.0),
    ("Polar Tracking", 110.0),
    ("Object Snap", 102.0),
    ("Dynamic Input", 110.0),
    ("Quick Properties", 125.0),
    ("Selection Cycling", 130.0),
];
/// Where the tab strip starts and where its scroll arrows begin.
const STRIP: (f32, f32) = (35.0, 668.0);
/// The dialog's size in the capture.
const SIZE: egui::Vec2 = egui::Vec2::new(747.0, 727.0);

/// What the dialog keeps while it is open.
#[derive(Clone)]
struct State {
    /// The settings when it opened, for Cancel.
    before: cadcraft_engine::Settings,
    snapunit: cadcraft_geom::Vec2,
    gridunit: cadcraft_geom::Vec2,
    tab: usize,
    /// The first tab shown in the strip.
    scroll: usize,
}

fn state_id() -> egui::Id {
    egui::Id::unique("dsettings_state")
}

/// The first tab the strip shows so tab `tab` is in view: AutoCAD shows Object Snap after Polar
/// Tracking, with Snap and Grid scrolled out.
fn scroll_for(tab: usize) -> usize {
    tab.saturating_sub(1).min(TABS.len() - 1)
}

/// The Drafting Settings dialog (DSETTINGS, OSNAP).
pub fn show(app: &mut CadApp, ctx: &egui::Context, open: &mut bool) {
    let asked = app.ui.dsettings_tab.take().map(usize::from);
    let mut st = ctx.data(|d| d.get_temp::<State>(state_id())).unwrap_or_else(|| {
        let ds = app.session.drafting_settings();
        let tab = asked.unwrap_or(0);
        State { before: app.session.settings.clone(), snapunit: ds.snapunit, gridunit: ds.gridunit, tab, scroll: scroll_for(tab) }
    });
    if let Some(tab) = asked {
        st.tab = tab.min(TABS.len() - 1);
        st.scroll = scroll_for(st.tab);
    }
    let mut done = None;
    win32::with_light(ctx, || {
        let shown = win32::window(ctx, "dsettings", crate::tl!("Drafting Settings"), SIZE, |d| {
            tab_strip(d, &mut st);
            d.page(35.0, 104.0, 713.0, 645.0);
            d.face = win32::PAGE;
            match st.tab {
                2 => object_snap_tab(app, d),
                0 | 1 | 3 => {
                    let r = d.r(50.0, 118.0, 700.0, 635.0);
                    let mut child = d.ui.new_child(egui::UiBuilder::new().max_rect(r).layout(egui::Layout::top_down(egui::Align::Min)));
                    egui::ScrollArea::vertical().id_salt("dsettings_page").show(&mut child, |ui| crate::dialogs::classic_tab(app, ui, st.tab as u8));
                }
                _ => {}
            }
            d.face = win32::FACE;
            if d.button([35.0, 674.0, 145.0, 706.0], "Op&tions...", true, false) {
                done = Some("options");
            }
            for (x, label, name) in [(365.0, "OK", "ok"), (485.0, "Cancel", "cancel"), (604.0, "&Help", "help")] {
                if d.button([x, 674.0, x + 110.0, 706.0], label, true, label == "OK") {
                    done = Some(name);
                }
            }
        });
        if let Some((_, true)) = shown {
            done = Some("cancel");
        }
    });
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) && !list_open(ctx) {
        done = Some("cancel");
    }
    match done {
        Some("cancel") => {
            app.session.settings = st.before.clone();
            for (name, before) in [("SNAPUNIT", st.snapunit), ("GRIDUNIT", st.gridunit)] {
                let now = app.session.drafting_settings();
                let current = if name == "SNAPUNIT" { now.snapunit } else { now.gridunit };
                if current != before {
                    let _ = app.run("setvar", serde_json::json!({ "name": name, "value": [before.x, before.y] }));
                }
            }
            *open = false;
        }
        Some("ok") => *open = false,
        Some("options") => {
            // Options opens on its Drafting tab, keeping what was set here.
            *open = false;
            app.ui.dialog = Some("options:drafting".into());
        }
        _ => {}
    }
    if *open {
        ctx.data_mut(|d| d.insert_temp(state_id(), st));
    } else {
        ctx.data_mut(|d| d.remove::<State>(state_id()));
    }
}

/// The tab strip from the dialog's scroll position, and its two scroll arrows.
fn tab_strip(d: &mut Dlg<'_>, st: &mut State) {
    let mut x = STRIP.0;
    let mut shown = Vec::new();
    for (i, (label, w)) in TABS.iter().enumerate().skip(st.scroll) {
        // A font wider than Segoe UI widens the tab, as the strip draws it.
        let text = d.ui.fonts_mut(|f| f.layout_no_wrap(crate::i18n::t(label).to_string(), FontId::proportional(win32::FONT), win32::TEXT)).size().x;
        let w = w.max(text * 1.5 + 14.0);
        if x + w > STRIP.1 {
            break;
        }
        shown.push((i, (x, x + w, crate::i18n::t(label))));
        x += w;
    }
    let strip: Vec<(f32, f32, &str)> = shown.iter().map(|(_, t)| *t).collect();
    let open = shown.iter().position(|(i, _)| *i == st.tab).unwrap_or(usize::MAX);
    if let Some(k) = d.tabs(&strip, 79.0, 104.0, open) {
        st.tab = shown[k].0;
    }
    let last_shown = shown.last().map_or(0, |(i, _)| *i);
    for (r, left) in [([670.0, 80.0, 691.0, 101.0], true), ([692.0, 80.0, 713.0, 101.0], false)] {
        let enabled = if left { st.scroll > 0 } else { last_shown + 1 < TABS.len() };
        let rect = d.r(r[0], r[1], r[2], r[3]);
        let resp = d.ui.interact(rect, d.id(("scroll", left)), if enabled { Sense::click() } else { Sense::hover() });
        let name = if left { crate::tl!("Scroll tabs left") } else { crate::tl!("Scroll tabs right") };
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, name));
        let p = d.ui.painter();
        p.rect_filled(rect, 0.0, if resp.hovered() && enabled { Color32::from_rgb(0xE5, 0xF1, 0xFB) } else { Color32::WHITE });
        p.rect_stroke(rect, 0.0, Stroke::new(1.0, win32::EDGE), egui::StrokeKind::Inside);
        let c = rect.center();
        let col = if enabled { win32::TEXT } else { win32::GREY };
        let tri = if left {
            vec![c + vec2(-2.5, 0.0), c + vec2(2.0, -4.0), c + vec2(2.0, 4.0)]
        } else {
            vec![c + vec2(2.5, 0.0), c + vec2(-2.0, -4.0), c + vec2(-2.0, 4.0)]
        };
        p.add(Shape::convex_polygon(tri, col, Stroke::NONE));
        if resp.clicked() {
            if left {
                st.scroll -= 1;
            } else {
                st.scroll += 1;
            }
        }
    }
}

/// The Object Snap tab.
fn object_snap_tab(app: &mut CadApp, d: &mut Dlg<'_>) {
    let s = &mut app.session.settings;
    let mut on = s.osmode & mode::OFF == 0;
    if d.check(56.0, 133.0, "Object Snap On (F3)", &mut on, true) {
        s.osmode ^= mode::OFF;
    }
    d.check(384.0, 133.0, "Object Snap Tracking On (F11)", &mut s.otrack, true);
    d.group(57.0, 166.0, 693.0, 575.0, "Object Snap modes");
    let rows = [205.0, 246.0, 288.0, 331.0, 373.0, 418.0, 458.0];
    for (k, (bit, name)) in mode::ALL.iter().enumerate() {
        let (col, row) = (k / rows.len(), k % rows.len());
        let (mx, cx) = if col == 0 { (90.0, 112.0) } else { (360.0, 384.0) };
        marker(d.ui.painter(), d.p(mx, rows[row]), *bit);
        let mut v = s.osmode & bit != 0;
        if d.check(cx, rows[row], name, &mut v, true) {
            s.osmode ^= bit;
        }
    }
    if d.button([569.0, 187.0, 679.0, 219.0], "Select All", true, false) {
        for (bit, _) in mode::ALL {
            s.osmode |= bit;
        }
    }
    if d.button([569.0, 232.0, 679.0, 264.0], "Clear All", true, false) {
        for (bit, _) in mode::ALL {
            s.osmode &= !bit;
        }
    }
    // The note on tracking, behind AutoCAD's blue information mark.
    let c = d.p(106.0, 530.0);
    let p = d.ui.painter().clone();
    p.circle_filled(c, 11.5, Color32::from_rgb(0x1E, 0x88, 0xE5));
    p.text(c + vec2(0.0, 0.5), Align2::CENTER_CENTER, "i", FontId::proportional(15.0), Color32::WHITE);
    // Wrapped in the group, as AutoCAD's note is.
    let r = d.r(144.0, 500.0, 680.0, 565.0);
    let note = crate::tl!(
        "To track from an Osnap point, pause over the point while in a command.  A tracking vector appears when you move the cursor.  To stop tracking, pause over the point again."
    );
    let galley = d.ui.fonts_mut(|f| f.layout(note.to_string(), FontId::proportional(win32::FONT), win32::TEXT, r.width()));
    let top = c.y - galley.size().y / 2.0;
    p.galley(pos2(r.left(), top), galley, win32::TEXT);
    d.ui.interact(r, d.id("note"), Sense::hover()).widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, note));
}
