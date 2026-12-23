//! STRETCH's crossing window is drawn as the selection window is (its fill and outline by the way
//! it is dragged), not as lines of the drawing.

use cadcraft_engine::geom::Vec2;
use cadcraft_engine::{Input, Session};
use serde_json::json;

#[test]
fn stretchs_window_is_a_selection_window() {
    let mut s = Session::new();
    s.execute("line", &json!({"points": [[0, 0], [10, 0]]})).unwrap();
    s.start("stretch").unwrap();
    s.input(Input::Point(Vec2::new(20.0, 20.0))).unwrap();
    let p = s.current_prompt().unwrap();
    assert!(p.selection_window, "the window's first corner: {}", p.message);
    assert_eq!(p.base, Some(Vec2::new(20.0, 20.0)));
    assert!(s.preview(Vec2::new(5.0, -5.0)).is_empty(), "no lines drawn for the window");
    s.input(Input::Point(Vec2::new(5.0, -5.0))).unwrap();
    assert!(!s.current_prompt().unwrap().selection_window, "closed");
}
