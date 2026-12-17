//! Command-line wording and sequences of the commands drafters use most, as the reference
//! application shows them.

use cadcraft_engine::Session;
use serde_json::json;

fn session() -> Session {
    let mut s = Session::new();
    s.execute("line", &json!({ "points": [[0, 0], [100, 0]] })).unwrap();
    s.execute("line", &json!({ "points": [[100, 0], [100, 80]] })).unwrap();
    s.execute("circle", &json!({ "center": [50, 40], "radius": 10 })).unwrap();
    s
}

fn run(s: &mut Session, lines: &[&str]) -> Vec<String> {
    let mut seen = Vec::new();
    for l in lines {
        s.cmdline(l).unwrap();
        seen.push(s.current_prompt().map(|p| p.display()).unwrap_or_default());
    }
    seen
}

#[test]
fn option_prompts_offer_their_choices_without_or() {
    let mut s = session();
    let p = run(&mut s, &["offset", "l"]);
    assert_eq!(p[1], "Enter layer option for offset objects [Current/Source] <Source>:");
    s.cancel();
    let p = run(&mut s, &["fillet", "t"]);
    assert_eq!(p[1], "Enter Trim mode option [Trim/No trim] <Trim>:");
    s.cancel();
    let p = run(&mut s, &["trim", "o"]);
    assert_eq!(p[1], "Enter a trim mode option [Quick/Standard] <Quick>:");
    s.cancel();
    let p = run(&mut s, &["chamfer", "e"]);
    assert_eq!(p[1], "Enter trim method [Distance/Angle] <Distance>:");
    s.cancel();
    let p = run(&mut s, &["mline", "j"]);
    assert!(p[1].starts_with("Enter justification type [Top/Zero/Bottom]"), "{}", p[1]);
}

#[test]
fn join_dimcontinue_and_zoom_object_ask_like_the_reference() {
    let mut s = session();
    let p = run(&mut s, &["join"]);
    assert_eq!(p[0], "Select source object or multiple objects to join at once:");
    let p = run(&mut s, &["50,0"]);
    assert_eq!(p[0], "Select objects to join:");
    s.cancel();
    // No dimension made yet: DIMCONTINUE asks for one, and goes on from the line nearer the pick.
    s.execute("dimlinear", &json!({ "p1": [0, 0], "p2": [50, 0], "at": [25, -10] })).ok();
    s.last_dim = None;
    let p = run(&mut s, &["dimcontinue"]);
    assert_eq!(p[0], "Select continued dimension:");
    s.cancel();
    let p = run(&mut s, &["dimbaseline"]);
    assert_eq!(p[0], "Select base dimension:");
    s.cancel();
    // ZOOM Object with nothing selected asks for the objects.
    let p = run(&mut s, &["zoom", "o"]);
    assert_eq!(p[1], "Select objects:");
    s.cancel();
}

#[test]
fn rotate_copy_and_undo_report_their_settings() {
    let mut s = session();
    let start = s.log.len();
    run(&mut s, &["rotate", "50,0", "", "0,0", "c", "90"]);
    let log = s.log[start..].join("\n");
    assert!(log.contains("Current positive angle in UCS:  ANGDIR=counterclockwise  ANGBASE=0"), "{log}");
    assert!(log.contains("Rotating a copy of the selected objects."), "{log}");
    let start = s.log.len();
    run(&mut s, &["copy", "50,0", "", "0,0", "10,0", ""]);
    assert!(s.log[start..].iter().any(|l| l == "Current settings:  Copy mode = Multiple"), "{:?}", &s.log[start..]);
    let start = s.log.len();
    run(&mut s, &["undo"]);
    assert!(s.log[start..].iter().any(|l| l.starts_with("Current settings: Auto = On, Control = All")), "{:?}", &s.log[start..]);
    s.cancel();
    // Removing from a selection says how many went.
    let start = s.log.len();
    run(&mut s, &["erase", "all", "r", "50,0", ""]);
    assert!(s.log[start..].iter().any(|l| l.contains("removed")), "{:?}", &s.log[start..]);
    s.cancel();
}

#[test]
fn realtime_pan_and_area_modes_read_as_in_the_reference() {
    let mut s = session();
    let p = run(&mut s, &["pan"]);
    assert_eq!(p[0], "Press ESC or ENTER to exit, or right-click to display shortcut menu.");
    s.cancel();
    let p = run(&mut s, &["area", "a"]);
    assert!(p[1].contains("eXit"), "{}", p[1]);
    let p = run(&mut s, &["x"]);
    assert!(s.running.is_none(), "eXit ends AREA: {p:?}");
}
