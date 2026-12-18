//! A layout viewport put on the layer Defpoints (which does not plot) shows its border on screen
//! but plots without it, as AutoCAD does: drafters keep viewports there for borderless sheets.

use cadcraft_engine::Session;
use cadcraft_engine::doc::{Handle, Space};
use cadcraft_engine::render::{self, Options};
use serde_json::json;

/// The plot's and the screen's primitives of viewport `vp` in Layout1.
fn border_prims(s: &Session, vp: Handle) -> (usize, usize) {
    let d = s.doc().unwrap();
    let space = Space::Paper("Layout1".into());
    let count = |l: &render::DisplayList| l.prims.iter().filter(|p| p.handle == vp).count();
    (count(&render::build_plot(d, &space, &Options::default())), count(&render::build(d, &space, &Options::default())))
}

#[test]
fn a_viewport_on_defpoints_plots_without_its_border() {
    let mut s = Session::new();
    s.execute("line", &json!({ "points": [[0, 0], [10, 10]] })).unwrap();
    s.execute("layout.set", &json!({ "name": "Layout1" })).unwrap();
    let r = s.execute("mview", &json!({ "p1": [20, 20], "p2": [220, 120] })).unwrap();
    let vp = Handle::parse_hex(r["viewports"][0].as_str().unwrap()).unwrap();
    let (plotted, shown) = border_prims(&s, vp);
    assert!(plotted > 0 && shown > 0, "on layer 0 the border plots: {plotted} {shown}");
    s.execute("properties.set", &json!({ "handles": [vp.hex()], "layer": "Defpoints" })).unwrap();
    let (plotted, shown) = border_prims(&s, vp);
    assert!(shown > 0, "the border still shows on screen");
    assert_eq!(plotted, 0, "on Defpoints the border does not plot");
}
