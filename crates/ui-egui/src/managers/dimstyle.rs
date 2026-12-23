//! The Dimension Style Manager (DIMSTYLE): the drawing's dimension styles with a preview, Set
//! Current, New, Modify, Override, Compare, Rename and Delete. Modify, Override and New edit every
//! style variable in AutoCAD's tabs (Lines, Symbols and Arrows, Text, Fit, Primary Units,
//! Alternate Units, Tolerances), from the engine's table of dimension properties; the preview
//! draws sample dimensions with the settings being edited.

use std::hash::{Hash, Hasher};

use cadcraft_engine::doc::{DimStyle, Drawing, EntityKind};
use cadcraft_engine::properties::{DIM_PROPS, DimProp, DimPropKind, dim_options, dim_value};
use egui::{RichText, vec2};
use serde_json::{Map, Value, json};

use crate::CadApp;
use crate::theme::Tokens;

mod tabs;

/// The current style's overrides in the list.
const OVERRIDES: &str = "<style overrides>";
const STATE: &str = "dimstyle_manager";
/// The editing tabs, in AutoCAD's order.
const TABS: usize = 7;

fn tab_label(i: usize) -> &'static str {
    match i {
        0 => crate::tl!("Lines"),
        1 => crate::tl!("Symbols and Arrows"),
        2 => crate::tl!("Text"),
        3 => crate::tl!("Fit"),
        4 => crate::tl!("Primary Units"),
        5 => crate::tl!("Alternate Units"),
        _ => crate::tl!("Tolerances"),
    }
}

#[derive(Clone, Default, PartialEq)]
enum Page {
    #[default]
    List,
    New,
    Edit,
    Compare,
}

/// What the editing pages change: an existing style, the current style's overrides, or a style
/// being created.
#[derive(Clone, Default, PartialEq)]
enum Target {
    #[default]
    Modify,
    Override,
    Create,
}

#[derive(Clone, Default)]
struct State {
    page: Page,
    /// The style chosen in the list, or [`OVERRIDES`].
    selected: String,
    in_use_only: bool,
    new_name: String,
    start_with: String,
    new_annotative: bool,
    /// The style the editing pages show, its settings as edited, and what OK does with them.
    editing: String,
    target: Target,
    values: Map<String, Value>,
    original: Map<String, Value>,
    tab: usize,
    compare_with: String,
    /// Styles of attached references (`xref|name`) left out of the list.
    show_xref_styles: bool,
    /// (style, new name) while renaming.
    renaming: Option<(String, String)>,
    /// OK was clicked on an editing page: the entry the list chooses once its commands succeed
    /// (a refused value keeps the page open with every edit).
    after_ok: Option<String>,
    /// Why OK's command refused the edits, or left a value out, shown on the editing page.
    error: Option<String>,
    /// The drawing the pages were opened on ([`cadcraft_engine::DocState::uid`]).
    doc: u64,
}

fn style_json(st: &DimStyle) -> Map<String, Value> {
    match serde_json::to_value(st) {
        Ok(Value::Object(m)) => m,
        _ => Map::new(),
    }
}

fn from_json(m: &Map<String, Value>) -> DimStyle {
    serde_json::from_value(Value::Object(m.clone())).unwrap_or_default()
}

/// Names of the dimension styles some dimension (or leader) uses.
fn in_use(d: &Drawing) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let stores = std::iter::once(&d.model).chain(d.layouts.iter().map(|l| &l.entities)).chain(d.blocks.values().map(|b| &b.entities));
    for st in stores {
        for e in st.iter() {
            let name = match &e.kind {
                EntityKind::Dimension(dm) => &dm.style,
                EntityKind::Leader(l) => &l.style,
                EntityKind::Tolerance(t) => &t.style,
                _ => continue,
            };
            if !out.iter().any(|n| n.eq_ignore_ascii_case(name)) {
                out.push(name.clone());
            }
        }
    }
    out
}

pub(super) fn dialog(app: &mut CadApp, ctx: &egui::Context, open: &mut bool) -> super::Action {
    let Ok(d) = app.session.doc() else {
        super::no_drawing(ctx, crate::tl!("Dimension Style Manager"), open);
        return None;
    };
    let mut st: State = super::temp(ctx, STATE).unwrap_or_default();
    // A page left open while another drawing became active (its file tab) is cancelled, back to
    // the list: its values are the first drawing's, and OK would write them into this one.
    let uid = app.session.state().map_or(0, |s| s.uid);
    if st.page != Page::List && st.doc != uid {
        st = State::default();
    }
    st.doc = uid;
    let current = d.header.str("DIMSTYLE", "Standard");
    let overrides = d.dim_overrides();
    let valid = |n: &str| n == OVERRIDES && !overrides.is_empty() || d.dim_style(n).is_some();
    if !valid(&st.selected) {
        st.selected = current.clone();
    }
    let mut actions: Vec<(&'static str, Value)> = Vec::new();
    let title = match (&st.page, &st.target) {
        (Page::List, _) => crate::tl!("Dimension Style Manager").to_string(),
        (Page::New, _) => crate::tl!("Create New Dimension Style").to_string(),
        (Page::Edit, Target::Modify) => crate::tf!("Modify Dimension Style: {style}", style = st.editing),
        (Page::Edit, Target::Override) => crate::tf!("Override Current Style: {style}", style = st.editing),
        (Page::Edit, Target::Create) => crate::tf!("New Dimension Style: {style}", style = st.editing),
        (Page::Compare, _) => crate::tl!("Compare Dimension Styles").to_string(),
    };
    // The manager stays open under the window a button opens, as in the drafting program, and
    // takes no clicks until that window closes.
    let mut close = false;
    let listing = st.page == Page::List;
    egui::Window::new(crate::tl!("Dimension Style Manager"))
        .id(egui::Id::unique(STATE))
        .open(open)
        .default_size(vec2(780.0, 470.0))
        .resizable(false)
        .collapsible(false)
        .show(ctx, |ui| {
            ui.add_enabled_ui(listing, |ui| close = list_page(ui, d, &mut st, &current, &overrides, &mut actions));
        });
    if !listing {
        let mut child_open = true;
        egui::Window::new(title)
            .id(egui::Id::unique((STATE, "page")))
            .open(&mut child_open)
            .order(egui::Order::Foreground)
            .default_size(vec2(860.0, 560.0))
            .resizable(true)
            .collapsible(false)
            .show(ctx, |ui| match st.page {
                Page::New => new_page(ui, d, &mut st),
                Page::Edit => edit_page(ui, d, &mut st, &mut actions),
                Page::Compare => compare_page(ui, d, &mut st, &current, &overrides),
                Page::List => {}
            });
        // The window's X is Cancel.
        if !child_open {
            st.page = Page::List;
            st.error = None;
        }
    }
    if close {
        *open = false;
    }
    // Errors are echoed on the command line by `run`; a failed step stops the rest. A value the
    // command left out (`ignored`, such as a text height of 0) counts as refused too, so the page
    // stays open with the edits and says which values were not taken.
    let mut ok = true;
    for (cmd, p) in actions {
        match app.run(cmd, p) {
            Ok(r) => {
                if let Some(m) = left_out(&r) {
                    st.error = Some(m);
                    ok = false;
                    break;
                }
            }
            Err(e) => {
                st.error = Some(e);
                ok = false;
                break;
            }
        }
    }
    if let Some(selected) = st.after_ok.take()
        && ok
    {
        st.selected = selected;
        st.page = Page::List;
        st.error = None;
    }
    // Closed (the title bar's X), it opens on the list next time, not on a page left open.
    super::set_temp(ctx, STATE, if *open { st } else { State::default() });
    None
}

/// The message of a result that left some values out (`ignored`), as `dimstyle` reports them;
/// the variables' names when the command gave no message.
fn left_out(r: &Value) -> Option<String> {
    let ignored = r.get("ignored").and_then(Value::as_array).filter(|a| !a.is_empty())?;
    Some(
        r.get("message")
            .and_then(Value::as_str)
            .map_or_else(|| ignored.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", "), str::to_string),
    )
}

/// The manager's own page; returns whether Close was clicked.
fn list_page(
    ui: &mut egui::Ui,
    d: &Drawing,
    st: &mut State,
    current: &str,
    overrides: &Map<String, Value>,
    actions: &mut Vec<(&'static str, Value)>,
) -> bool {
    ui.label(crate::tf!("Current dimension style: {style}", style = current));
    ui.add_space(6.0);
    let used = in_use(d);
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_width(210.0);
            style_list(ui, d, st, current, overrides, actions, &used);
            ui.add_space(6.0);
            let list_label = ui.label(crate::tl!("List:"));
            let filter = egui::ComboBox::from_id_salt("dimstyle_list_filter")
                .width(200.0)
                .selected_text(if st.in_use_only { crate::tl!("Styles in use") } else { crate::tl!("All styles") })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut st.in_use_only, false, crate::tl!("All styles"));
                    ui.selectable_value(&mut st.in_use_only, true, crate::tl!("Styles in use"));
                });
            filter.response.labelled_by(list_label.id);
            let mut hide = !st.show_xref_styles;
            if ui.checkbox(&mut hide, crate::tl!("Don't list styles in Xrefs")).changed() {
                st.show_xref_styles = !hide;
            }
            rename_row(ui, d, st, actions);
        });
        ui.add_space(8.0);
        // The preview and description of the chosen style.
        ui.vertical(|ui| {
            let shown = if st.selected == OVERRIDES {
                d.dim_style(current).cloned().unwrap_or_default().with_overrides(overrides)
            } else {
                d.dim_style(&st.selected).cloned().unwrap_or_default()
            };
            let label = if st.selected == OVERRIDES {
                crate::tf!("Preview of: {style} (overrides)", style = current)
            } else {
                crate::tf!("Preview of: {style}", style = st.selected)
            };
            ui.label(label);
            preview(ui, d, &shown, vec2(330.0, 280.0));
            ui.add_space(6.0);
            ui.label(crate::tl!("Description"));
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.set_width(318.0);
                ui.set_min_height(60.0);
                ui.label(description(d, &st.selected, current, overrides));
            });
        });
        ui.add_space(8.0);
        ui.vertical(|ui| buttons(ui, d, st, current, overrides, actions));
    });
    ui.add_space(8.0);
    let mut close = false;
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        close = ui.add(egui::Button::new(crate::tl!("Close")).min_size(vec2(110.0, 26.0))).clicked();
    });
    close
}

/// The styles, the current style's overrides under it; each with a shortcut menu.
fn style_list(
    ui: &mut egui::Ui,
    d: &Drawing,
    st: &mut State,
    current: &str,
    overrides: &Map<String, Value>,
    actions: &mut Vec<(&'static str, Value)>,
    used: &[String],
) {
    ui.label(crate::tl!("Styles:"));
    egui::Frame::group(ui.style()).show(ui, |ui| {
        egui::ScrollArea::both().id_salt("dimstyle_list").max_height(270.0).min_scrolled_height(270.0).auto_shrink([false, false]).show(ui, |ui| {
            for s in &d.dim_styles {
                let listed = (!st.in_use_only || used.iter().any(|n| n.eq_ignore_ascii_case(&s.name)) || s.name.eq_ignore_ascii_case(current))
                    && (st.show_xref_styles || !s.name.contains('|'));
                if !listed {
                    continue;
                }
                let resp = ui
                    .horizontal(|ui| {
                        // Annotative styles carry the annotative mark before their name.
                        let (r, _) = ui.allocate_exact_size(vec2(16.0, 16.0), egui::Sense::hover());
                        if s.annotative {
                            crate::icons::paint(ui.painter(), r, crate::icons::Icon::Annotative, false);
                        }
                        ui.selectable_label(st.selected == s.name, &s.name)
                    })
                    .inner;
                if resp.clicked() {
                    st.selected = s.name.clone();
                }
                resp.context_menu(|ui| {
                    if ui.add_enabled(!s.name.eq_ignore_ascii_case(current), egui::Button::new(crate::tl!("Set Current"))).clicked() {
                        actions.push(("dimstyle.current", json!({ "name": s.name })));
                        ui.close();
                    }
                    if ui.button(crate::tl!("Rename")).clicked() {
                        st.renaming = Some((s.name.clone(), s.name.clone()));
                        ui.close();
                    }
                    if ui.add_enabled(deletable(&s.name, current, used), egui::Button::new(crate::tl!("Delete"))).clicked() {
                        actions.push(("dimstyle.delete", json!({ "name": s.name })));
                        ui.close();
                    }
                });
                if s.name.eq_ignore_ascii_case(current) && !overrides.is_empty() {
                    ui.horizontal(|ui| {
                        ui.add_space(30.0);
                        let resp = ui.selectable_label(st.selected == OVERRIDES, crate::tl!("<style overrides>"));
                        if resp.clicked() {
                            st.selected = OVERRIDES.into();
                        }
                        resp.context_menu(|ui| {
                            if ui.button(crate::tl!("Save to current style")).clicked() {
                                let mut p = overrides.clone();
                                p.insert("name".into(), json!(current));
                                actions.push(("dimstyle", Value::Object(p)));
                                ui.close();
                            }
                            if ui.button(crate::tl!("Delete")).clicked() {
                                actions.push(("dimstyle.current", json!({ "name": current })));
                                ui.close();
                            }
                        });
                    });
                }
            }
        });
    });
}

/// The name field of a style being renamed (from its shortcut menu).
fn rename_row(ui: &mut egui::Ui, d: &Drawing, st: &mut State, actions: &mut Vec<(&'static str, Value)>) {
    let Some((from, to)) = &mut st.renaming else { return };
    let from = from.clone();
    let mut done = false;
    let mut renamed = None;
    ui.horizontal(|ui| {
        let r = ui.add(egui::TextEdit::singleline(to).desired_width(130.0)).accessible_name(crate::tl!("Name"));
        let name = to.trim().to_string();
        // Only a name the rename takes: a refused one would leave the list on another style
        // (one already called that).
        let usable = !bad_name(&name) && d.dim_style(&name).is_none_or(|s| s.name.eq_ignore_ascii_case(&from));
        let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if ui.add_enabled(usable, egui::Button::new(crate::tl!("OK"))).clicked() || enter && usable {
            if name != from {
                actions.push(("dimstyle.rename", json!({ "from": from, "to": name })));
                renamed = Some(name);
            }
            done = true;
        }
    });
    if let Some(name) = renamed
        && st.selected == from
    {
        st.selected = name;
    }
    if done {
        st.renaming = None;
    }
}

/// Set Current, New..., Modify..., Override... and Compare...
fn buttons(ui: &mut egui::Ui, d: &Drawing, st: &mut State, current: &str, overrides: &Map<String, Value>, actions: &mut Vec<(&'static str, Value)>) {
    let w = vec2(110.0, 26.0);
    ui.add_space(20.0);
    let is_style = st.selected != OVERRIDES;
    if ui.add_enabled(is_style && !st.selected.eq_ignore_ascii_case(current), egui::Button::new(crate::tl!("Set Current")).min_size(w)).clicked() {
        actions.push(("dimstyle.current", json!({ "name": st.selected })));
    }
    ui.add_space(4.0);
    if ui.add(egui::Button::new(crate::tl!("New...")).min_size(w)).clicked() {
        st.start_with = if is_style { st.selected.clone() } else { current.to_string() };
        st.new_name = new_name(d, &st.start_with);
        st.new_annotative = d.dim_style(&st.start_with).is_some_and(|s| s.annotative);
        st.page = Page::New;
    }
    ui.add_space(4.0);
    if ui.add_enabled(is_style, egui::Button::new(crate::tl!("Modify...")).min_size(w)).clicked()
        && let Some(s) = d.dim_style(&st.selected)
    {
        start_edit(st, s.name.clone(), Target::Modify, style_json(s));
    }
    ui.add_space(4.0);
    if ui.add(egui::Button::new(crate::tl!("Override...")).min_size(w)).clicked()
        && let Some(s) = d.dim_style(current)
    {
        // The current settings: the style with the overrides it already has.
        start_edit(st, s.name.clone(), Target::Override, style_json(&s.with_overrides(overrides)));
        st.original = style_json(s);
    }
    ui.add_space(4.0);
    if ui.add(egui::Button::new(crate::tl!("Compare...")).min_size(w)).clicked() {
        st.compare_with = current.to_string();
        st.page = Page::Compare;
    }
}

/// A name no new dimension style can have: the engine's rule (-DIMSTYLE's; `~` is its Restore's
/// "compare with").
fn bad_name(name: &str) -> bool {
    !cadcraft_engine::cmd::usable_dim_style_name(name)
}

/// Whether style `name` can be deleted: not Standard, the current style or a style in use.
fn deletable(name: &str, current: &str, used: &[String]) -> bool {
    !name.eq_ignore_ascii_case("Standard") && !name.eq_ignore_ascii_case(current) && !used.iter().any(|n| n.eq_ignore_ascii_case(name))
}

fn start_edit(st: &mut State, name: String, target: Target, values: Map<String, Value>) {
    st.editing = name;
    st.target = target;
    st.original = values.clone();
    st.values = values;
    st.page = Page::Edit;
}

/// "Copy of <style>", numbered when that is taken.
fn new_name(d: &Drawing, base: &str) -> String {
    let first = format!("Copy of {base}");
    (1..1000).map(|i| if i == 1 { first.clone() } else { format!("{first} ({i})") }).find(|n| d.dim_style(n).is_none()).unwrap_or(first)
}

/// The chosen style's description: its name, or the current style and what its overrides change.
fn description(d: &Drawing, selected: &str, current: &str, overrides: &Map<String, Value>) -> String {
    if selected != OVERRIDES {
        let anno = if d.dim_style(selected).is_some_and(|s| s.annotative) { crate::tl!("Annotative").to_string() } else { String::new() };
        return [selected.to_string(), anno].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ");
    }
    let base = d.dim_style(current).cloned().unwrap_or_default();
    let mut parts = vec![current.to_string()];
    let values = Value::Object(style_json(&base.with_overrides(overrides)));
    for p in DIM_PROPS.iter().filter(|p| overrides.contains_key(p.field)) {
        parts.push(format!("{} = {}", crate::i18n::t(p.label), shown(p, &values)));
    }
    parts.join(" + ")
}

/// `p` of a style's `values` as the dialog shows it: a choice's label (a precision formatted for
/// its unit type, an arrowhead by name), a color's name, Yes or No.
fn shown(p: &DimProp, values: &Value) -> String {
    let v = dim_value(p, values);
    if let Some(o) = dim_options(p, values).into_iter().find(|o| o.value == v) {
        return if p.kind == DimPropKind::Precision { o.label } else { crate::i18n::t(&o.label).to_string() };
    }
    match v {
        Value::String(s) => crate::i18n::t(&s).to_string(),
        Value::Bool(b) => crate::i18n::t(if b { "Yes" } else { "No" }).to_string(),
        Value::Null => String::new(),
        v => v.to_string(),
    }
}

fn new_page(ui: &mut egui::Ui, d: &Drawing, st: &mut State) {
    let name = st.new_name.trim().to_string();
    let taken = d.dim_style(&name).is_some();
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_width(340.0);
            let name_label = ui.label(crate::tl!("New Style Name:"));
            ui.add(egui::TextEdit::singleline(&mut st.new_name).desired_width(330.0)).labelled_by(name_label.id);
            if taken {
                ui.label(RichText::new(crate::tl!("A dimension style with this name already exists.")).color(Tokens::get().text_dim));
            }
            ui.add_space(10.0);
            let start_label = ui.label(crate::tl!("Start With:"));
            let start = egui::ComboBox::from_id_salt("dimstyle_start_with").selected_text(st.start_with.clone()).width(330.0).show_ui(ui, |ui| {
                for s in &d.dim_styles {
                    ui.selectable_value(&mut st.start_with, s.name.clone(), &s.name);
                }
            });
            start.response.labelled_by(start_label.id);
            ui.add_space(10.0);
            ui.checkbox(&mut st.new_annotative, crate::tl!("Annotative"));
            ui.add_space(10.0);
            // Styles for one kind of dimension (a style family's children) are not modeled: a new
            // style is for every dimension.
            let use_label = ui.label(crate::tl!("Use for:"));
            let use_for =
                egui::ComboBox::from_id_salt("dimstyle_use_for").selected_text(crate::tl!("All dimensions")).width(330.0).show_ui(ui, |ui| {
                    let _ = ui.selectable_label(true, crate::tl!("All dimensions"));
                });
            use_for.response.labelled_by(use_label.id);
        });
        ui.add_space(16.0);
        ui.vertical(|ui| {
            let w = vec2(110.0, 26.0);
            ui.add_space(18.0);
            if ui.add_enabled(!bad_name(&name) && !taken, egui::Button::new(crate::tl!("Continue")).min_size(w)).clicked() {
                let mut values = d.dim_style(&st.start_with).map(style_json).unwrap_or_default();
                values.insert("name".into(), json!(name));
                values.insert("annotative".into(), json!(st.new_annotative));
                start_edit(st, name.clone(), Target::Create, values);
            }
            ui.add_space(4.0);
            if ui.add(egui::Button::new(crate::tl!("Cancel")).min_size(w)).clicked() {
                st.page = Page::List;
                st.error = None;
            }
        });
    });
}

fn edit_page(ui: &mut egui::Ui, d: &Drawing, st: &mut State, actions: &mut Vec<(&'static str, Value)>) {
    ui.horizontal(|ui| {
        for i in 0..TABS {
            ui.selectable_value(&mut st.tab, i, tab_label(i));
        }
    });
    ui.separator();
    let tab = st.tab;
    let editing = st.editing.clone();
    let shown = from_json(&st.values);
    let mut ed = tabs::Ed { d, editing: &editing, values: &mut st.values };
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_width(430.0);
            egui::ScrollArea::vertical().id_salt(("dimstyle_tab", tab)).max_height(430.0).auto_shrink([false, true]).show(ui, |ui| {
                tabs::left(ui, &mut ed, tab);
            });
        });
        ui.add_space(8.0);
        ui.vertical(|ui| {
            ui.set_width(330.0);
            preview(ui, d, &shown, vec2(330.0, 250.0));
            ui.add_space(6.0);
            tabs::right(ui, &mut ed, tab);
        });
    });
    ui.separator();
    if let Some(e) = &st.error {
        ui.label(RichText::new(e.as_str()).color(Tokens::get().warn));
    }
    let (mut ok, mut cancel) = (false, false);
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        let w = vec2(110.0, 26.0);
        cancel = ui.add(egui::Button::new(crate::tl!("Cancel")).min_size(w)).clicked();
        ok = ui.add(egui::Button::new(crate::tl!("OK")).min_size(w)).clicked();
    });
    if ok {
        finish_edit(d, st, actions);
    }
    if cancel {
        st.page = Page::List;
    }
}

/// OK on an editing page: the commands that keep its edits.
fn finish_edit(d: &Drawing, st: &mut State, actions: &mut Vec<(&'static str, Value)>) {
    let changed: Map<String, Value> = st
        .values
        .iter()
        .filter(|(k, v)| k.as_str() != "name" && st.original.get(k.as_str()) != Some(*v))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    match st.target {
        Target::Modify if !changed.is_empty() => {
            let mut p = changed;
            p.insert("name".into(), json!(st.editing));
            p.insert("current".into(), json!(false));
            actions.push(("dimstyle", Value::Object(p)));
        }
        // What differs from the style is the whole override set: a value set back to the
        // style's drops its override.
        Target::Override if !changed.is_empty() || !d.dim_overrides().is_empty() => {
            let mut p = changed;
            p.insert("clear".into(), json!(true));
            actions.push(("dimstyle.overrides", Value::Object(p)));
        }
        Target::Create => {
            // Every variable, so the new style is what was shown whatever the current style is.
            let mut p: Map<String, Value> = st.values.iter().filter(|(k, _)| k.as_str() != "name").map(|(k, v)| (k.clone(), v.clone())).collect();
            p.insert("name".into(), json!(st.editing));
            p.insert("current".into(), json!(false));
            actions.push(("dimstyle", Value::Object(p)));
        }
        _ => {}
    }
    st.after_ok = Some(if st.target == Target::Override { OVERRIDES.into() } else { st.editing.clone() });
}

fn compare_page(ui: &mut egui::Ui, d: &Drawing, st: &mut State, current: &str, overrides: &Map<String, Value>) {
    let mut names: Vec<String> = d.dim_styles.iter().map(|s| s.name.clone()).collect();
    // The current settings can be compared too: the current style with its overrides.
    if !overrides.is_empty() {
        names.push(OVERRIDES.to_string());
    }
    if !names.contains(&st.selected) {
        st.selected = current.to_string();
    }
    egui::Grid::new("dimstyle_compare_pick").num_columns(2).spacing(vec2(10.0, 8.0)).show(ui, |ui| {
        for (label, which, salt) in [(crate::tl!("Compare:"), 0, "dimstyle_compare_a"), (crate::tl!("With:"), 1, "dimstyle_compare_b")] {
            let l = ui.label(label);
            let value = if which == 0 { &mut st.selected } else { &mut st.compare_with };
            let combo = egui::ComboBox::from_id_salt(salt).selected_text(value.clone()).width(300.0).show_ui(ui, |ui| {
                for n in &names {
                    ui.selectable_value(value, n.clone(), n);
                }
            });
            combo.response.labelled_by(l.id);
            ui.end_row();
        }
    });
    ui.separator();
    let style = |n: &str| {
        let st = if n == OVERRIDES {
            d.dim_style(current).cloned().unwrap_or_default().with_overrides(overrides)
        } else {
            d.dim_style(n).cloned().unwrap_or_default()
        };
        Value::Object(style_json(&st))
    };
    let (a, b) = (style(&st.selected), style(&st.compare_with));
    let same = st.selected == st.compare_with;
    let rows: Vec<&DimProp> = DIM_PROPS.iter().filter(|p| same || dim_value(p, &a) != dim_value(p, &b)).collect();
    let var = |p: &DimProp| cadcraft_engine::doc::DIMVARS.iter().find(|(_, f)| *f == p.field).map_or("", |(v, _)| *v);
    let mut rows: Vec<(String, &str, String, String)> =
        rows.into_iter().map(|p| (crate::i18n::t(p.label).to_string(), var(p), shown(p, &a), shown(p, &b))).collect();
    rows.sort_by_key(|r| r.0.to_lowercase());
    ui.horizontal(|ui| {
        ui.label(if same {
            crate::tf!("All properties for dimension style \"{style}\":", style = st.selected)
        } else {
            crate::tf!("{count} differences", count = rows.len())
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            // The table as text, for pasting elsewhere.
            if ui.button(crate::tl!("Copy")).on_hover_text(crate::tl!("Copy this report to the clipboard")).clicked() {
                let text: Vec<String> =
                    rows.iter().map(|(l, v, x, y)| if same { format!("{l}\t{v}\t{x}") } else { format!("{l}\t{v}\t{x}\t{y}") }).collect();
                ui.ctx().copy_text(text.join("\n"));
            }
        });
    });
    egui::Frame::group(ui.style()).show(ui, |ui| {
        egui::ScrollArea::vertical().max_height(260.0).auto_shrink([false, false]).show(ui, |ui| {
            egui::Grid::new("dimstyle_compare").num_columns(4).striped(true).spacing(vec2(12.0, 4.0)).show(ui, |ui| {
                ui.label(RichText::new(crate::tl!("Description")).strong());
                ui.label(RichText::new(crate::tl!("Variable")).strong());
                ui.label(RichText::new(&st.selected).strong());
                if !same {
                    ui.label(RichText::new(&st.compare_with).strong());
                }
                ui.end_row();
                for (l, v, x, y) in &rows {
                    ui.label(l);
                    ui.label(*v);
                    ui.label(x);
                    if !same {
                        ui.label(y);
                    }
                    ui.end_row();
                }
            });
        });
    });
    ui.add_space(6.0);
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        if ui.add(egui::Button::new(crate::tl!("Close")).min_size(vec2(110.0, 26.0))).clicked() {
            st.page = Page::List;
        }
    });
}

/// Sample dimensions drawn with `style`: a plate with a hole and a slanted edge, dimensioned
/// linear, aligned, angular and diameter, sized to the style's text.
fn preview(ui: &mut egui::Ui, d: &Drawing, style: &DimStyle, size: egui::Vec2) {
    let (w, h) = (size.x.max(16.0) as u32, size.y.max(16.0) as u32);
    let mut hasher = std::hash::DefaultHasher::new();
    serde_json::to_string(style).unwrap_or_default().hash(&mut hasher);
    serde_json::to_string(&d.text_styles).unwrap_or_default().hash(&mut hasher);
    // The drawing area's color, as the theme and the user's model background give it.
    let bg = Tokens::get().canvas;
    (w, h, bg.to_array()).hash(&mut hasher);
    let key = hasher.finish();
    let id = egui::Id::unique(("dimstyle_preview", size.x as u32, size.y as u32));
    let cached = ui.data(|m| m.get_temp::<(u64, egui::TextureHandle)>(id)).filter(|(k, _)| *k == key).map(|(_, t)| t);
    let tex = match cached {
        Some(t) => Some(t),
        None => sample(d, style, w, h, bg).map(|img| {
            let t = ui.ctx().load_texture("dimstyle_preview", img, egui::TextureOptions::LINEAR);
            ui.data_mut(|m| m.insert_temp(id, (key, t.clone())));
            t
        }),
    };
    match tex {
        Some(t) => {
            ui.image((t.id(), size));
        }
        None => {
            ui.allocate_space(size);
        }
    }
}

fn sample(d: &Drawing, style: &DimStyle, w: u32, h: u32, bg: egui::Color32) -> Option<egui::ColorImage> {
    let mut s = cadcraft_engine::Session::new();
    {
        let doc = s.doc_mut().ok()?;
        doc.text_styles.clone_from(&d.text_styles);
        doc.linetypes.clone_from(&d.linetypes);
        doc.dim_styles = vec![DimStyle { name: "Preview".into(), ..style.clone() }].into();
        doc.header.set_str("DIMSTYLE", "Preview");
        doc.sync_dim_vars();
    }
    // Sizes in text heights, so any style's text reads at preview size.
    let text = d.text_style(&style.text_style).map(|t| t.height).filter(|h| *h > 0.0).unwrap_or(style.text_height * style.effective_scale(1.0));
    let u = if text.is_finite() && text > 1e-9 { text } else { 0.18 };
    let (l, ht) = (14.0 * u, 9.0 * u);
    let run = |s: &mut cadcraft_engine::Session, cmd: &str, p: Value| s.execute(cmd, &p).ok();
    run(&mut s, "pline", json!({ "vertices": [[0, 0], [l, 0], [l, ht * 0.6], [l * 0.7, ht], [0, ht]], "closed": true }))?;
    let c = run(&mut s, "circle", json!({ "center": [l * 0.35, ht * 0.5], "radius": ht * 0.2 }))?;
    let circle = c.get("handle").or_else(|| c.get("handles").and_then(|h| h.get(0))).cloned().unwrap_or(Value::Null);
    run(&mut s, "dimlinear", json!({ "p1": [0, 0], "p2": [l, 0], "at": [l / 2.0, -3.0 * u] }));
    run(&mut s, "dimlinear", json!({ "p1": [0, 0], "p2": [0, ht], "at": [-3.0 * u, ht / 2.0] }));
    run(&mut s, "dimaligned", json!({ "p1": [l, ht * 0.6], "p2": [l * 0.7, ht], "at": [l + 1.5 * u, ht + 1.5 * u] }));
    run(&mut s, "dimangular", json!({ "vertex": [l * 0.7, ht], "p1": [0, ht], "p2": [l, ht * 0.6], "at": [l * 0.55, ht * 0.8] }));
    run(&mut s, "dimdiameter", json!({ "handle": circle, "at": [l * 0.55, ht * 0.22] }));
    let doc = s.doc().ok()?;
    let list = cadcraft_engine::render::build(doc, &cadcraft_engine::doc::Space::Model, &cadcraft_engine::render::Options::default());
    let view = cadcraft_engine::render::raster::View::fit(&list.bounds, w, h, 0.06);
    let background = cadcraft_color::Rgb(bg.r(), bg.g(), bg.b());
    let png = cadcraft_engine::render::raster::render_png(
        &list,
        &view,
        &cadcraft_engine::render::raster::RasterOptions { background, ..Default::default() },
    )?;
    let img = image::load_from_memory(&png).ok()?.to_rgba8();
    Some(egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw()))
}
