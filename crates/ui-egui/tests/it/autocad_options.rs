//! The Options dialog laid out as AutoCAD LT's: its eight tabs, OK/Cancel/Apply, and settings
//! that change the drawing area as they are edited and go back on Cancel.

use cadcraft_engine::Session;
use cadcraft_ui_egui::{CadApp, Services};
use egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

fn harness(tab: &str) -> Harness<'static, CadApp> {
    let mut app = CadApp::new(Session::new(), Services::default());
    app.ui.in_window_menu = false;
    app.ui.dialog = Some(format!("options:{tab}"));
    let shots = std::env::var_os("CADCRAFT_OPTIONS_SHOTS").is_some();
    let builder = Harness::builder().with_context_setup(cadcraft_ui_egui::framework::install_headless).with_size(vec2(1000.0, 760.0));
    let builder = if shots { builder.wgpu() } else { builder };
    let mut h = builder.build_ui_state(
        |ui, app: &mut CadApp| {
            app.logic(&ui.ctx().clone());
            app.ui(ui);
        },
        app,
    );
    h.run_steps(3);
    h
}

fn shot(h: &mut Harness<'static, CadApp>, name: &str) {
    if let Some(d) = std::env::var_os("CADCRAFT_OPTIONS_SHOTS").map(std::path::PathBuf::from) {
        std::fs::create_dir_all(&d).unwrap();
        h.render().unwrap().save(d.join(format!("{name}.png"))).unwrap();
    }
}

/// Every tab shows its groups, and clicking a tab opens it.
#[test]
fn the_eight_tabs_show_autocads_groups() {
    let mut h = harness("display");
    for (tab, label, group) in [
        ("files", "Files", "Search paths, file names, and file locations:"),
        ("display", "Display", "Window Elements"),
        ("opensave", "Open and Save", "File Safety Precautions"),
        ("plot", "Plot and Publish", "Plot to file"),
        ("system", "System", "Layout Regen Options"),
        ("preferences", "User Preferences", "Priority for Coordinate Data Entry"),
        ("drafting", "Drafting", "AutoTrack Settings"),
        ("selection", "Selection", "Selection modes"),
    ] {
        h.get_by_label(label).click();
        h.run_steps(3);
        assert_eq!(h.state().ui.dialog.as_deref(), Some(format!("options:{tab}").as_str()));
        shot(&mut h, tab);
        assert!(h.query_by_label_contains(group).is_some() || painted(&mut h, group), "{tab} shows {group}");
    }
}

/// Whether `text` was painted (group titles are painted, not widgets).
fn painted(h: &mut Harness<'static, CadApp>, text: &str) -> bool {
    let out = h.output().shapes.clone();
    out.iter().any(|s| shape_has(&s.shape, text))
}

fn shape_has(shape: &egui::Shape, text: &str) -> bool {
    match shape {
        egui::Shape::Text(t) => t.galley.text().contains(text),
        egui::Shape::Vec(v) => v.iter().any(|s| shape_has(s, text)),
        _ => false,
    }
}

/// A change shows at once and enables Apply; Cancel puts it back.
#[test]
fn cancel_puts_back_what_the_dialog_changed() {
    let mut h = harness("selection");
    let before = h.state().session.settings.pickfirst;
    h.get_by_label("Noun/verb selection").click();
    h.run_steps(3);
    assert_ne!(h.state().session.settings.pickfirst, before, "the change applies at once");
    h.get_by_label("Cancel").click();
    h.run_steps(3);
    assert_eq!(h.state().session.settings.pickfirst, before, "Cancel puts it back");
    assert!(h.state().ui.dialog.is_none());
}

/// OK keeps the change, and so does Apply followed by Cancel.
#[test]
fn ok_and_apply_keep_the_change() {
    let mut h = harness("drafting");
    let before = h.state().session.settings.osnaphatch;
    h.get_by_label("Ignore hatch objects").click();
    h.run_steps(3);
    h.get_by_label("Apply").click();
    h.run_steps(3);
    h.get_by_label("Cancel").click();
    h.run_steps(3);
    assert_ne!(h.state().session.settings.osnaphatch, before, "Apply made it stick");
    let mut h = harness("display");
    h.get_by_label("Display File Tabs").click();
    h.run_steps(3);
    let tabs = h.state().ui.show_file_tabs;
    h.get_by_label("OK").click();
    h.run_steps(3);
    assert_eq!(h.state().ui.show_file_tabs, tabs);
    assert!(h.state().ui.dialog.is_none());
}

/// Settings CADCraft doesn't act on yet keep what the user chose.
#[test]
fn a_kept_setting_remembers_the_choice() {
    let mut h = harness("system");
    h.get_by_label("Beep on error in user input").click();
    h.run_steps(3);
    h.get_by_label("OK").click();
    h.run_steps(3);
    assert_eq!(h.state().ui.autocad_options.get("BEEPERROR"), Some(&serde_json::json!(true)));
}

/// The sub-dialogs open from their buttons; Drawing Window Colors sets the model background.
#[test]
fn colors_sets_the_model_space_background() {
    let mut h = harness("display");
    h.get_by_label("Colors...").click();
    h.run_steps(3);
    shot(&mut h, "colors");
    h.get(egui_kittest::kittest::by().role(egui::accesskit::Role::ComboBox).label("Color")).click();
    h.run_steps(3);
    h.get_by_label("Red").click();
    h.run_steps(3);
    assert!(h.state().options.model_background.is_some());
    h.get_by_label("Apply & Close").click();
    h.run_steps(3);
    for (tab, button, title) in [
        ("selection", "Visual Effect Settings...", "Selection Preview Filter"),
        ("selection", "Grip Colors...", "Unselected grip color:"),
        ("display", "Fonts...", "Sample Command Line Font"),
    ] {
        let mut h = harness(tab);
        h.get_by_label(button).click();
        h.run_steps(3);
        assert!(painted(&mut h, title), "{button} opens");
        shot(&mut h, &button.replace("...", "").replace(' ', "_"));
    }
}
