//! A new drawing (no template) starts with the dashed, hidden, centre and grid linetypes
//! architectural drawings use, defined in inches, so they can be picked at once.

use cadcraft_engine::Session;
use serde_json::json;

fn dash_lengths(s: &Session, name: &str) -> Vec<f64> {
    s.doc().unwrap().linetype(name).unwrap_or_else(|| panic!("{name} loaded")).pattern.iter().map(|e| e.length.abs()).collect()
}

#[test]
fn a_new_drawing_has_the_common_linetypes_loaded() {
    let mut s = Session::new();
    s.execute("new", &json!({ "metric": false, "template": "." })).unwrap();
    for name in ["CENTER", "DASHED", "HIDDEN", "Dash 1_16", "Dash 1_8", "Hidden 1_8", "Grid Line 1_2", "PHANTOM", "DOT"] {
        assert!(s.doc().unwrap().linetype(name).is_some(), "{name}");
    }
    // Fine to coarse: the 1/16" dashes are shorter than the 1/8", which are shorter than DASHED's.
    let (fine, eighth, dashed) = (dash_lengths(&s, "Dash 1_16")[0], dash_lengths(&s, "Dash 1_8")[0], dash_lengths(&s, "DASHED")[0]);
    assert!(fine < eighth && eighth < dashed);
    // Defined in inches: a 1/16" dash is a sixteenth of a unit in an inch drawing.
    assert!((fine - 1.0 / 16.0).abs() < 1e-12);
}

#[test]
fn a_metric_new_drawing_has_them_in_millimetres() {
    let mut s = Session::new();
    s.execute("new", &json!({ "metric": true, "template": "." })).unwrap();
    // The same pattern in millimetres: 25.4 times the inch lengths.
    assert!((dash_lengths(&s, "Dash 1_16")[0] - 25.4 / 16.0).abs() < 1e-9);
}
