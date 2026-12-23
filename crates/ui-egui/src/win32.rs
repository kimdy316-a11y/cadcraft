//! Light Windows dialogs, as AutoCAD draws its Options dialog and the small dialogs it opens:
//! a pale window with its own title bar, tab strip, group boxes, check boxes and radio buttons with
//! the blue fill of Windows 11, white edit and list boxes, and push buttons with access keys
//! underlined.
//!
//! The layout is absolute, in the pixels of a 150 % screen capture of the AutoCAD dialog: a
//! [`Dlg`] turns those numbers into points (÷ 1.5) from the window's corner, so each control sits
//! where AutoCAD puts it. A label may mark its access key with `&` (`"&Browse..."`): the letter
//! is underlined and the `&` is not shown or read out.

use egui::{Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2, pos2, vec2};

/// Window and dialog background.
pub const FACE: Color32 = Color32::from_rgb(0xF0, 0xF0, 0xF0);
/// The title bar.
pub const TITLE: Color32 = Color32::from_rgb(0xF0, 0xF3, 0xF8);
/// A tab page.
pub const PAGE: Color32 = Color32::from_rgb(0xF9, 0xF9, 0xF9);
/// Group box and page borders.
pub const LINE: Color32 = Color32::from_rgb(0xDC, 0xDC, 0xDC);
/// Text.
pub const TEXT: Color32 = Color32::from_rgb(0x00, 0x00, 0x00);
/// Greyed-out text.
pub const GREY: Color32 = Color32::from_rgb(0xA0, 0xA0, 0xA0);
/// Check box, radio button and slider blue.
pub const BLUE: Color32 = Color32::from_rgb(0x00, 0x5F, 0xB8);
/// The slider thumb.
pub const THUMB: Color32 = Color32::from_rgb(0x00, 0x78, 0xD4);
/// Selected list item.
pub const SELECT: Color32 = Color32::from_rgb(0x00, 0x78, 0xD7);
/// Button face.
pub const BUTTON: Color32 = Color32::from_rgb(0xFD, 0xFD, 0xFD);
/// Button and edit borders.
pub const EDGE: Color32 = Color32::from_rgb(0xD0, 0xD0, 0xD0);
/// Drawing-area previews (pickbox, grips, AutoSnap marker).
pub const PREVIEW: Color32 = Color32::from_rgb(0x21, 0x28, 0x30);

/// Text size in points (Segoe UI 9 pt).
pub const FONT: f32 = 12.0;
/// The capture's scale.
const SCALE: f32 = 1.5;

/// The light style the dialog and its pop-ups are drawn in. [`with_light`] puts it in place while
/// a dialog is shown.
pub fn light_style(base: &egui::Style) -> egui::Style {
    let mut s = base.clone();
    let mut v = egui::Visuals::light();
    v.window_fill = FACE;
    v.panel_fill = FACE;
    v.extreme_bg_color = Color32::WHITE;
    v.override_text_color = Some(TEXT);
    v.selection.bg_fill = SELECT;
    v.selection.stroke = Stroke::new(1.0, Color32::WHITE);
    v.widgets.inactive.bg_fill = BUTTON;
    v.widgets.inactive.weak_bg_fill = BUTTON;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, EDGE);
    v.widgets.hovered.bg_fill = Color32::from_rgb(0xE5, 0xF1, 0xFB);
    v.widgets.hovered.weak_bg_fill = Color32::from_rgb(0xE5, 0xF1, 0xFB);
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, THUMB);
    v.window_stroke = Stroke::new(1.0, Color32::from_rgb(0x3F, 0x40, 0x44));
    v.popup_shadow = egui::epaint::Shadow { offset: [0, 2], blur: 6, spread: 0, color: Color32::from_black_alpha(50) };
    v.window_corner_radius = CornerRadius::same(7);
    v.menu_corner_radius = CornerRadius::same(4);
    s.visuals = v;
    s.spacing.item_spacing = vec2(0.0, 0.0);
    s
}

/// Run `f` with the light style in place, then put the app's style back.
pub fn with_light<R>(ctx: &egui::Context, f: impl FnOnce() -> R) -> R {
    let saved = ctx.global_style();
    ctx.set_global_style(light_style(&saved));
    let r = f();
    ctx.set_global_style(saved);
    r
}

/// `label` without its `&`, and the index (in chars) of the access key, if any.
pub fn plain(label: &str) -> (String, Option<usize>) {
    let mut out = String::with_capacity(label.len());
    let mut key = None;
    let mut chars = label.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '&' {
            if chars.peek() == Some(&'&') {
                chars.next();
                out.push('&');
            } else if key.is_none() {
                key = Some(out.chars().count());
            }
            continue;
        }
        out.push(c);
    }
    (out, key)
}

/// The window's frame: the light face, a thin dark edge and rounded corners.
pub fn frame() -> egui::Frame {
    egui::Frame {
        fill: FACE,
        stroke: Stroke::new(1.0, Color32::from_rgb(0x3F, 0x40, 0x44)),
        corner_radius: CornerRadius::same(7),
        shadow: egui::epaint::Shadow { offset: [0, 6], blur: 24, spread: 0, color: Color32::from_black_alpha(90) },
        inner_margin: egui::Margin::ZERO,
        outer_margin: egui::Margin::ZERO,
    }
}

/// Show a light dialog window of `size` (capture pixels) titled `title`, centred the first time.
/// Returns what `add` returns, and whether the title bar's × was pressed.
pub fn window<R>(ctx: &egui::Context, id: &str, title: &str, size: Vec2, add: impl FnOnce(&mut Dlg<'_>) -> R) -> Option<(R, bool)> {
    window_in(ctx, id, title, size, egui::Order::Middle, add)
}

/// [`window`] drawn in layer `order`: over an editor that floats over the drawing.
pub fn window_in<R>(
    ctx: &egui::Context,
    id: &str,
    title: &str,
    size: Vec2,
    order: egui::Order,
    add: impl FnOnce(&mut Dlg<'_>) -> R,
) -> Option<(R, bool)> {
    let pts = size / SCALE;
    let center = ctx.content_rect().center();
    let r = egui::Window::new(title)
        .id(egui::Id::unique(("win32", id)))
        .title_bar(false)
        .resizable(false)
        .collapsible(false)
        .frame(frame())
        .fixed_size(pts)
        .default_pos(center - pts / 2.0)
        .order(order)
        .show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(pts, Sense::hover());
            let mut d = Dlg { ui, origin: rect.min, ox: 0.0, oy: 0.0, id: egui::Id::unique(("win32", id)), face: FACE };
            let close = d.title_bar(title, size.x);
            (add(&mut d), close)
        });
    // Esc closes the dialog on top, as the window's × does (a list or menu open in it takes
    // the Esc first), as Windows dialogs close.
    let on_top = r.as_ref().is_some_and(|r| ctx.memory(|m| m.areas().top_layer_id(order)) == Some(r.response.layer_id));
    let esc = on_top && !egui::Popup::is_any_open(ctx) && !crate::keys::recording(ctx) && crate::framework::escape_pressed(ctx);
    r.and_then(|r| r.inner).map(|(v, close)| (v, close || esc))
}

/// Absolute layout of one dialog in capture pixels.
pub struct Dlg<'a> {
    pub ui: &'a mut egui::Ui,
    origin: Pos2,
    /// Where the window's top-left corner is in the capture the numbers come from.
    ox: f32,
    oy: f32,
    id: egui::Id,
    /// What group boxes sit on (their titles' backing): the dialog face, or a tab page.
    pub face: Color32,
}

impl Dlg<'_> {
    /// Measure the controls that follow from a capture whose window corner is at (`x`, `y`).
    pub fn offset(&mut self, x: f32, y: f32) {
        self.ox = x;
        self.oy = y;
    }

    /// A point from capture pixels.
    pub fn p(&self, x: f32, y: f32) -> Pos2 {
        pos2(self.origin.x + (x - self.ox) / SCALE, self.origin.y + (y - self.oy) / SCALE)
    }

    /// A rectangle from capture pixels (corners).
    pub fn r(&self, x0: f32, y0: f32, x1: f32, y1: f32) -> Rect {
        Rect::from_min_max(self.p(x0, y0), self.p(x1, y1))
    }

    /// A stable id for the control named `key`.
    pub fn id(&self, key: impl std::hash::Hash + std::fmt::Debug) -> egui::Id {
        self.id.with(key)
    }

    fn painter(&self) -> &egui::Painter {
        self.ui.painter()
    }

    /// The title bar: the app's mark, the title and the close button. True when × was pressed.
    fn title_bar(&mut self, title: &str, width: f32) -> bool {
        let bar = self.r(0.0, 0.0, width, 40.0);
        self.painter().rect_filled(bar, CornerRadius { nw: 7, ne: 7, sw: 0, se: 0 }, TITLE);
        // Our own mark: a red tile with a white C.
        let mark = self.r(13.0, 8.0, 35.0, 30.0);
        self.painter().rect_filled(mark, 2.0, Color32::from_rgb(0xC8, 0x1E, 0x3A));
        self.painter().text(mark.center(), Align2::CENTER_CENTER, "C", FontId::proportional(11.0), Color32::WHITE);
        self.painter().text(self.p(45.0, 20.0), Align2::LEFT_CENTER, title, FontId::proportional(FONT + 0.5), TEXT);
        let x = self.r(width - 46.0, 1.0, width - 1.0, 39.0);
        let resp = self.ui.interact(x, self.id("close"), Sense::click());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, crate::tl!("Close")));
        if resp.hovered() {
            self.painter().rect_filled(x, CornerRadius { nw: 0, ne: 7, sw: 0, se: 0 }, Color32::from_rgb(0xC4, 0x2B, 0x1C));
        }
        let c = x.center();
        let col = if resp.hovered() { Color32::WHITE } else { TEXT };
        for (a, b) in [(vec2(-5.0, -5.0), vec2(5.0, 5.0)), (vec2(-5.0, 5.0), vec2(5.0, -5.0))] {
            self.painter().line_segment([c + a, c + b], Stroke::new(1.0, col));
        }
        resp.clicked()
    }

    /// Text at left `x`, centred on `y`, its access key underlined.
    pub fn text(&mut self, x: f32, y: f32, label: &str, enabled: bool) -> Rect {
        let at = self.p(x, y);
        paint_label(self.ui, at, label, if enabled { TEXT } else { GREY })
    }

    /// Text right-aligned or centred in a rectangle (capture pixels).
    pub fn text_in(&mut self, r: Rect, label: &str, align: Align2, color: Color32) {
        let (t, _) = plain(label);
        let pos = align.pos_in_rect(&r.shrink2(vec2(3.0, 0.0)));
        self.painter().text(pos, align, t, FontId::proportional(FONT), color);
    }

    /// A tab page (the area under the tab strip).
    pub fn page(&mut self, x0: f32, y0: f32, x1: f32, y1: f32) {
        let r = self.r(x0, y0, x1, y1);
        self.painter().rect_filled(r, 0.0, PAGE);
        self.painter().rect_stroke(r, 0.0, Stroke::new(1.0, LINE), StrokeKind::Inside);
    }

    /// The tab strip: labels from left `x` positions on the row centred at `y`; the open one is
    /// raised. Returns the clicked tab.
    pub fn tabs(&mut self, tabs: &[(f32, f32, &str)], y0: f32, y1: f32, open: usize) -> Option<usize> {
        let mut clicked = None;
        // A font wider than Segoe UI pushes the tabs right instead of overlapping them.
        let mut shift = 0.0;
        for (i, (x0, x1, label)) in tabs.iter().enumerate() {
            let on = i == open;
            let width = layout(self.ui, &plain(label).0, None, TEXT).size().x * SCALE + 14.0;
            let (x0, x1) = (x0 + shift, (x1 + shift).max(x0 + shift + width));
            shift = x1 - tabs[i].1;
            let (x0, x1) = (&x0, &x1);
            let r = if on { self.r(*x0 - 2.0, y0 - 2.0, *x1 + 2.0, y1 + 2.0) } else { self.r(*x0, y0, *x1, y1) };
            let resp = self.ui.interact(r, self.id(("tab", i)), Sense::click());
            let (t, _) = plain(label);
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::ListBoxOption, true, on, &t));
            if on {
                self.painter().rect_filled(r, 0.0, Color32::WHITE);
                self.painter().rect_stroke(r, 0.0, Stroke::new(1.0, LINE), StrokeKind::Inside);
            } else if resp.hovered() {
                self.painter().rect_filled(r, 0.0, Color32::from_rgb(0xE5, 0xF1, 0xFB));
            }
            if !on && i + 1 != open && i + 1 < tabs.len() {
                let x = r.right();
                self.painter().line_segment([pos2(x, r.top() + 3.0), pos2(x, r.bottom() - 3.0)], Stroke::new(1.0, LINE));
            }
            self.painter().text(r.center(), Align2::CENTER_CENTER, t, FontId::proportional(FONT), TEXT);
            if resp.clicked() {
                clicked = Some(i);
            }
        }
        clicked
    }

    /// A group box: a thin frame from (`x0`, `y0`) to (`x1`, `y1`) with `title` over its top edge.
    pub fn group(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, title: &str) {
        let r = self.r(x0, y0, x1, y1);
        let label = self.p(x0 + 9.0, y0);
        let (t, key) = plain(title);
        let galley = layout(self.ui, &t, key, TEXT);
        let gap = Rect::from_min_size(pos2(label.x - 3.0, r.top() - 1.0), vec2(galley.size().x + 6.0, 2.0));
        let p = self.painter();
        p.rect_stroke(r, 0.0, Stroke::new(1.0, LINE), StrokeKind::Inside);
        p.rect_filled(gap, 0.0, self.face);
        p.galley(pos2(label.x, label.y - galley.size().y / 2.0), galley, TEXT);
    }

    /// A check box whose box's left edge is at `x`, centred on `y`. True when it changed.
    pub fn check(&mut self, x: f32, y: f32, label: &str, on: &mut bool, enabled: bool) -> bool {
        let boxr = Rect::from_center_size(self.p(x + 10.0, y), vec2(13.5, 13.5));
        let text = self.p(x + 24.0, y);
        let (t, key) = plain(label);
        let galley = layout(self.ui, &t, key, if enabled { TEXT } else { GREY });
        let hit = boxr.union(Rect::from_min_size(pos2(text.x, text.y - galley.size().y / 2.0), galley.size()));
        let resp = self.ui.interact(hit, self.id(("check", label)), if enabled { Sense::click() } else { Sense::hover() });
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, enabled, *on, &t));
        let changed = enabled && resp.clicked();
        if changed {
            *on = !*on;
        }
        paint_check(self.painter(), boxr, *on, enabled, resp.hovered());
        self.painter().galley(pos2(text.x, text.y - galley.size().y / 2.0), galley, TEXT);
        changed
    }

    /// A radio button whose circle's left edge is at `x`, centred on `y`. True when clicked.
    pub fn radio(&mut self, x: f32, y: f32, label: &str, on: bool, enabled: bool) -> bool {
        let c = self.p(x + 10.0, y);
        let circle = Rect::from_center_size(c, vec2(13.5, 13.5));
        let text = self.p(x + 24.0, y);
        let (t, key) = plain(label);
        let galley = layout(self.ui, &t, key, if enabled { TEXT } else { GREY });
        let hit = circle.union(Rect::from_min_size(pos2(text.x, text.y - galley.size().y / 2.0), galley.size()));
        let resp = self.ui.interact(hit, self.id(("radio", label)), if enabled { Sense::click() } else { Sense::hover() });
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, enabled, on, &t));
        let p = self.painter();
        if on {
            p.circle_filled(c, 6.75, if enabled { BLUE } else { GREY });
            p.circle_filled(c, if resp.hovered() { 3.5 } else { 3.0 }, Color32::WHITE);
        } else {
            p.circle_filled(c, 6.75, Color32::WHITE);
            p.circle_stroke(c, 6.25, Stroke::new(1.0, if enabled { Color32::from_rgb(0x8A, 0x8A, 0x8A) } else { GREY }));
        }
        p.galley(pos2(text.x, text.y - galley.size().y / 2.0), galley, TEXT);
        enabled && resp.clicked()
    }

    /// A push button. `default` draws the blue edge of the default button. True when clicked.
    pub fn button(&mut self, r: [f32; 4], label: &str, enabled: bool, default: bool) -> bool {
        self.button_aligned(r, label, enabled, default, Align2::CENTER_CENTER)
    }

    /// A push button showing a picture instead of a label; `name` is what a screen reader says.
    pub fn icon_button(&mut self, r: [f32; 4], name: &str, icon: crate::icons::Icon, enabled: bool) -> bool {
        let rect = self.r(r[0], r[1], r[2], r[3]);
        let resp = self.ui.interact(rect, self.id(("icon_button", name)), if enabled { Sense::click() } else { Sense::hover() });
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, name));
        let fill = if resp.hovered() && enabled { Color32::from_rgb(0xE5, 0xF1, 0xFB) } else { BUTTON };
        self.painter().rect_filled(rect, 4.0, fill);
        self.painter().rect_stroke(rect, 4.0, Stroke::new(1.0, EDGE), StrokeKind::Inside);
        crate::icons::paint_on_light(self.painter(), rect.shrink(4.0), icon, !enabled);
        let resp = resp.on_hover_text(name);
        enabled && resp.clicked()
    }

    /// A push button whose label sits at `align` (AutoCAD left-aligns a few).
    pub fn button_aligned(&mut self, r: [f32; 4], label: &str, enabled: bool, default: bool, align: Align2) -> bool {
        let rect = self.r(r[0], r[1], r[2], r[3]);
        let (t, key) = plain(label);
        let resp =
            self.ui.interact(rect, self.id(("button", label, r[0] as i32, r[1] as i32)), if enabled { Sense::click() } else { Sense::hover() });
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, &t));
        let fill = if !enabled {
            Color32::from_rgb(0xF5, 0xF5, 0xF5)
        } else if resp.is_pointer_button_down_on() {
            Color32::from_rgb(0xCC, 0xE4, 0xF7)
        } else if resp.hovered() {
            Color32::from_rgb(0xE5, 0xF1, 0xFB)
        } else {
            BUTTON
        };
        let edge = if default && enabled { THUMB } else { EDGE };
        self.painter().rect_filled(rect, 4.0, fill);
        self.painter().rect_stroke(rect, 4.0, Stroke::new(1.0, edge), StrokeKind::Inside);
        let galley = layout(self.ui, &t, key, if enabled { TEXT } else { GREY });
        let inner = rect.shrink2(vec2(5.0, 0.0));
        let pos = align.anchor_size(align.pos_in_rect(&inner), galley.size()).min;
        self.painter().galley(pos, galley, TEXT);
        enabled && resp.clicked()
    }

    /// A one-line edit box. `name` is what a screen reader calls it. Returns the response.
    pub fn edit(&mut self, r: [f32; 4], text: &mut String, name: &str, enabled: bool) -> egui::Response {
        let rect = self.r(r[0], r[1], r[2], r[3]);
        let p = self.painter();
        p.rect_filled(rect, 3.0, if enabled { Color32::WHITE } else { Color32::from_rgb(0xF5, 0xF5, 0xF5) });
        p.rect_stroke(rect, 3.0, Stroke::new(1.0, EDGE), StrokeKind::Inside);
        p.line_segment(
            [pos2(rect.left() + 2.0, rect.bottom() - 0.5), pos2(rect.right() - 2.0, rect.bottom() - 0.5)],
            Stroke::new(1.0, Color32::from_rgb(0x86, 0x86, 0x86)),
        );
        let edit = egui::TextEdit::singleline(text)
            .id(self.id(("edit", name)))
            .frame(egui::Frame::NONE)
            .margin(egui::Margin { left: 4, right: 3, top: 0, bottom: 0 })
            .font(FontId::proportional(FONT))
            .text_color(if enabled { TEXT } else { GREY })
            .align(Align2::LEFT_CENTER);
        let resp = self.ui.add_enabled_ui(enabled, |ui| ui.put(rect.shrink(1.0), edit)).inner;
        let n = plain(name).0;
        resp.widget_info(|| {
            let mut w = egui::WidgetInfo::text_edit(enabled, "", text.as_str(), "");
            w.label = Some(n.clone());
            w
        });
        resp
    }

    /// A drop-down list. `items` are the choices; `selected` is shown. Returns the chosen index.
    /// `swatch` paints a little picture before an item (colours, printers).
    pub fn combo(
        &mut self,
        r: [f32; 4],
        name: &str,
        selected: &str,
        items: &[String],
        enabled: bool,
        swatch: Option<&dyn Fn(&egui::Painter, Rect, usize)>,
    ) -> Option<usize> {
        let rect = self.r(r[0], r[1], r[2], r[3]);
        let resp = self.ui.interact(rect, self.id(("combo", name)), if enabled { Sense::click() } else { Sense::hover() });
        let n = plain(name).0;
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, enabled, n.as_str()));
        let p = self.painter();
        p.rect_filled(rect, 3.0, if resp.hovered() && enabled { Color32::from_rgb(0xF7, 0xFB, 0xFE) } else { BUTTON });
        p.rect_stroke(rect, 3.0, Stroke::new(1.0, if resp.hovered() && enabled { THUMB } else { EDGE }), StrokeKind::Inside);
        let mut text_x = rect.left() + 3.0;
        if let Some(sw) = swatch
            && let Some(i) = items.iter().position(|s| s == selected)
        {
            let s = Rect::from_min_size(pos2(rect.left() + 3.0, rect.center().y - 6.5), vec2(13.0, 13.0));
            sw(p, s, i);
            text_x = s.right() + 5.0;
        }
        p.text(pos2(text_x, rect.center().y), Align2::LEFT_CENTER, selected, FontId::proportional(FONT), if enabled { TEXT } else { GREY });
        let c = pos2(rect.right() - 11.0, rect.center().y);
        let col = if enabled { Color32::from_rgb(0x60, 0x60, 0x60) } else { GREY };
        p.line_segment([c + vec2(-4.0, -2.0), c + vec2(0.0, 2.0)], Stroke::new(1.0, col));
        p.line_segment([c + vec2(0.0, 2.0), c + vec2(4.0, -2.0)], Stroke::new(1.0, col));
        let mut chosen = None;
        if enabled {
            egui::Popup::menu(&resp).width(rect.width()).gap(0.0).show(|ui| {
                ui.set_min_width(rect.width() - 8.0);
                for (i, item) in items.iter().enumerate() {
                    let (row, rr) = ui.allocate_exact_size(vec2(ui.available_width(), 17.0), Sense::click());
                    let on = item == selected;
                    rr.widget_info(|| egui::WidgetInfo::selected(egui::Role::ListBoxOption, true, on, item));
                    let hover = rr.hovered();
                    if hover || on {
                        ui.painter().rect_filled(
                            row,
                            2.0,
                            if hover { Color32::from_rgb(0xE5, 0xF1, 0xFB) } else { Color32::from_rgb(0xEE, 0xEE, 0xEE) },
                        );
                    }
                    let mut x = row.left() + 4.0;
                    if let Some(sw) = swatch {
                        let s = Rect::from_min_size(pos2(x, row.center().y - 6.0), vec2(12.0, 12.0));
                        sw(ui.painter(), s, i);
                        x = s.right() + 5.0;
                    }
                    ui.painter().text(pos2(x, row.center().y), Align2::LEFT_CENTER, item, FontId::proportional(FONT), TEXT);
                    if rr.clicked() {
                        chosen = Some(i);
                        ui.close();
                    }
                }
            });
        }
        chosen
    }

    /// A horizontal slider: its track runs from `x0` to `x1` on `y`; `value` moves in `range`
    /// (whole steps). True when it moved.
    pub fn slider(&mut self, x0: f32, x1: f32, y: f32, name: &str, value: &mut f32, range: std::ops::RangeInclusive<f32>) -> bool {
        let a = self.p(x0, y);
        let b = self.p(x1, y);
        let hit = Rect::from_min_max(pos2(a.x - 6.0, a.y - 10.0), pos2(b.x + 6.0, a.y + 10.0));
        let resp = self.ui.interact(hit, self.id(("slider", name)), Sense::click_and_drag());
        let (lo, hi) = (*range.start(), *range.end());
        resp.widget_info(|| {
            let mut w = egui::WidgetInfo::labeled(egui::Role::Slider, true, name);
            w.value = Some(f64::from(*value));
            w
        });
        let mut changed = false;
        if let Some(pos) = resp.interact_pointer_pos()
            && (resp.dragged() || resp.clicked())
        {
            let f = ((pos.x - a.x) / (b.x - a.x)).clamp(0.0, 1.0);
            let v = (lo + f * (hi - lo)).round();
            if (v - *value).abs() > f32::EPSILON {
                *value = v;
                changed = true;
            }
        }
        let p = self.painter();
        let track = Rect::from_min_max(pos2(a.x, a.y - 1.5), pos2(b.x, a.y + 1.5));
        p.rect_filled(track, 1.0, Color32::from_rgb(0xE0, 0xE0, 0xE0));
        p.rect_stroke(track, 1.0, Stroke::new(1.0, Color32::from_rgb(0xD0, 0xD0, 0xD0)), StrokeKind::Outside);
        let f = if hi > lo { ((*value - lo) / (hi - lo)).clamp(0.0, 1.0) } else { 0.0 };
        let x = a.x + f * (b.x - a.x);
        p.rect_filled(Rect::from_center_size(pos2(x, a.y), vec2(11.0, 22.0)), 2.0, THUMB);
        changed
    }

    /// A dark preview square (pickbox, grip, marker and aperture sizes); returns its rectangle
    /// for the picture.
    pub fn preview(&mut self, r: [f32; 4]) -> Rect {
        let rect = self.r(r[0], r[1], r[2], r[3]);
        self.painter().rect_filled(rect, 0.0, PREVIEW);
        rect
    }

    /// A small picture next to a control: AutoCAD's mark that a setting is saved in the drawing.
    pub fn drawing_mark(&mut self, x: f32, y: f32) {
        let r = Rect::from_min_size(self.p(x, y), vec2(15.0, 17.0));
        let p = self.painter();
        p.rect_filled(Rect::from_min_max(r.min, pos2(r.max.x, r.center().y + 1.0)), 0.0, Color32::from_rgb(0x2D, 0x6C, 0xB5));
        p.rect_filled(Rect::from_min_max(pos2(r.min.x, r.center().y + 1.0), r.max), 0.0, Color32::from_rgb(0xF2, 0xB1, 0x2B));
        let c = r.center() + vec2(0.0, -2.0);
        p.line_segment([c + vec2(-4.0, 0.0), c + vec2(4.0, 0.0)], Stroke::new(1.2, Color32::WHITE));
        p.line_segment([c + vec2(0.0, -4.0), c + vec2(0.0, 4.0)], Stroke::new(1.2, Color32::WHITE));
    }

    /// Bottom-right OK, Cancel, Apply and Help buttons at AutoCAD's places. Returns the one
    /// pressed.
    pub fn ok_cancel_apply_help(&mut self, y0: f32, y1: f32, xs: [f32; 4], w: f32, apply: bool) -> Option<&'static str> {
        let mut out = None;
        for (x, label, name, enabled) in
            [(xs[0], "OK", "OK", true), (xs[1], "Cancel", "Cancel", true), (xs[2], "&Apply", "Apply", apply), (xs[3], "&Help", "Help", true)]
        {
            if self.button([x, y0, x + w, y1], label, enabled, label == "OK") {
                out = Some(name);
            }
        }
        out
    }
}

/// Lay out `text` with the char at `key` underlined.
fn layout(ui: &egui::Ui, text: &str, key: Option<usize>, color: Color32) -> std::sync::Arc<egui::Galley> {
    let font = FontId::proportional(FONT);
    let mut job = egui::text::LayoutJob::default();
    let plain = egui::TextFormat { font_id: font.clone(), color, ..Default::default() };
    match key {
        Some(k) => {
            let split = |n: usize| text.char_indices().nth(n).map_or(text.len(), |(i, _)| i);
            let (a, b) = (split(k), split(k + 1));
            job.append(&text[..a], 0.0, plain.clone());
            job.append(&text[a..b], 0.0, egui::TextFormat { underline: Stroke::new(1.0, color), ..plain.clone() });
            job.append(&text[b..], 0.0, plain);
        }
        None => job.append(text, 0.0, plain),
    }
    ui.fonts_mut(|f| f.layout_job(job))
}

/// Paint `label` at `at` (left, vertical centre); returns its rectangle.
pub fn paint_label(ui: &egui::Ui, at: Pos2, label: &str, color: Color32) -> Rect {
    let (t, key) = plain(label);
    let galley = layout(ui, &t, key, color);
    let r = Rect::from_min_size(pos2(at.x, at.y - galley.size().y / 2.0), galley.size());
    ui.painter().galley(r.min, galley, color);
    r
}

/// A Windows 11 check box.
pub fn paint_check(p: &egui::Painter, r: Rect, on: bool, enabled: bool, hover: bool) {
    if on {
        p.rect_filled(
            r,
            3.0,
            if !enabled {
                GREY
            } else if hover {
                Color32::from_rgb(0x19, 0x6E, 0xBF)
            } else {
                BLUE
            },
        );
        let a = r.left_center() + vec2(3.0, 0.3);
        let b = pos2(r.left() + 5.8, r.bottom() - 3.6);
        let c = pos2(r.right() - 3.0, r.top() + 3.8);
        p.line_segment([a, b], Stroke::new(1.3, Color32::WHITE));
        p.line_segment([b, c], Stroke::new(1.3, Color32::WHITE));
    } else {
        p.rect_filled(r, 3.0, if hover && enabled { Color32::from_rgb(0xF3, 0xF3, 0xF3) } else { Color32::WHITE });
        p.rect_stroke(r, 3.0, Stroke::new(1.0, if enabled { Color32::from_rgb(0x8A, 0x8A, 0x8A) } else { GREY }), StrokeKind::Inside);
    }
}

/// The AutoCAD Color Index colour `aci` (1–255) for swatches.
pub fn aci(aci: u8) -> Color32 {
    let c = cadcraft_color::aci_rgb(aci);
    Color32::from_rgb(c.0, c.1, c.2)
}
