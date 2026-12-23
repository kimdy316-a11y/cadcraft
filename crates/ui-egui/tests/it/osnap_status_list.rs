//! The arrow beside the status bar's Object Snap button lists the running snaps, as AutoCAD's
//! does: a click turns one on or off and leaves the list open, the button still turns them all
//! on and off (F3), and Object Snap Settings... opens Drafting Settings on its Object Snap tab.

use cadcraft_engine::Session;
use cadcraft_engine::doc::Drawing;
use cadcraft_engine::snap::mode;
use cadcraft_ui_egui::{CadApp, Services};
use egui::accesskit::Role;
use egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable, by};

fn harness() -> Harness<'static, CadApp> {
    let mut session = Session::empty();
    session.open_drawing(Drawing::new_imperial(), "Object snap list", None);
    let app = CadApp::new(session, Services::default());
    let mut h = Harness::builder()
        .with_context_setup(cadcraft_ui_egui::framework::install_headless)
        .with_size(vec2(1600.0, 1000.0))
        .wgpu()
        .build_ui_state(
            |ui, app: &mut CadApp| {
                app.logic(ui.ctx());
                app.ui(ui);
            },
            app,
        );
    h.run_steps(3);
    h
}

fn shot(h: &mut Harness<'static, CadApp>, name: &str) {
    if let Some(d) = std::env::var_os("CADCRAFT_MENU_SHOTS").map(std::path::PathBuf::from) {
        std::fs::create_dir_all(&d).unwrap();
        h.render().unwrap().save(d.join(format!("{name}.png"))).unwrap();
    }
}

fn osmode(h: &Harness<'_, CadApp>) -> u32 {
    h.state().session.settings.osmode
}

fn open_list(h: &mut Harness<'static, CadApp>) {
    h.get_by_label("Object Snap list").click();
    h.run_steps(3);
}

#[test]
fn the_list_turns_snaps_on_and_off_and_stays_open() {
    let mut h = harness();
    open_list(&mut h);
    shot(&mut h, "osnap-1-list");
    // Every running snap is listed, in AutoCAD's order, each showing whether it is on.
    let rows: Vec<_> = h.query_all(by().role(Role::CheckBox)).filter(|n| mode::ALL.iter().any(|(_, m)| n.accesskit_node().label().as_deref() == Some(*m))).collect();
    let names: Vec<String> = rows.iter().filter_map(|n| n.accesskit_node().label()).collect();
    let want: Vec<String> = mode::ALL.iter().map(|(_, n)| (*n).to_string()).collect();
    assert_eq!(names, want);
    for (bit, name) in mode::ALL {
        let row = h.get(by().role(Role::CheckBox).label(name));
        let checked = row.accesskit_node().toggled() == Some(egui::accesskit::Toggled::True);
        assert_eq!(checked, osmode(&h) & bit != 0, "{name}");
    }
    // A click flips Quadrant and the list stays for the next one.
    let before = osmode(&h) & mode::QUA;
    h.get(by().role(Role::CheckBox).label("Quadrant")).click();
    h.run_steps(3);
    assert_ne!(osmode(&h) & mode::QUA, before, "Quadrant changed");
    h.get(by().role(Role::CheckBox).label("Node")).click();
    h.run_steps(3);
    shot(&mut h, "osnap-2-toggled");
    assert!(h.query_by_label("Object Snap Settings...").is_some(), "the list is still open");
}

#[test]
fn the_button_still_turns_running_snaps_off_and_a_picked_snap_turns_them_back_on() {
    let mut h = harness();
    let was_off = osmode(&h) & mode::OFF != 0;
    h.get_by_label("Object Snap (F3)").click();
    h.run_steps(3);
    assert_ne!(osmode(&h) & mode::OFF != 0, was_off, "the button toggles running snaps");
    if osmode(&h) & mode::OFF == 0 {
        h.get_by_label("Object Snap (F3)").click();
        h.run_steps(3);
    }
    // Running snaps off: picking a snap that is off from the list turns them on.
    open_list(&mut h);
    let (bit, name) = mode::ALL.iter().find(|(b, _)| osmode(&h) & b == 0).copied().expect("a snap that is off");
    h.get(by().role(Role::CheckBox).label(name)).click();
    h.run_steps(3);
    assert!(osmode(&h) & bit != 0 && osmode(&h) & mode::OFF == 0, "{name} on, running snaps on");
}

#[test]
fn object_snap_settings_opens_the_object_snap_tab_and_cancel_puts_back() {
    let mut h = harness();
    let before = osmode(&h);
    open_list(&mut h);
    h.get_by_label("Object Snap Settings...").click();
    h.run_steps(4);
    assert!(h.query_by_label("Object Snap Settings...").is_none(), "the list closed");
    // The Object Snap tab is the one shown.
    h.get(by().role(Role::CheckBox).label("Object Snap On (F3)"));
    h.get(by().role(Role::CheckBox).label("Object Snap Tracking On (F11)"));
    shot(&mut h, "osnap-3-dialog");
    // The dialog's boxes follow the drawing; Clear All empties them.
    h.get_by_label("Clear All").click();
    h.run_steps(3);
    assert_eq!(osmode(&h) & !mode::OFF, 0, "every mode cleared");
    h.get_by_label("Endpoint").click();
    h.run_steps(3);
    assert_eq!(osmode(&h) & !mode::OFF, mode::END);
    // Cancel puts back what was set when the dialog opened.
    h.get_by_role_and_label(Role::Button, "Cancel").click();
    h.run_steps(4);
    assert_eq!(osmode(&h), before, "Cancel restores the running snaps");
    assert!(h.state().ui.dialog.is_none(), "the dialog closed");
}
