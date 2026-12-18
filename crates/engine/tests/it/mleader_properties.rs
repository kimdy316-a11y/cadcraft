//! A multileader's leader and text properties change through `properties.set`, as the
//! Properties palette changes them: leader type, arrowhead size, landing, text style, justify,
//! width, rotation, line spacing and background mask.

use cadcraft_engine::Session;
use cadcraft_engine::doc::{EntityKind, MLeader};
use serde_json::json;

fn leader(s: &Session) -> MLeader {
    s.doc().unwrap().model.iter().find_map(|e| if let EntityKind::MLeader(m) = &e.kind { Some(m.clone()) } else { None }).unwrap()
}

#[test]
fn multileader_properties_change_through_properties_set() {
    let mut s = Session::new();
    s.execute("mleader", &json!({ "points": [[0, 0], [3, 2]], "text": "NOTE" })).unwrap();
    let h = s.doc().unwrap().model.iter().next().unwrap().handle.hex();
    let before = leader(&s);
    s.execute(
        "properties.set",
        &json!({ "handles": [h], "leaderType": "Spline", "arrowSize": before.arrow_size * 2.0, "landingDistance": 0.5, "justify": "Right", "textWidth": 4.0, "textRotation": 30.0, "lineSpaceFactor": 1.5, "lineSpaceStyle": "Exactly", "backgroundMask": true }),
    )
    .unwrap();
    let m = leader(&s);
    assert!(m.spline);
    assert!(m.arrow_size > before.arrow_size);
    assert_eq!(m.dogleg, 0.5);
    let t = m.text.unwrap();
    assert_eq!((t.attach - 1) % 3, 2, "right-justified");
    assert_eq!(t.width, 4.0);
    assert!((t.rotation.to_degrees() - 30.0).abs() < 1e-9);
    assert_eq!(t.line_spacing, 1.5);
    assert!(t.line_spacing_exact);
    assert!(t.background.is_some());
    // Horizontal landing off drops the landing; on again brings one back.
    s.execute("properties.set", &json!({ "handles": [h], "horizontalLanding": false })).unwrap();
    assert_eq!(leader(&s).dogleg, 0.0);
    s.execute("properties.set", &json!({ "handles": [h], "horizontalLanding": true })).unwrap();
    assert!(leader(&s).dogleg > 0.0);
}
