//! Undo and redo follow the reference application: every step goes back to where it was made.
//! A tab switch is a step; a save made in the Block Editor opens the editor again on undo, its own
//! steps follow, and redo walks the same way forward, however many times one goes back and forth.

use cadcraft_engine::Session;
use cadcraft_engine::doc::Space;
use serde_json::{Value, json};

fn made(v: Value) -> Value {
    if v["handle"].is_null() { v["handles"][0].clone() } else { v["handle"].clone() }
}

/// Block "B" made from a 10 × 4 rectangle (one step), a reference to it, and nothing open.
fn with_block() -> Session {
    let mut s = Session::new();
    let r = made(s.execute("rectang", &json!({ "p1": [0, 0], "p2": [10, 4] })).unwrap());
    s.execute("block", &json!({ "name": "B", "base": [0, 0], "handles": [r], "keep": "delete" })).unwrap();
    s.execute("insert", &json!({ "name": "B", "at": [100, 0] })).unwrap();
    s
}

fn block_objects(s: &Session) -> usize {
    let st = s.state().unwrap();
    st.drawing().block("B").map_or(0, |b| b.entities.iter().count())
}

fn editor(s: &Session) -> Option<usize> {
    let st = s.state().unwrap();
    st.block_editor().map(|_| st.doc.model.iter().count())
}

fn undo(s: &mut Session) {
    s.undo().unwrap();
}

fn redo(s: &mut Session) {
    s.redo().unwrap();
}

/// BEDIT B, a circle and a line drawn in it, BCLOSE saving: the block has three objects.
fn edited(s: &mut Session) {
    s.execute("bedit", &json!({ "name": "B" })).unwrap();
    s.execute("circle", &json!({ "center": [5, 2], "radius": 1 })).unwrap();
    s.execute("line", &json!({ "points": [[0, 0], [10, 4]] })).unwrap();
    s.execute("bclose", &json!({ "save": true })).unwrap();
    assert_eq!(block_objects(s), 3);
    assert_eq!(editor(s), None);
}

#[test]
fn undo_walks_back_through_the_editor_and_redo_walks_forward_again() {
    let mut s = with_block();
    edited(&mut s);
    // U: the save taken back, in the editor with both objects, unsaved.
    undo(&mut s);
    assert_eq!(editor(&s), Some(3), "back in the editor as it closed");
    assert!(s.state().unwrap().block_unsaved());
    assert_eq!(block_objects(&s), 1, "the block as before the save");
    // U, U: the line, then the circle.
    undo(&mut s);
    assert_eq!(editor(&s), Some(2));
    undo(&mut s);
    assert_eq!(editor(&s), Some(1));
    // U: nothing left in the editor, back to the drawing.
    undo(&mut s);
    assert_eq!(editor(&s), None);
    assert_eq!(block_objects(&s), 1);
    // U: the reference, then the block itself.
    undo(&mut s);
    undo(&mut s);
    assert_eq!(block_objects(&s), 0, "before the block was made");
    // Redo all the way: the block, the reference, into the editor, its two objects, the save.
    redo(&mut s);
    redo(&mut s);
    assert_eq!(block_objects(&s), 1);
    redo(&mut s);
    assert_eq!(editor(&s), Some(1), "redo opens the editor where its steps were made");
    redo(&mut s);
    redo(&mut s);
    assert_eq!(editor(&s), Some(3));
    redo(&mut s);
    assert_eq!(editor(&s), None, "the save again, back in the drawing");
    assert_eq!(block_objects(&s), 3);
    // And U from here goes into the editor again, as the first time.
    undo(&mut s);
    assert_eq!(editor(&s), Some(3), "U after redo goes back into the editor too");
    assert_eq!(block_objects(&s), 1);
    // Redo saves again.
    redo(&mut s);
    assert_eq!(editor(&s), None);
    assert_eq!(block_objects(&s), 3);
}

#[test]
fn back_and_forth_any_number_of_times_keeps_the_same_path() {
    let mut s = with_block();
    edited(&mut s);
    for round in 0..3 {
        for _ in 0..4 {
            undo(&mut s);
        }
        assert_eq!((editor(&s), block_objects(&s)), (None, 1), "round {round}: before the visit");
        redo(&mut s);
        assert_eq!(editor(&s), Some(1), "round {round}: into the editor");
        redo(&mut s);
        undo(&mut s);
        assert_eq!(editor(&s), Some(1), "round {round}: back and forth inside the editor");
        for _ in 0..3 {
            redo(&mut s);
        }
        assert_eq!((editor(&s), block_objects(&s)), (None, 3), "round {round}: after the save");
    }
}

#[test]
fn a_new_edit_in_a_reopened_editor_starts_a_new_path() {
    let mut s = with_block();
    edited(&mut s);
    undo(&mut s);
    undo(&mut s);
    assert_eq!(editor(&s), Some(2), "the circle left");
    s.execute("arc", &json!({ "center": [5, 2], "radius": 2, "start": 0, "end": 90 })).ok();
    s.execute("line", &json!({ "points": [[0, 4], [10, 0]] })).unwrap();
    // Nothing to redo any more: the old save is not the way forward.
    redo(&mut s);
    assert!(editor(&s).is_some(), "redo has nothing to do; still in the editor");
    s.execute("bclose", &json!({ "save": true })).unwrap();
    let saved = block_objects(&s);
    assert!(saved >= 3, "the new work saved: {saved}");
    undo(&mut s);
    assert_eq!(editor(&s), Some(saved), "U goes into the editor of the new path");
}

#[test]
fn saves_made_inside_one_visit_are_one_way_back() {
    let mut s = with_block();
    s.execute("bedit", &json!({ "name": "B" })).unwrap();
    s.execute("circle", &json!({ "center": [5, 2], "radius": 1 })).unwrap();
    s.execute("bsave", &json!({})).unwrap();
    s.execute("line", &json!({ "points": [[0, 0], [10, 4]] })).unwrap();
    s.execute("bclose", &json!({ "save": true })).unwrap();
    assert_eq!(block_objects(&s), 3);
    undo(&mut s);
    assert_eq!(editor(&s), Some(3));
    undo(&mut s);
    undo(&mut s);
    undo(&mut s);
    assert_eq!(editor(&s), None);
    assert_eq!(block_objects(&s), 1, "before the visit, not at its first save");
}

#[test]
fn closing_a_reopened_editor_without_saving_keeps_the_way_forward() {
    let mut s = with_block();
    edited(&mut s);
    undo(&mut s);
    s.execute("bclose", &json!({ "save": false })).unwrap();
    assert_eq!((editor(&s), block_objects(&s)), (None, 1));
    redo(&mut s);
    assert!(editor(&s).is_some(), "redo opens the editor");
    redo(&mut s);
    assert_eq!((editor(&s), block_objects(&s)), (None, 3), "and saves");
}

#[test]
fn a_freshly_opened_editor_stays_open_when_its_steps_run_out() {
    let mut s = with_block();
    s.execute("bedit", &json!({ "name": "B" })).unwrap();
    s.execute("circle", &json!({ "center": [5, 2], "radius": 1 })).unwrap();
    undo(&mut s);
    undo(&mut s);
    assert_eq!(editor(&s), Some(1), "BEDIT opened by the user stays open");
}

#[test]
fn a_tab_switch_is_a_step_and_steps_go_back_to_their_tab() {
    let mut s = Session::new();
    s.execute("layout.set", &json!({ "name": "Layout1" })).unwrap();
    assert_eq!(s.state().unwrap().space, Space::Paper("Layout1".into()));
    undo(&mut s);
    assert_eq!(s.state().unwrap().space, Space::Model, "U goes back to Model");
    redo(&mut s);
    assert_eq!(s.state().unwrap().space, Space::Paper("Layout1".into()), "redo switches again");
    // A line drawn in the layout, then back to Model: U switches to the layout, U takes the line.
    s.execute("line", &json!({ "points": [[0, 0], [10, 0]] })).unwrap();
    let lines = |s: &Session| s.doc().unwrap().layout("Layout1").map_or(0, |l| l.entities.iter().count());
    let before = lines(&s);
    s.execute("layout.set", &json!({ "name": "Model" })).unwrap();
    undo(&mut s);
    assert_eq!(s.state().unwrap().space, Space::Paper("Layout1".into()));
    assert_eq!(lines(&s), before, "the line is still there");
    undo(&mut s);
    assert_eq!(lines(&s), before - 1, "then the line goes");
    assert_eq!(s.state().unwrap().space, Space::Paper("Layout1".into()), "in the layout it was drawn in");
}

#[test]
fn undoing_an_edit_made_on_another_tab_shows_that_tab() {
    let mut s = Session::new();
    s.execute("line", &json!({ "points": [[0, 0], [10, 0]] })).unwrap();
    s.execute("layout.set", &json!({ "name": "Layout1" })).unwrap();
    undo(&mut s);
    undo(&mut s);
    assert_eq!(s.state().unwrap().space, Space::Model);
    assert_eq!(s.doc().unwrap().model.iter().count(), 0);
    redo(&mut s);
    assert_eq!(s.state().unwrap().space, Space::Model, "the line comes back in Model");
    redo(&mut s);
    assert_eq!(s.state().unwrap().space, Space::Paper("Layout1".into()));
}
