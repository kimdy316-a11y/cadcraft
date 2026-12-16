//! Closing the Block Editor with changes not saved asks as AutoCAD's "Block - Changes Not Saved"
//! dialog does; U right after saving goes back into the editor. With CADCRAFT_BCLOSE_SHOTS set,
//! the dialog is saved as a picture.

use cadcraft_engine::Session;
use cadcraft_ui_egui::{CadApp, Services};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::json;

fn harness(app: CadApp, render: bool) -> Harness<'static, CadApp> {
    let builder = Harness::builder().with_context_setup(cadcraft_ui_egui::framework::install_headless).with_size(egui::vec2(1400.0, 860.0));
    let builder = if render { builder.wgpu() } else { builder };
    let mut h = builder.build_ui_state(
        |ui, app: &mut CadApp| {
            app.logic(ui.ctx());
            app.ui(ui);
        },
        app,
    );
    h.run_steps(4);
    h
}

/// The Block Editor open on block B (a rectangle), a circle drawn in it, not saved.
fn editing() -> CadApp {
    let mut s = Session::new();
    let r = s.execute("rectang", &json!({ "p1": [0, 0], "p2": [10, 4] })).unwrap();
    let r = r["handles"].get(0).cloned().unwrap_or_else(|| r["handle"].clone());
    s.execute("block", &json!({ "name": "B", "base": [0, 0], "handles": [r], "keep": "delete" })).unwrap();
    s.execute("insert", &json!({ "name": "B", "at": [100, 0] })).unwrap();
    s.execute("bedit", &json!({ "name": "B" })).unwrap();
    s.execute("circle", &json!({ "center": [5, 2], "radius": 1 })).unwrap();
    let mut app = CadApp::new(s, Services::default());
    app.ui.start_tab = false;
    app
}

fn in_block(h: &Harness<'static, CadApp>) -> usize {
    h.state().session.doc().unwrap().block("B").unwrap().entities.iter().count()
}

#[test]
fn close_asks_then_undo_goes_back_into_the_editor() {
    let directory = std::env::var_os("CADCRAFT_BCLOSE_SHOTS").map(std::path::PathBuf::from);
    let mut h = harness(editing(), directory.is_some());
    h.state_mut().start("bclose");
    h.run_steps(3);
    h.get_by_label("Discard the changes and close the Block Editor");
    if let Some(directory) = &directory {
        std::fs::create_dir_all(directory).unwrap();
        h.render().unwrap().save(directory.join("bclose-dialog.png")).unwrap();
    }
    // Cancel keeps editing.
    h.get_by_label("Cancel").click();
    h.run_steps(3);
    assert_eq!(h.state().session.state().unwrap().block_editor(), Some("B"));
    assert!(h.query_by_label("Save the changes to B").is_none(), "the dialog is gone");
    // Save closes the editor with the circle in the block.
    h.state_mut().start("bclose");
    h.run_steps(3);
    h.get_by_label("Save the changes to B").click();
    h.run_steps(3);
    assert!(h.state().session.state().unwrap().block_editor().is_none());
    assert_eq!(in_block(&h), 2);
    // Ctrl+Z: back in the editor, the circle still there and unsaved again.
    h.state_mut().start("u");
    h.run_steps(3);
    let st = h.state().session.state().unwrap();
    assert_eq!(st.block_editor(), Some("B"));
    assert_eq!(st.doc.model.iter().count(), 2);
    assert!(st.block_unsaved());
    // Discard: the block is as before.
    h.state_mut().start("bclose");
    h.run_steps(3);
    h.get_by_label("Discard the changes and close the Block Editor").click();
    h.run_steps(3);
    assert!(h.state().session.state().unwrap().block_editor().is_none());
    assert_eq!(in_block(&h), 1);
}
