//! The window as AutoCAD LT's: the application button and the Quick Access Toolbar in the title
//! bar, no tool bar or menu bar rows, and the ribbon's tabs (Home, Insert, Annotate, View, Manage,
//! Output) above its panels, each tab showing AutoCAD's panels; a contextual tab (Text Editor)
//! comes after them while it applies.

use cadcraft_engine::Session;
use cadcraft_ui_egui::{CadApp, Services};
use egui_kittest::Harness;
use egui_kittest::kittest::{Queryable, by};

fn tab<'h>(h: &'h Harness<'static, CadApp>, name: &'h str) -> egui_kittest::Node<'h> {
    h.get(by().role(egui::accesskit::Role::Tab).label(name))
}

fn harness() -> Harness<'static, CadApp> {
    let mut app = CadApp::new(Session::new(), Services::default());
    app.ui.start_tab = false;
    app.ui.show_home_bar = true;
    app.integrated_titlebar = true;
    app.use_autocad_chrome(false);
    let mut h = Harness::builder()
        .with_context_setup(cadcraft_ui_egui::framework::install_headless)
        .with_size(egui::vec2(2400.0, 700.0))
        .wgpu()
        .build_ui_state(
            |ui, app: &mut CadApp| {
                cadcraft_ui_egui::theme::apply(ui.ctx(), egui::Theme::Dark, false);
                app.logic(ui.ctx());
                app.ui(ui);
            },
            app,
        );
    h.run_steps(3);
    h
}

fn shot(h: &mut Harness<'static, CadApp>, name: &str) {
    if let Some(d) = std::env::var_os("CADCRAFT_RIBBON_SHOTS").map(std::path::PathBuf::from) {
        std::fs::create_dir_all(&d).unwrap();
        h.render().unwrap().save(d.join(name)).unwrap();
    }
}

#[test]
fn the_title_bar_holds_the_quick_access_toolbar_and_no_menu_or_tool_bar_rows_show() {
    let mut h = harness();
    shot(&mut h, "home.png");
    assert!(!h.state().ui.show_toolbar && !h.state().ui.in_window_menu, "no tool bar or menu bar row");
    for name in ["Application Menu", "New", "Open", "Save", "Save As", "Plot", "Undo", "Redo", "Share"] {
        assert!(h.query_by_label(name).is_some(), "the Quick Access Toolbar has {name}");
    }
    for name in ["Home", "Insert", "Annotate", "View", "Manage", "Output"] {
        tab(&h, name);
    }
    assert!(h.query_by_label("Collaborate").is_none(), "no Collaborate tab");
}

#[test]
fn each_tab_shows_autocads_panels() {
    let mut h = harness();
    for (name, buttons) in [
        ("Insert", &["Create Block", "Define Attributes", "Block Editor", "Attach", "PDF Import", "Field", "Data Link", "Set Location"][..]),
        (
            "Annotate",
            &["Multiline Text", "Dimension", "Center Mark", "Centerline", "Multileader", "Table", "Wipeout", "Revision Cloud", "Add Current Scale"][..],
        ),
        (
            "View",
            &[
                "UCS Icon",
                "Navigation Bar",
                "Viewport Configuration",
                "DWG Compare",
                "Tool Palettes",
                "Properties",
                "Sheet Set Manager",
                "Switch Windows",
            ][..],
        ),
        ("Manage", &["User Interface", "Load Application", "Run Script", "Purge", "Audit", "Overkill"][..]),
        ("Output", &["Plot", "Batch Plot", "Preview", "Page Setup Manager", "Plotter Manager", "Export"][..]),
    ] {
        tab(&h, name).click();
        h.run_steps(3);
        shot(&mut h, &format!("{}.png", name.to_lowercase()));
        for b in buttons {
            assert!(h.query_all_by_label(b).next().is_some(), "{name} shows {b}");
        }
    }
    // Back to Home: its panels again.
    tab(&h, "Home").click();
    h.run_steps(3);
    assert!(h.query_by_label("Polyline").is_some());
}

#[test]
fn a_greyed_ribbon_button_does_nothing() {
    let mut h = harness();
    tab(&h, "Insert").click();
    h.run_steps(3);
    // Hyperlinks aren't in CADCraft yet: the button is greyed and starts nothing.
    h.query_all_by_label("Hyperlink").next().unwrap().click();
    h.run_steps(3);
    assert!(h.state().session.running.is_none());
}

/// In a layout the blue Layout tab comes after the others and shows AutoCAD's Layout and Layout
/// Viewports panels; back in Model it goes.
#[test]
fn a_layout_shows_the_layout_tab() {
    let mut h = harness();
    assert!(h.query_by_label("Layout").is_none(), "no Layout tab in Model");
    h.state_mut().run("layout.set", serde_json::json!({ "name": "Layout1" })).unwrap();
    h.run_steps(3);
    tab(&h, "Layout").click();
    h.run_steps(3);
    shot(&mut h, "layout.png");
    for b in ["New", "Page Setup", "Insert View", "Rectangular", "Clip", "Lock"] {
        assert!(h.query_all_by_label(b).next().is_some(), "Layout shows {b}");
    }
}

/// Selecting a hatch brings the blue Hatch Editor tab in the ribbon's place, as AutoCAD does:
/// a pattern picked there changes the hatch, and Close Hatch Editor deselects it.
#[test]
fn a_selected_hatch_brings_the_hatch_editor() {
    let mut h = harness();
    {
        let app = h.state_mut();
        app.run("rectang", serde_json::json!({ "p1": [0, 0], "p2": [40, 60] })).unwrap();
        let r = app.run("hatch", serde_json::json!({ "points": [[20, 30]], "pattern": "ANSI31" })).unwrap();
        let hatch = r["handles"][0].as_str().or(r["handle"].as_str()).unwrap().to_string();
        app.run("select", serde_json::json!({ "handles": [hatch] })).unwrap();
    }
    h.run_steps(4);
    tab(&h, "Hatch Editor");
    shot(&mut h, "hatch-editor.png");
    for b in ["Pick Points", "Select", "Remove", "Recreate", "Set Origin", "Associative", "Close Hatch Editor"] {
        assert!(h.query_all_by_label(b).next().is_some(), "the Hatch Editor has {b}");
    }
    h.query_all_by_label("ANSI37").next().expect("the gallery lists ANSI37").scroll_to_me();
    h.run_steps(3);
    h.query_all_by_label("ANSI37").next().unwrap().click();
    h.run_steps(3);
    let pattern = h.state().session.doc().unwrap().model.iter().find_map(|e| match &e.kind {
        cadcraft_engine::doc::EntityKind::Hatch(x) => Some(x.pattern.clone()),
        _ => None,
    });
    assert_eq!(pattern.as_deref(), Some("ANSI37"));
    h.get_by_label("Close Hatch Editor").click();
    h.run_steps(3);
    assert!(h.state().session.selection().is_empty(), "closing deselects the hatch");
    assert!(h.query_by_label("Hatch Editor").is_none());
}
