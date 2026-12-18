//! The External References palette (#525): XREF opens it; its rows and buttons act through the
//! engine's -XREF commands.

use cadcraft_engine::Session;
use cadcraft_engine::cmd::file::{IoHooks, set_io};
use cadcraft_engine::doc::geom::Vec3;
use cadcraft_engine::doc::{Drawing, Entity, EntityKind, Handle, Layer, Line, XrefStatus};
use cadcraft_ui_egui::{CadApp, Services, docking::Panel, menus};
use egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::{Queryable, by};
use serde_json::json;

#[path = "support/temp_dir.rs"]
mod temp_dir;

use temp_dir::TempDir;

/// Test drawings: any file holds one line on layer Walls.
fn read(_bytes: &[u8], _name: &str) -> Result<Drawing, String> {
    let mut d = Drawing::new_metric();
    d.layers.push(Layer { name: "Walls".into(), ..Layer::default() });
    let mut e = Entity::new(Handle(0x60), EntityKind::Line(Line { a: Vec3::ZERO, b: Vec3::new(50.0, 20.0, 0.0) }));
    e.common.layer = "Walls".into();
    d.model.push(e);
    Ok(d)
}

fn status(app: &CadApp) -> Option<XrefStatus> {
    app.session.doc().ok()?.block("site").map(|b| b.xref_status)
}

#[test]
fn xref_opens_the_palette_and_its_buttons_manage_the_xref() {
    set_io(IoHooks { read, write: |_, _| Err("no writer in this test".into()), plot: None });
    let mut app = CadApp::new(Session::default(), Services::default());
    let dir = TempDir::new("xref-palette");
    app.run("xattach", json!({ "path": dir.file("site.dxf", "site"), "at": [10, 10] })).unwrap();
    assert_eq!(status(&app), Some(XrefStatus::Loaded));
    // Typed (by its alias) it opens the palette instead of listing.
    assert!(app.cmdline("XR").is_none());
    assert!(app.ui.docking.layout().contains(&Panel::ExternalRefs));
    app.ui.in_window_menu = false;
    let shots = std::env::var_os("CADCRAFT_XREF_SHOTS").map(std::path::PathBuf::from);
    let builder = Harness::builder().with_context_setup(cadcraft_ui_egui::framework::install_headless).with_size(vec2(1400.0, 900.0));
    let builder = if shots.is_some() { builder.wgpu() } else { builder };
    let mut h = builder.build_ui_state(
        |ui, app: &mut CadApp| {
            cadcraft_ui_egui::theme::apply(ui.ctx(), egui::Theme::Dark, false);
            app.logic(&ui.ctx().clone());
            app.ui(ui);
        },
        app,
    );
    h.run_steps(4);
    // The palette opens floating, as AutoCAD's does, listing the drawing and its xref.
    assert!(h.state().ui.xref_floated);
    if let Some(d) = &shots {
        std::fs::create_dir_all(d).unwrap();
        item(&h).click();
        h.run_steps(3);
        h.render().unwrap().save(d.join("xref-palette.png")).unwrap();
    }
    // A click selects the reference: Details shows its status.
    item(&h).click();
    h.run_steps(3);
    h.get_by_label("Loaded");
    let menu = |h: &mut Harness<'static, CadApp>, item: &str| {
        h.get(by().role(egui::accesskit::Role::ListItem).label("site")).click_secondary();
        h.run_steps(3);
        h.get_by_label(item).click();
        h.run_steps(3);
    };
    menu(&mut h, "Unload");
    assert_eq!(status(h.state()), Some(XrefStatus::Unloaded));
    h.get_by_label("Unloaded");
    menu(&mut h, "Reload");
    assert_eq!(status(h.state()), Some(XrefStatus::Loaded));
    // Xref Type ▸ Overlay.
    item(&h).click_secondary();
    h.run_steps(3);
    h.get_by_label("Xref Type").hover();
    h.run_steps(3);
    h.get_by_label("Overlay").click();
    h.run_steps(3);
    assert!(h.state().session.doc().unwrap().block("site").unwrap().xref_overlay);
    menu(&mut h, "Detach");
    assert_eq!(status(h.state()), None);
    assert!(h.query(by().role(egui::accesskit::Role::ListItem).label("site")).is_none(), "only the drawing itself is listed");
    // Undo brings it back, and the palette lists it again.
    h.state_mut().session.undo().unwrap();
    h.run_steps(3);
    item(&h);
}

/// The xref's row in the File References list.
fn item<'h>(h: &'h Harness<'static, CadApp>) -> egui_kittest::Node<'h> {
    h.get(by().role(egui::accesskit::Role::ListItem).label("site"))
}

/// Window ▸ Reference Manager closes the palette when it is open, like Window ▸ QuickCalc; typed,
/// XREF only ever opens it (#2273).
#[test]
fn the_window_menu_item_closes_an_open_palette() {
    let mut app = CadApp::new(Session::default(), Services::default());
    let open = |app: &CadApp| app.ui.docking.layout().contains(&Panel::ExternalRefs);
    menus::activate(&mut app, "xref");
    assert!(open(&app), "the menu item opens the palette");
    menus::activate(&mut app, "xref");
    assert!(!open(&app), "the menu item closes the open palette");
    menus::activate(&mut app, "xref");
    assert!(open(&app), "and opens it again");
    assert!(app.cmdline("XREF").is_none());
    assert!(app.cmdline("XR").is_none());
    assert!(open(&app), "typed XREF keeps it open");
}

#[test]
fn json_xref_lists_and_never_opens_the_palette() {
    let mut app = CadApp::new(Session::default(), Services::default());
    let r = app.run("xref", json!({})).unwrap();
    assert_eq!(r["xrefs"], json!([]));
    assert!(!app.ui.docking.layout().contains(&Panel::ExternalRefs));
}

/// The Attach External Reference dialog: with the insertion point typed in (Specify On-screen
/// off), OK attaches the file there under the name shown.
#[test]
fn the_attach_dialog_attaches_the_file_at_the_point_typed() {
    set_io(IoHooks { read, write: |_, _| Err("no writer in this test".into()), plot: None });
    let mut app = CadApp::new(Session::default(), Services::default());
    let dir = TempDir::new("xref-attach-dialog");
    let path = dir.file("plan.dxf", "plan");
    cadcraft_ui_egui::xref_attach::open(&mut app, &path);
    app.ui.in_window_menu = false;
    let mut h = Harness::builder().with_context_setup(cadcraft_ui_egui::framework::install_headless).with_size(vec2(1400.0, 900.0)).build_ui_state(
        |ui, app: &mut CadApp| {
            app.logic(&ui.ctx().clone());
            app.ui(ui);
        },
        app,
    );
    h.run_steps(3);
    h.get_by_label("Attach External Reference");
    // The insertion point's Specify On-screen is the second such box (Scale's comes first).
    h.query_all_by_label("Specify On-screen").nth(1).unwrap().click();
    h.run_steps(2);
    h.get_by_label("OK").click();
    h.run_steps(4);
    let doc = h.state().session.doc().unwrap();
    assert_eq!(doc.block("plan").map(|b| b.xref_status), Some(XrefStatus::Loaded));
    assert!(doc.model.iter().any(|e| matches!(&e.kind, EntityKind::Insert(i) if i.block == "plan")));
    assert!(h.state().ui.xref_attach.is_none(), "OK closes the dialog");
}
