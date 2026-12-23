//! The Home bar fits the window like the classic ribbon: at any width its last panel
//! (Clipboard) ends inside the window, narrower windows shrink panels from the right and fold
//! them into buttons that open below the bar. Pictures with CADCRAFT_RIBBON_SHOTS.

use cadcraft_engine::Session;
use cadcraft_ui_egui::{CadApp, Services};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::json;

fn harness(width: f32, korean: bool, render: bool) -> Harness<'static, CadApp> {
    let mut s = Session::new();
    s.execute("rectang", &json!({ "p1": [0, 0], "p2": [100, 80] })).unwrap();
    let mut app = CadApp::new(s, Services::default());
    app.ui.start_tab = false;
    app.ui.show_home_bar = true;
    if korean {
        app.ui.interface_language = cadcraft_ui_egui::i18n::Preference::parse("ko").unwrap();
    }
    let b = Harness::builder()
        .with_context_setup(cadcraft_ui_egui::framework::install_headless)
        .with_size(egui::vec2(width, 800.0))
        .with_accessibility_check(false);
    let b = if render { b.wgpu() } else { b };
    let mut h = b.build_ui_state(
        |ui, app: &mut CadApp| {
            app.logic(ui.ctx());
            app.ui(ui);
        },
        app,
    );
    h.run_steps(4);
    h
}

fn shot(h: &mut Harness<'static, CadApp>, name: &str) {
    if let Some(d) = std::env::var_os("CADCRAFT_RIBBON_SHOTS").map(std::path::PathBuf::from) {
        std::fs::create_dir_all(&d).unwrap();
        h.render().unwrap().save(d.join(format!("{name}.png"))).unwrap();
    }
}

#[test]
fn home_bar_fits_every_width() {
    let render = std::env::var_os("CADCRAFT_RIBBON_SHOTS").is_some();
    for (width, korean) in [(1920.0, false), (1632.0, true), (1632.0, false), (1300.0, false), (1000.0, true), (760.0, false), (640.0, false)] {
        let mut h = harness(width, korean, render);
        shot(&mut h, &format!("ribbon-{}-{}", width as u32, if korean { "ko" } else { "en" }));
        // The last panel's last button is inside the window, whole.
        let paste = if korean { "붙여넣기" } else { "Paste" };
        let clipboard = if korean { "클립보드" } else { "Clipboard" };
        let last = h.query_all_by_label(paste).chain(h.query_all_by_label(clipboard)).map(|n| n.rect()).fold(egui::Rect::NOTHING, |a, b| a.union(b));
        assert!(last.is_positive(), "{width}: the Clipboard panel shows (as Paste or folded)");
        assert!(last.right() <= width, "{width} {korean}: the Clipboard panel ends inside the window ({last:?})");
    }
}

#[test]
fn home_bar_folded_panel_opens_below_and_runs_its_commands() {
    let render = std::env::var_os("CADCRAFT_RIBBON_SHOTS").is_some();
    let mut h = harness(640.0, false, render);
    assert!(h.query_by_label("Group Edit").is_none(), "Groups is folded");
    h.get_all_by_label("Groups").last().unwrap().click();
    h.run_steps(3);
    shot(&mut h, "ribbon-640-folded-open");
    h.get_by_label("Group Edit").click();
    h.run_steps(3);
    assert_eq!(h.state().session.running.as_ref().map(|r| r.id.clone()).as_deref(), Some("groupedit"));
    assert!(h.query_by_label("Group Edit").is_none(), "the opened panel closes once a command starts");
}

#[test]
fn home_bar_quickcalc_opens_below_the_bar_not_over_it() {
    let render = std::env::var_os("CADCRAFT_RIBBON_SHOTS").is_some();
    let mut h = harness(1920.0, false, render);
    let bar_bottom = h.get_by_label("Paste").rect().bottom();
    h.get_all_by_label("QuickCalc").next().unwrap().click();
    h.run_steps(6);
    shot(&mut h, "ribbon-quickcalc");
    // The palette's own "Paste to Command Line" button lies below the bar, not over it.
    let palette = h.get_by_label("Paste to Command Line").rect();
    assert!(palette.top() > bar_bottom, "QuickCalc opens below the Home bar: {palette:?} vs {bar_bottom}");
}
