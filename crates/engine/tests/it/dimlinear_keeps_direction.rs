//! A linear dimension being placed keeps its direction while the cursor is off a corner of its
//! two points, as in AutoCAD: dragging a vertical dimension down past its lower point leaves it
//! vertical, and it turns only when the cursor goes above or below the points' span.

use cadcraft_engine::doc::{DimKind, Entity, EntityKind};
use cadcraft_engine::{Input, Session};
use cadcraft_geom::Vec2;

fn rotation_of(preview: &[Entity]) -> Option<f64> {
    preview.iter().find_map(|e| match &e.kind {
        EntityKind::Dimension(d) => match d.kind {
            DimKind::Linear { rotation } => Some(rotation),
            _ => None,
        },
        _ => None,
    })
}

fn vertical(r: f64) -> bool {
    r.sin().abs() > 0.5
}

#[test]
fn a_vertical_dimension_stays_vertical_below_its_lower_point() {
    let mut s = Session::new();
    s.start("dimlinear").unwrap();
    s.input(Input::Point(Vec2::new(0.0, 0.0))).unwrap();
    s.input(Input::Point(Vec2::new(0.0, 10.0))).unwrap();
    // Beside the points: vertical.
    let r = rotation_of(&s.preview(Vec2::new(-5.0, 5.0))).expect("a dimension follows the cursor");
    assert!(vertical(r));
    // On down, below the lower point and still to the left: it stays vertical.
    for y in [-1.0, -4.0, -9.0] {
        let r = rotation_of(&s.preview(Vec2::new(-5.0, y))).unwrap();
        assert!(vertical(r), "still vertical at y {y}");
    }
    // Straight under the points (within their side-to-side span) it turns horizontal.
    let r = rotation_of(&s.preview(Vec2::new(0.0, -9.0))).unwrap();
    assert!(!vertical(r), "horizontal right under the points");
    // And back off the corner it keeps that.
    let r = rotation_of(&s.preview(Vec2::new(-5.0, -9.0))).unwrap();
    assert!(!vertical(r), "horizontal kept off the corner");
    // Beside them again: vertical, and the click places it so.
    s.preview(Vec2::new(-5.0, 5.0));
    s.preview(Vec2::new(-5.0, -2.0));
    s.input(Input::Point(Vec2::new(-5.0, -2.0))).unwrap();
    let placed = s
        .doc()
        .unwrap()
        .model
        .iter()
        .find_map(|e| match &e.kind {
            EntityKind::Dimension(d) => match d.kind {
                DimKind::Linear { rotation } => Some(rotation),
                _ => None,
            },
            _ => None,
        })
        .expect("placed");
    assert!(vertical(placed), "placed vertical where the preview showed it");
}
