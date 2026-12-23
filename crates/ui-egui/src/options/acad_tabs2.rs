//! Options tabs: System, User Preferences, Drafting, Selection (see [`super::acad`]).

use egui::{Align2, Color32, Stroke, pos2, vec2};
use serde_json::json;

use super::acad::{Edits, State, Sub, extra_bool, extra_check, extra_combo, extra_field, extra_num, extra_radios, number, square};
use crate::CadApp;
use crate::win32::{self, Dlg};

/// The user's login name, as System ▸ User Name starts.
fn login() -> String {
    std::env::var("USERNAME").or_else(|_| std::env::var("USER")).unwrap_or_default()
}

/// System tab.
pub(super) fn system(app: &CadApp, d: &mut Dlg<'_>, e: &mut Edits) {
    d.group(47.0, 136.0, 525.0, 237.0, crate::tl!("Performance"));
    d.button([66.0, 157.0, 460.0, 189.0], crate::tl!("&Graphics Performance"), false, false);
    extra_check(app, d, e, (86.0, 211.0), crate::tl!("Automatically check for certification update"), "CERTUPDATE", true);

    d.group(47.0, 254.0, 525.0, 422.0, crate::tl!("Current &Pointing Device"));
    extra_combo(app, d, e, [65.0, 276.0, 471.0, 304.0], "POINTINGDEVICE", &["Current System Pointing Device"], 0);
    d.text(65.0, 334.0, crate::tl!("Accept input from:"), true);
    d.radio(101.0, 366.0, crate::tl!("&Digitizer only"), false, false);
    d.radio(101.0, 396.0, crate::tl!("Digitizer and &mouse"), true, false);

    d.group(47.0, 444.0, 525.0, 597.0, crate::tl!("Layout Regen Options"));
    extra_radios(
        app,
        d,
        e,
        "LAYOUTREGENCTL",
        2,
        &[
            (101.0, 483.0, crate::tl!("&Regen when switching layouts")),
            (101.0, 516.0, crate::tl!("Cache model tab and last la&yout")),
            (101.0, 551.0, crate::tl!("&Cache model tab and all layouts")),
        ],
        true,
    );

    d.group(47.0, 724.0, 525.0, 795.0, crate::tl!("User Na&me"));
    let name = login();
    extra_field(app, d, e, [65.0, 744.0, 507.0, 773.0], "LOGINNAME", &name);

    d.group(543.0, 136.0, 1028.0, 297.0, crate::tl!("General Options"));
    d.button([578.0, 157.0, 891.0, 189.0], crate::tl!("Hidden Messages &Settings"), false, false);
    extra_check(app, d, e, (600.0, 213.0), crate::tl!("Display O&LE Text Size Dialog"), "OLETEXTDIALOG", true);
    extra_check(app, d, e, (600.0, 243.0), crate::tl!("&Beep on error in user input"), "BEEPERROR", false);
    d.drawing_mark(566.0, 264.0);
    extra_check(app, d, e, (600.0, 273.0), crate::tl!("Allow long symbol &names"), "EXTNAMES", true);

    d.group(543.0, 324.0, 1028.0, 422.0, crate::tl!("Help"));
    extra_check(app, d, e, (552.0, 358.0), crate::tl!("&Access online content when available"), "ONLINEHELP", true);
    d.group(543.0, 446.0, 1028.0, 517.0, crate::tl!("InfoCenter"));
    d.button([562.0, 467.0, 956.0, 499.0], crate::tl!("&Balloon Notifications"), false, false);
    d.group(543.0, 544.0, 1028.0, 615.0, crate::tl!("Security"));
    d.button([562.0, 565.0, 956.0, 597.0], crate::tl!("Security &Options"), false, false);
}

/// Units for Insertion scale.
const UNITS: [&str; 21] = [
    "Unitless",
    "Inches",
    "Feet",
    "Miles",
    "Millimeters",
    "Centimeters",
    "Meters",
    "Kilometers",
    "Microinches",
    "Mils",
    "Yards",
    "Angstroms",
    "Nanometers",
    "Microns",
    "Decimeters",
    "Decameters",
    "Hectometers",
    "Gigameters",
    "Astronomical Units",
    "Light Years",
    "Parsecs",
];

/// User Preferences tab.
pub(super) fn preferences(app: &CadApp, d: &mut Dlg<'_>, st: &mut State, e: &mut Edits) {
    d.group(47.0, 136.0, 525.0, 287.0, crate::tl!("Windows Standard Behavior"));
    extra_check(app, d, e, (65.0, 168.0), crate::tl!("Double click editing"), "DBLCLKEDIT", true);
    extra_check(app, d, e, (65.0, 206.0), crate::tl!("Shortcut &menus in drawing area"), "SHORTCUTMENU", true);
    if d.button([120.0, 240.0, 370.0, 268.0], crate::tl!("Ri&ght-click Customization..."), true, false) {
        st.sub = Some(Sub::RightClick);
    }

    d.group(47.0, 309.0, 525.0, 510.0, crate::tl!("Insertion scale"));
    d.text(72.0, 339.0, crate::tl!("Default settings when units are set to unitless:"), true);
    d.text(108.0, 369.0, crate::tl!("&Source content units:"), true);
    extra_combo(app, d, e, [108.0, 384.0, 406.0, 412.0], "INSUNITSDEFSOURCE", &UNITS, 4);
    d.text(108.0, 444.0, crate::tl!("&Target drawing units:"), true);
    extra_combo(app, d, e, [108.0, 459.0, 406.0, 487.0], "INSUNITSDEFTARGET", &UNITS, 4);

    d.group(47.0, 531.0, 525.0, 607.0, crate::tl!("Hyperlink"));
    extra_check(app, d, e, (70.0, 568.0), crate::tl!("Display hyperlink c&ursor, tooltip, and shortcut menu"), "HYPERLINKSHOW", true);
    d.group(47.0, 636.0, 525.0, 744.0, crate::tl!("Fields"));
    extra_check(app, d, e, (70.0, 668.0), crate::tl!("Display &background of fields"), "FIELDDISPLAY", true);
    d.button([109.0, 692.0, 359.0, 724.0], crate::tl!("&Field Update Settings..."), false, false);

    d.group(543.0, 136.0, 1021.0, 289.0, crate::tl!("Priority for Coordinate Data Entry"));
    extra_radios(
        app,
        d,
        e,
        "OSNAPCOORD",
        2,
        &[
            (561.0, 168.0, crate::tl!("&Running object snap")),
            (561.0, 208.0, crate::tl!("&Keyboard entry")),
            (561.0, 248.0, crate::tl!("Keyboard entry e&xcept scripts")),
        ],
        true,
    );
    d.group(543.0, 309.0, 1021.0, 420.0, crate::tl!("Associative Dimensioning"));
    d.drawing_mark(567.0, 341.0);
    let assoc = cadcraft_engine::sysvars::get(&app.session, "DIMASSOC").and_then(|v| v.as_i64());
    let mut on = assoc == Some(2);
    if d.check(602.0, 356.0, crate::tl!("Make new &dimensions associative"), &mut on, assoc.is_some()) {
        e.setvars.push(("DIMASSOC", json!(if on { 2 } else { 1 })));
    }
    d.group(543.0, 449.0, 1021.0, 582.0, crate::tl!("Undo/Redo"));
    extra_check(app, d, e, (561.0, 493.0), crate::tl!("&Combine zoom and pan commands"), "UNDOZOOMPAN", true);
    extra_check(app, d, e, (561.0, 541.0), crate::tl!("Combine la&yer property change"), "UNDOLAYER", true);

    d.button([544.0, 607.0, 974.0, 639.0], crate::tl!("Block Editor Setti&ngs..."), false, false);
    if d.button([544.0, 660.0, 974.0, 692.0], crate::tl!("&Lineweight Settings..."), true, false) {
        e.start = Some("lweight");
    }
    if d.button([544.0, 712.0, 974.0, 744.0], crate::tl!("Default Scale &List..."), true, false) {
        e.start = Some("scalelistedit");
    }
}

/// Drafting tab.
pub(super) fn drafting(app: &CadApp, d: &mut Dlg<'_>, st: &mut State, e: &mut Edits) {
    d.group(47.0, 136.0, 525.0, 379.0, crate::tl!("AutoSnap Settings"));
    extra_check(app, d, e, (65.0, 168.0), crate::tl!("&Marker"), "AUTOSNAP_MARKER", true);
    extra_check(app, d, e, (65.0, 206.0), crate::tl!("Ma&gnet"), "AUTOSNAP_MAGNET", true);
    extra_check(app, d, e, (65.0, 241.0), crate::tl!("Display AutoSnap &tooltip"), "AUTOSNAP_TOOLTIP", true);
    extra_check(app, d, e, (65.0, 281.0), crate::tl!("&Display AutoSnap aperture box"), "APBOX", false);
    if d.button([66.0, 317.0, 181.0, 349.0], crate::tl!("&Colors..."), true, false) {
        st.sub = Some(Sub::Colors);
        st.color_context = 0;
        st.color_element = 6;
    }

    d.group(47.0, 406.0, 525.0, 549.0, crate::tl!("AutoSnap Marker &Size"));
    let marker = d.preview([63.0, 439.0, 143.0, 527.0]);
    let mut size = app.options.snap_marker_size;
    square(d.ui.painter(), marker, size * 0.6, Color32::from_rgb(0x2E, 0xC8, 0x2E), false);
    if d.slider(164.0, 450.0, 482.0, crate::tl!("AutoSnap Marker Size"), &mut size, super::SNAP_MARKER_SIZES) {
        e.changes.insert("snapMarkerSize".into(), json!(size));
    }

    d.group(47.0, 574.0, 525.0, 745.0, crate::tl!("Object Snap Options"));
    let mut ignore_hatch = !app.session.settings.osnaphatch;
    if d.check(65.0, 618.0, crate::tl!("&Ignore hatch objects"), &mut ignore_hatch, true) {
        e.changes.insert("OSNAPHATCH".into(), json!(i32::from(!ignore_hatch)));
    }
    extra_check(app, d, e, (65.0, 653.0), crate::tl!("Ignore dimension e&xtension lines"), "OSOPTIONS_DIMEXT", true);

    d.group(543.0, 136.0, 1021.0, 259.0, crate::tl!("AutoTrack Settings"));
    extra_check(app, d, e, (561.0, 168.0), crate::tl!("Display &polar tracking vector"), "TRACKPATH_POLAR", true);
    extra_check(app, d, e, (561.0, 198.0), crate::tl!("Display &full-screen tracking vector"), "TRACKPATH_FULL", true);
    extra_check(app, d, e, (561.0, 228.0), crate::tl!("Display AutoTrac&k tooltip"), "AUTOSNAP_TRACKTIP", true);

    d.group(543.0, 286.0, 1021.0, 379.0, crate::tl!("Alignment Point Acquisition"));
    let polar = cadcraft_engine::sysvars::get(&app.session, "POLARMODE").and_then(|v| v.as_i64()).unwrap_or(0);
    let shift = polar & 8 != 0;
    if d.radio(561.0, 318.0, crate::tl!("A&utomatic"), !shift, true) && shift {
        e.changes.insert("POLARMODE".into(), json!(polar & !8));
    }
    if d.radio(561.0, 353.0, crate::tl!("Shift to ac&quire"), shift, true) && !shift {
        e.changes.insert("POLARMODE".into(), json!(polar | 8));
    }

    d.group(543.0, 406.0, 1021.0, 549.0, crate::tl!("Aperture Si&ze"));
    let ap = d.preview([564.0, 439.0, 643.0, 527.0]);
    let mut aperture = app.session.settings.aperture as f32;
    let p = d.ui.painter().clone();
    p.line_segment([pos2(ap.left(), ap.center().y), pos2(ap.right(), ap.center().y)], Stroke::new(1.0, Color32::WHITE));
    p.line_segment([pos2(ap.center().x, ap.top()), pos2(ap.center().x, ap.bottom())], Stroke::new(1.0, Color32::WHITE));
    dashed_square(&p, ap.center(), aperture * 0.8);
    if d.slider(665.0, 947.0, 482.0, crate::tl!("Aperture Size"), &mut aperture, 1.0..=50.0) {
        e.changes.insert("APERTURE".into(), json!(aperture));
    }
    d.button_aligned([544.0, 572.0, 974.0, 604.0], crate::tl!("Drafting Tooltip S&ettings..."), false, false, Align2::LEFT_CENTER);
}

/// A dotted square of side `side` around `c` (the aperture preview).
fn dashed_square(p: &egui::Painter, c: egui::Pos2, side: f32) {
    let h = side / 2.0;
    let corners = [c + vec2(-h, -h), c + vec2(h, -h), c + vec2(h, h), c + vec2(-h, h)];
    for i in 0..4 {
        let (a, b) = (corners[i], corners[(i + 1) % 4]);
        p.extend(egui::Shape::dashed_line(&[a, b], Stroke::new(1.0, Color32::WHITE), 2.0, 2.0));
    }
}

/// Selection tab.
pub(super) fn selection(app: &CadApp, d: &mut Dlg<'_>, st: &mut State, e: &mut Edits) {
    let s = &app.session.settings;
    d.group(47.0, 134.0, 525.0, 235.0, crate::tl!("&Pickbox size"));
    let pick = d.preview([65.0, 146.0, 142.0, 223.0]);
    let mut pickbox = s.pickbox as f32;
    square(d.ui.painter(), pick, (pickbox * 1.2).max(2.0), Color32::WHITE, false);
    if d.slider(164.0, 448.0, 184.0, crate::tl!("Pickbox size"), &mut pickbox, 0.0..=50.0) {
        e.changes.insert("PICKBOX".into(), json!(pickbox));
    }
    selection_modes(app, d, st, e);

    d.group(543.0, 134.0, 1021.0, 235.0, crate::tl!("Grip si&ze"));
    let grip = d.preview([561.0, 146.0, 638.0, 223.0]);
    let mut gripsize = s.gripsize as f32;
    square(d.ui.painter(), grip, gripsize * 1.5, win32::aci(extra_num(app, "GRIPCOLOR", 150.0) as u8), true);
    if d.slider(662.0, 946.0, 184.0, crate::tl!("Grip size"), &mut gripsize, 1.0..=20.0) {
        e.changes.insert("GRIPSIZE".into(), json!(gripsize));
    }
    grips(app, d, st, e);
    preview(app, d, st, e);
}

fn selection_modes(app: &CadApp, d: &mut Dlg<'_>, st: &mut State, e: &mut Edits) {
    let s = &app.session.settings;
    d.group(47.0, 254.0, 525.0, 687.0, crate::tl!("Selection modes"));
    let mut pickfirst = s.pickfirst;
    if d.check(65.0, 278.0, crate::tl!("&Noun/verb selection"), &mut pickfirst, true) {
        e.changes.insert("PICKFIRST".into(), json!(i32::from(pickfirst)));
    }
    let mut shift = !s.pickadd;
    if d.check(65.0, 311.0, crate::tl!("Use Shi&ft to add to selection"), &mut shift, true) {
        e.changes.insert("PICKADD".into(), json!(i32::from(!shift)));
    }
    let mut grouping = s.pickstyle & 1 != 0;
    if d.check(65.0, 343.0, crate::tl!("&Object grouping"), &mut grouping, true) {
        e.changes.insert("PICKSTYLE".into(), json!((s.pickstyle & !1) | u8::from(grouping)));
    }
    let mut assoc_hatch = s.pickstyle & 2 != 0;
    if d.check(65.0, 376.0, crate::tl!("Associati&ve Hatch"), &mut assoc_hatch, true) {
        e.changes.insert("PICKSTYLE".into(), json!((s.pickstyle & !2) | (u8::from(assoc_hatch) << 1)));
    }
    let implied = extra_bool(app, "PICKAUTO", true);
    extra_check(app, d, e, (65.0, 408.0), crate::tl!("&Implied windowing"), "PICKAUTO", true);
    let mut on_object = extra_bool(app, "PICKDRAG_OBJECT", false);
    if d.check(92.0, 441.0, crate::tl!("Allow press and &drag on object"), &mut on_object, implied) {
        e.extras.push(("PICKDRAG_OBJECT".into(), json!(on_object)));
    }
    let mut lasso = extra_bool(app, "PICKLASSO", true);
    if d.check(92.0, 473.0, crate::tl!("Allow press and drag for &Lasso"), &mut lasso, implied) {
        e.extras.push(("PICKLASSO".into(), json!(lasso)));
    }
    d.text(65.0, 506.0, crate::tl!("Window sel&ection method:"), true);
    let methods =
        [crate::tl!("Click and click").to_string(), crate::tl!("Press and drag").to_string(), crate::tl!("Both - Automatic detection").to_string()];
    let chosen = if s.pickdrag { extra_num(app, "PICKDRAG_METHOD", 2.0) as usize } else { 0 };
    if let Some(i) = d.combo([65.0, 524.0, 400.0, 551.0], crate::tl!("Window selection method"), &methods[chosen.min(2)], &methods, true, None) {
        e.changes.insert("PICKDRAG".into(), json!(if i == 0 { 0 } else { 2 }));
        e.extras.push(("PICKDRAG_METHOD".into(), json!(i)));
    }
    extra_field(app, d, e, [65.0, 566.0, 132.0, 603.0], "PROPOBJLIMIT", "25000");
    d.text(151.0, 581.0, crate::tl!("Object limit for Properties palette"), true);
    d.text(65.0, 621.0, crate::tl!("S&election effect color:"), true);
    selection_color(app, d, e);
    d.group(47.0, 701.0, 525.0, 804.0, crate::tl!("Ribbon options"));
    if d.button([129.0, 735.0, 388.0, 767.0], crate::tl!("Contextu&al Tab States..."), true, false) {
        st.sub = Some(Sub::ContextualTabs);
    }
}

/// Selection effect color: Default (the theme's) or a named colour.
fn selection_color(app: &CadApp, d: &mut Dlg<'_>, e: &mut Edits) {
    let named = super::acad::NAMED_ACI;
    let current = app.options.selection_color.and_then(|c| named.iter().position(|(_, a)| win32::aci(*a) == c));
    let mut items = vec![crate::tl!("Default").to_string()];
    items.extend(named.iter().map(|(l, _)| crate::i18n::t(l).to_string()));
    let shown = match (app.options.selection_color, current) {
        (None, _) => items[0].clone(),
        (Some(_), Some(i)) => items[i + 1].clone(),
        (Some(c), None) => super::hex(c),
    };
    let theme = crate::theme::Tokens::of(crate::theme::active()).selection;
    let paint = |p: &egui::Painter, s: egui::Rect, i: usize| {
        let c = if i == 0 { theme } else { win32::aci(named[i - 1].1) };
        p.rect_filled(s, 0.0, c);
    };
    if let Some(i) = d.combo([65.0, 639.0, 299.0, 669.0], crate::tl!("Selection effect color"), &shown, &items, true, Some(&paint)) {
        let v = if i == 0 { serde_json::Value::Null } else { json!(super::hex(win32::aci(named[i - 1].1))) };
        e.changes.insert("selectionColor".into(), v);
    }
}

fn grips(app: &CadApp, d: &mut Dlg<'_>, st: &mut State, e: &mut Edits) {
    let s = &app.session.settings;
    d.group(543.0, 249.0, 1021.0, 587.0, crate::tl!("Grips"));
    if d.button([668.0, 265.0, 839.0, 297.0], crate::tl!("Grip Co&lors..."), true, false) {
        st.sub = Some(Sub::GripColors);
    }
    let mut show = s.grips > 0;
    if d.check(561.0, 313.0, crate::tl!("Show g&rips"), &mut show, true) {
        e.changes.insert("GRIPS".into(), json!(u8::from(show)));
    }
    let mut blocks = extra_bool(app, "GRIPBLOCK", false);
    if d.check(584.0, 348.0, crate::tl!("Show grips within &blocks"), &mut blocks, show) {
        e.extras.push(("GRIPBLOCK".into(), json!(blocks)));
    }
    for (y, label, key) in [
        (383.0, crate::tl!("Show grip &tips"), "GRIPTIPS"),
        (418.0, crate::tl!("Show dynamic grip men&u"), "GRIPMULTIFUNCTIONAL"),
        (453.0, crate::tl!("Allow Ctrl+c&ycling behavior"), "GRIPCYCLE"),
    ] {
        let mut on = extra_bool(app, key, true);
        if d.check(584.0, y, label, &mut on, show) {
            e.extras.push((key.into(), json!(on)));
        }
    }
    let mode = s.groupdisplaymode;
    let mut single = mode > 0;
    if d.check(584.0, 488.0, crate::tl!("Show single grip on groups"), &mut single, show) {
        e.setvars.push(("GROUPDISPLAYMODE", json!(if single { 2 } else { 0 })));
    }
    let mut boxed = mode == 2;
    if d.check(611.0, 523.0, crate::tl!("Show bounding bo&x on groups"), &mut boxed, show && single) {
        e.setvars.push(("GROUPDISPLAYMODE", json!(if boxed { 2 } else { 1 })));
    }
    if let Some(v) =
        number(d, [561.0, 544.0, 628.0, 578.0], "Object selection limit for display of grips", f64::from(s.gripobjlimit), 0, 1.0..=32_767.0, show)
    {
        e.changes.insert("GRIPOBJLIMIT".into(), json!(v));
    }
    d.text(647.0, 556.0, crate::tl!("Object selection li&mit for display of grips"), show);
}

fn preview(app: &CadApp, d: &mut Dlg<'_>, st: &mut State, e: &mut Edits) {
    let s = &app.session.settings;
    d.group(543.0, 599.0, 1021.0, 806.0, crate::tl!("Preview"));
    d.text(561.0, 624.0, crate::tl!("Selection preview"), true);
    let (mut asking, mut idle) = (s.selectionpreview & 2 != 0, s.selectionpreview & 1 != 0);
    let a = d.check(573.0, 653.0, crate::tl!("When a command &is active"), &mut asking, true);
    let b = d.check(573.0, 686.0, crate::tl!("&When no command is active"), &mut idle, true);
    if a || b {
        e.changes.insert("SELECTIONPREVIEW".into(), json!(u8::from(idle) | (u8::from(asking) << 1)));
    }
    if d.button([574.0, 705.0, 833.0, 737.0], crate::tl!("Visual Effect Settings..."), true, false) {
        st.sub = Some(Sub::VisualEffects);
    }
    extra_check(app, d, e, (561.0, 756.0), crate::tl!("Command preview"), "COMMANDPREVIEW", true);
    extra_check(app, d, e, (561.0, 789.0), crate::tl!("Property preview"), "PROPERTYPREVIEW", true);
}
