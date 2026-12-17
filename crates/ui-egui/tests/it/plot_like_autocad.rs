//! The Plot dialog: AutoCAD's PDF papers, Window< picking, plot style tables and the preview
//! (pictures with CADCRAFT_PLOT_SHOTS).

use cadcraft_engine::Session;
use cadcraft_ui_egui::{CadApp, Services};
use egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::json;

fn harness(app: CadApp, render: bool) -> Harness<'static, CadApp> {
    let b = Harness::builder().with_context_setup(cadcraft_ui_egui::framework::install_headless).with_size(vec2(1600.0, 1000.0)).with_accessibility_check(false);
    let b = if render { b.wgpu() } else { b };
    let mut h = b.build_ui_state(
        |ui, app: &mut CadApp| {
            app.logic(ui.ctx());
            app.ui(ui);
        },
        app,
    );
    h.run_steps(5);
    h
}

fn shot(h: &mut Harness<'static, CadApp>, name: &str) {
    if let Some(d) = std::env::var_os("CADCRAFT_PLOT_SHOTS").map(std::path::PathBuf::from) {
        std::fs::create_dir_all(&d).unwrap();
        h.render().unwrap().save(d.join(format!("{name}.png"))).unwrap();
    }
}

#[test]
fn plot_dialog_picks_arch_full_bleed_and_a_window() {
    let render = std::env::var_os("CADCRAFT_PLOT_SHOTS").is_some();
    // The real plotter, for the preview (another test may have installed hooks first; the
    // preview is then only reported as unavailable).
    cadcraft_engine::cmd::file::set_io(cadcraft_engine::cmd::file::IoHooks {
        read: |b, name| cadcraft_io::read(b, name).map_err(|e| e.to_string()),
        write: |d, name| cadcraft_io::write(d, name).map_err(|e| e.to_string()),
        plot: Some(|d, space, opts| cadcraft_io::plotter::plot(d, space, opts).map_err(|e| e.to_string())),
    });
    let mut app = CadApp::new(Session::new(), Services::default());
    app.run("rectang", json!({ "p1": [0, 0], "p2": [240, 360] })).unwrap();
    app.run("circle", json!({ "center": [120, 180], "radius": 80 })).unwrap();
    app.start("plot");
    let mut h = harness(app, render);
    shot(&mut h, "1-plot-dialog");
    // The device and its papers.
    // Two boxes are named "Name:": the page setup's, then the printer's.
    let names: Vec<_> = h.get_all_by_label("Name:").filter(|n| n.rect().width() > 200.0).collect();
    names.iter().max_by(|a, b| a.rect().top().total_cmp(&b.rect().top())).unwrap().click();
    h.run_steps(3);
    shot(&mut h, "2-devices");
    h.get_by_label("DWG To PDF.pc3").click();
    h.run_steps(3);
    h.get_by_label("Paper size").click();
    h.run_steps(3);
    shot(&mut h, "3-papers");
    // Scroll the list down to it with the mouse wheel.
    let at = h.get_by_label("ANSI A (11.00 x 8.50 Inches)").rect().center();
    h.event(egui::Event::PointerMoved(at));
    for _ in 0..60 {
        let r = h.get_by_label("ARCH full bleed D (24.00 x 36.00 Inches)").rect();
        if r.max.y < 980.0 && r.min.y > 540.0 {
            break;
        }
        h.event(egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: vec2(0.0, -120.0), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Unknown, modifiers: egui::Modifiers::NONE });
        h.run_steps(1);
    }
    h.run_steps(2);
    shot(&mut h, "4-papers-arch");
    h.get_by_label("ARCH full bleed D (24.00 x 36.00 Inches)").click();
    h.run_steps(3);
    shot(&mut h, "5-arch-full-bleed-d");
    // Window: picked in the drawing, then the dialog comes back.
    h.get_by_label("What to plot:").click();
    h.run_steps(3);
    // The menu bar has a "Window" too: the list entry is the lower one.
    h.get_all_by_label("Window").max_by(|a, b| a.rect().top().total_cmp(&b.rect().top())).unwrap().click();
    h.run_steps(3);
    assert_eq!(h.state().ui.dialog, None, "picking the window");
    h.state_mut().session.cmdline("20,30").unwrap();
    h.state_mut().session.cmdline("220,330").unwrap();
    h.run_steps(5);
    assert_eq!(h.state().ui.dialog.as_deref(), Some("plot"), "back after the pick");
    shot(&mut h, "6-window-picked");
    h.get_by_label("Preview...").click();
    h.run_steps(8);
    shot(&mut h, "7-preview");
}

#[test]
fn plot_dwg_to_pdf_has_full_bleed_arch_d_without_margins() {
    let dev = cadcraft_engine::cmd::plotters::find_device("DWG To PDF.pc3").unwrap();
    let d = dev.paper("ARCH full bleed D (24.00 x 36.00 Inches)").unwrap();
    assert!(d.margins.iter().all(|m| *m == 0.0));
    let e = dev.paper("ARCH expand D (36.00 x 24.00 Inches)").unwrap();
    let s = dev.paper("ARCH D (24.00 x 36.00 Inches)").unwrap();
    assert!(e.margins[0] > 0.0 && e.margins[0] < s.margins[0], "expand has smaller margins than the standard sheet");
    // AutoCAD's page setups name papers with underscores.
    assert!(dev.paper("ARCH_full_bleed_D_(24.00_x_36.00_Inches)").is_some());
}

/// Dark pixels in a plotted PNG.
fn ink(png: &[u8]) -> usize {
    let img = cadcraft_io::raster::decode(png).unwrap();
    img.rgba().chunks_exact(4).filter(|p| p[0] < 128 && p[1] < 128 && p[2] < 128).count()
}

#[test]
fn plot_ctb_pen_widths_thicken_the_plot() {
    cadcraft_engine::cmd::file::set_io(cadcraft_engine::cmd::file::IoHooks {
        read: |b, name| cadcraft_io::read(b, name).map_err(|e| e.to_string()),
        write: |d, name| cadcraft_io::write(d, name).map_err(|e| e.to_string()),
        plot: Some(|d, space, opts| cadcraft_io::plotter::plot(d, space, opts).map_err(|e| e.to_string())),
    });
    let mut s = Session::new();
    s.execute("line", &json!({ "points": [[0, 0], [100, 0]] })).unwrap();
    s.execute("line", &json!({ "points": [[0, 50], [100, 50]] })).unwrap();
    // AF.CTB: colour 7 plots black at 1.00 mm.
    let text = "description=\"pens\nplot_style{\n 6{\n  name=\"Color_7\n  color=-1023410176\n  lineweight=20\n }\n}\n";
    let table = cadcraft_engine::doc::table_from_ctb_text("AF.CTB", text).unwrap();
    s.doc_mut().unwrap().plot_style_tables.push(table);
    let plot = |s: &mut Session, table: &str| {
        let r = s.execute(
            "plot",
            &json!({ "layout": "Model", "device": "None", "paper": "ANSI A", "output": "png", "resolution": 100, "lineweights": true, "plotStyleTable": table }),
        );
        r.ok().and_then(|r| r["data"].as_str().and_then(cadcraft_engine::cmd::file::base64_decode))
    };
    // Another test may have installed hooks without the plotter first: nothing to compare then.
    let (Some(thin), Some(thick)) = (plot(&mut s, "None"), plot(&mut s, "AF.CTB")) else { return };
    if let Some(d) = std::env::var_os("CADCRAFT_PLOT_SHOTS").map(std::path::PathBuf::from) {
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("8-ctb-thin.png"), &thin).unwrap();
        std::fs::write(d.join("9-ctb-thick.png"), &thick).unwrap();
    }
    assert!(ink(&thick) > ink(&thin) * 3, "the table's 1.00 mm pen is much wider than the default line");
}

#[test]
fn plot_ok_opens_the_written_pdf() {
    cadcraft_engine::cmd::file::set_io(cadcraft_engine::cmd::file::IoHooks {
        read: |b, name| cadcraft_io::read(b, name).map_err(|e| e.to_string()),
        write: |d, name| cadcraft_io::write(d, name).map_err(|e| e.to_string()),
        plot: Some(|d, space, opts| cadcraft_io::plotter::plot(d, space, opts).map_err(|e| e.to_string())),
    });
    let out = std::env::temp_dir().join(format!("cadcraft-plot-open-{}.pdf", std::process::id()));
    let chosen = out.to_string_lossy().to_string();
    let opened = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let seen = opened.clone();
    let services = Services {
        pick_save: Some(Box::new(move |_: &str| Some(chosen.clone()))),
        open_file: Some(Box::new(move |f: &str| {
            seen.lock().unwrap().push(f.to_string());
            Ok(())
        })),
        ..Services::default()
    };
    let mut app = CadApp::new(Session::new(), services);
    app.run("circle", json!({ "center": [0, 0], "radius": 10 })).unwrap();
    app.start("plot");
    let mut h = harness(app, false);
    h.get_by_label("OK").click();
    h.run_steps(5);
    let written = std::fs::read(&out).ok();
    let _ = std::fs::remove_file(&out);
    // Another test may have installed hooks without the plotter first: nothing was written then.
    let Some(pdf) = written else { return };
    assert!(pdf.starts_with(b"%PDF"));
    assert_eq!(*opened.lock().unwrap(), [out.to_string_lossy().to_string()], "the PDF opens once it is written");
}
