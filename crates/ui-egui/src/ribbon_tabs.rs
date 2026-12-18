//! The ribbon's tabs as AutoCAD LT arranges them: Home, Insert, Annotate, View, Manage and
//! Output, with the contextual tabs (Text Editor, Hatch Creation, Block Editor, Layout) after
//! them while they apply. Each tab's panels are AutoCAD's, in its order and with its names; a
//! button for a command CADCraft does not have yet is shown greyed, as AutoCAD greys what does
//! not apply.

use egui::{Align2, FontId, Rect, Sense, Stroke, pos2, vec2};

use crate::CadApp;
use crate::homebar::{Item, Panel};
use crate::icons::Icon;
use crate::theme::Tokens;

use crate::homebar::{Combo, Row};
use Item::{Icons, Large, Rows, Small};

/// The tab row's height.
pub const TABS_H: f32 = 26.0;

/// The ribbon's own tabs, in AutoCAD's order.
pub const TABS: &[&str] = &["Home", "Insert", "Annotate", "View", "Manage", "Output"];

/// A tab shown only while it applies, after the ribbon's own tabs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Contextual {
    TextEditor,
    HatchCreation,
    HatchEditor,
    BlockEditor,
    Layout,
}

impl Contextual {
    fn label(self) -> &'static str {
        match self {
            Self::TextEditor => "Text Editor",
            Self::HatchCreation => "Hatch Creation",
            Self::HatchEditor => "Hatch Editor",
            Self::BlockEditor => "Block Editor",
            Self::Layout => "Layout",
        }
    }
}

/// The contextual tabs that apply now: the one a running command or editor brings is shown
/// selected (the ribbon shows it); Layout is shown while a layout is current.
pub fn contextual(app: &CadApp) -> (Option<Contextual>, bool) {
    let forced = if crate::mtext_editor::ribbon::active(app) {
        Some(Contextual::TextEditor)
    } else if crate::hatchbar::active(app) {
        Some(Contextual::HatchCreation)
    } else if crate::hatcheditor::active(app) {
        Some(Contextual::HatchEditor)
    } else if crate::canvas::blockedit::editing(app).is_some() {
        Some(Contextual::BlockEditor)
    } else {
        None
    };
    let layout = app.session.layout_space().layout().is_some();
    (forced, layout)
}

/// The tab row: the ribbon's tabs, the contextual ones after them, and the ribbon's minimize
/// button. Clicking a tab shows its panels.
pub fn show(app: &mut CadApp, ui: &mut egui::Ui) {
    let t = Tokens::get();
    let (forced, layout) = contextual(app);
    egui::Panel::top("cc_ribbon_tabs").exact_size(TABS_H).frame(egui::Frame::NONE.fill(t.chrome_dark)).show(ui, |ui| {
        let r = ui.max_rect();
        let mut x = r.left() + 10.0;
        let font = FontId::proportional(13.5);
        let mut tabs: Vec<(&'static str, Option<usize>, bool)> = TABS.iter().enumerate().map(|(i, n)| (*n, Some(i), false)).collect();
        if let Some(c) = forced {
            tabs.push((c.label(), None, true));
        }
        if layout {
            tabs.push((Contextual::Layout.label(), Some(usize::MAX), true));
        }
        for (name, index, context) in tabs {
            let label = crate::i18n::t(name);
            let w = ui.painter().layout_no_wrap(label.to_string(), font.clone(), t.text).size().x + 26.0;
            let tr = Rect::from_min_size(pos2(x, r.top() + 3.0), vec2(w, r.height() - 3.0));
            let selected = match (forced, index) {
                (Some(_), None) => true,
                (Some(_), _) => false,
                (None, Some(i)) => usize::from(app.ui.ribbon_tab) == i || (i == usize::MAX && app.ui.ribbon_tab == u8::MAX),
                (None, None) => false,
            };
            let resp = ui.interact(tr, ui.scope_id().with(("ribbon_tab", name)), Sense::click());
            if context {
                // AutoCAD's contextual tabs: a blue tab, filled when selected.
                let fill = if selected { t.accent } else { t.accent.gamma_multiply(0.35) };
                ui.painter().rect_filled(tr, 0.0, fill);
                ui.painter().rect_stroke(tr, 0.0, Stroke::new(1.0, t.accent), egui::StrokeKind::Inside);
            } else if selected {
                ui.painter().rect_filled(tr, 0.0, t.chrome);
            } else if resp.hovered() {
                ui.painter().rect_filled(tr, 0.0, t.control_hover.gamma_multiply(0.4));
            }
            let color = if selected || context { t.text } else { t.text_dim };
            ui.painter().text(tr.center(), Align2::CENTER_CENTER, label, font.clone(), color);
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, selected, label));
            if resp.clicked() && forced.is_none() {
                app.ui.ribbon_tab = match index {
                    Some(usize::MAX) => u8::MAX,
                    Some(i) => u8::try_from(i).unwrap_or(0),
                    None => app.ui.ribbon_tab,
                };
            }
            x += w + 2.0;
        }
    });
}

/// The panels of the tab shown now (`None` for Home, which the bar draws as it always has).
pub fn panels(app: &CadApp) -> Option<&'static [Panel]> {
    match app.ui.ribbon_tab {
        1 => Some(INSERT),
        2 => Some(ANNOTATE),
        3 => Some(VIEW),
        4 => Some(MANAGE),
        5 => Some(OUTPUT),
        // The Layout tab only while a layout is current; in Model, Home.
        u8::MAX if app.session.layout_space().layout().is_some() => Some(LAYOUT),
        _ => None,
    }
}

/// The ribbon's commands CADCraft does not run yet: their buttons are shown greyed.
const NOT_YET: &[&str] = &[
    "clip",
    "adjust",
    "ulayers",
    "frame",
    "pdfosnap",
    "pdfshxtext",
    "pdfshxtextoptions",
    "field",
    "updatefield",
    "insertobj",
    "hyperlink",
    "datalinkupload",
    "geographiclocation",
    "spell",
    "dimupdate",
    "aimleadereditadd",
    "aimleadereditremove",
    "navbar",
    "activityinsights",
    "toolpalettes",
    "traces",
    "geometrycleanup",
    "sheetset",
    "syswindows",
    "cui",
    "customize",
    "cuiimport",
    "cuiexport",
    "viewplotdetails",
    "ui.switch.windows",
    "ui.toggle.layouttabs",
    "insertview",
];

/// Whether a ribbon button's command is one CADCraft runs (others are greyed).
pub fn runs(command: &str) -> bool {
    !NOT_YET.contains(&command)
}

pub const INSERT: &[Panel] = &[
    Panel {
        name: "Block",
        items: &[
            Large((Icon::Insert, "insert", "Insert")),
            Large((Icon::Search, "blockreplace", "Search and Convert")),
            Small(&[(Icon::EditAttributes, "eattedit", "Edit Attribute"), (Icon::AttDef, "attdisp", "Retain Attribute Display")]),
        ],
    },
    Panel {
        name: "Block Definition",
        items: &[
            Large((Icon::BlockCreate, "block", "Create Block")),
            Large((Icon::AttDef, "attdef", "Define Attributes")),
            Large((Icon::EditAttributes, "battman", "Manage Attributes")),
            Large((Icon::BlockEdit, "bedit", "Block Editor")),
        ],
    },
    Panel {
        name: "Reference",
        items: &[
            Large((Icon::Attach, "attach", "Attach")),
            Large((Icon::Wipeout, "clip", "Clip")),
            Large((Icon::Gear, "adjust", "Adjust")),
            Small(&[
                (Icon::Layers, "ulayers", "Underlay Layers"),
                (Icon::Rectangle, "frame", "*Frames vary*"),
                (Icon::Osnap, "pdfosnap", "Snap to Underlays ON"),
            ]),
        ],
    },
    Panel {
        name: "Import",
        items: &[
            Large((Icon::Import, "pdfimport", "PDF Import")),
            Small(&[(Icon::Text, "pdfshxtext", "Recognize SHX Text"), (Icon::Gear, "pdfshxtextoptions", "Recognition Settings")]),
            Large((Icon::MText, "txt2mtxt", "Combine Text")),
        ],
    },
    Panel {
        name: "Data",
        items: &[
            Large((Icon::Text, "field", "Field")),
            Small(&[(Icon::Redo, "updatefield", "Update Fields"), (Icon::Paste, "insertobj", "OLE Object"), (Icon::Share, "hyperlink", "Hyperlink")]),
        ],
    },
    Panel {
        name: "Linking & Extraction",
        items: &[
            Large((Icon::Table, "datalink", "Data Link")),
            Small(&[(Icon::Import, "datalinkupdate", "Download from Source"), (Icon::Export, "datalinkupload", "Upload to Source")]),
        ],
    },
    Panel { name: "Location", items: &[Large((Icon::Orbit, "geographiclocation", "Set Location"))] },
];

pub const ANNOTATE: &[Panel] = &[
    Panel {
        name: "Text",
        items: &[
            Large((Icon::MText, "mtext", "Multiline Text")),
            Icons(&[(Icon::Text, "spell", "Check Spelling"), (Icon::Search, "find", "Find Text"), (Icon::TextStyle, "style", "Text Style")]),
            Rows(&[Row::Combo(Combo::TextStyle), Row::Field("Find text"), Row::Combo(Combo::TextHeight)]),
        ],
    },
    Panel {
        name: "Dimensions",
        items: &[
            Large((Icon::DimAligned, "dim", "Dimension")),
            Rows(&[
                Row::Combo(Combo::DimStyle),
                Row::Combo(Combo::DimLayer),
                Row::Buttons(&[
                    (Icon::DimLinear, "dimlinear", "Linear"),
                    (Icon::QDim, "qdim", "Quick"),
                    (Icon::DimContinue, "dimcontinue", "Continue"),
                ]),
            ]),
            Icons(&[
                (Icon::Break, "dimbreak", "Break"),
                (Icon::Distance, "dimspace", "Adjust Space"),
                (Icon::DimLinear, "dimjogline", "Dimension, Dimjogline"),
            ]),
            Icons(&[(Icon::Search, "diminspect", "Inspect"), (Icon::Redo, "dimupdate", "Update"), (Icon::Join, "dimreassociate", "Reassociate")]),
        ],
    },
    Panel { name: "Centerlines", items: &[Large((Icon::Circle, "centermark", "Center Mark")), Large((Icon::Line, "centerline", "Centerline"))] },
    Panel {
        name: "Leaders",
        items: &[
            Large((Icon::MLeader, "mleader", "Multileader")),
            Rows(&[
                Row::Combo(Combo::MLeaderStyle),
                Row::Combo(Combo::LeaderLayer),
                Row::Buttons(&[
                    (Icon::AddLeader, "aimleadereditadd", ""),
                    (Icon::RemoveLeader, "aimleadereditremove", ""),
                    (Icon::AlignLeaders, "mleaderalign", ""),
                    (Icon::Group, "mleadercollect", ""),
                ]),
            ]),
        ],
    },
    Panel {
        name: "Tables",
        items: &[
            Large((Icon::Table, "table", "Table")),
            Rows(&[
                Row::Combo(Combo::TableStyle),
                Row::Buttons(&[(Icon::Export, "tableexport", "")]),
                Row::Buttons(&[(Icon::Table, "datalink", "Link Data")]),
            ]),
        ],
    },
    Panel { name: "Markup", items: &[Large((Icon::Wipeout, "wipeout", "Wipeout")), Large((Icon::RevCloud, "revcloud", "Revision Cloud"))] },
    Panel {
        name: "Annotation Scaling",
        items: &[
            Large((Icon::Annotative, "objectscale", "Add Current Scale")),
            Small(&[
                (Icon::List, "scalelistedit", "Scale List"),
                (Icon::Annotation, "objectscale", "Add/Delete Scales"),
                (Icon::Annotative, "annoreset", "Sync Scale Positions"),
            ]),
        ],
    },
];

pub const VIEW: &[Panel] = &[
    Panel { name: "Viewport Tools", items: &[Large((Icon::Constraint, "ucsicon", "UCS Icon")), Large((Icon::Menu, "navbar", "Navigation Bar"))] },
    Panel {
        name: "Named Views",
        items: &[Rows(&[
            Row::Combo(Combo::NamedView),
            Row::Buttons(&[(Icon::New, "view", "New View")]),
            Row::Buttons(&[(Icon::List, "view", "View Manager")]),
        ])],
    },
    Panel {
        name: "Model Viewports",
        items: &[
            Large((Icon::Rectangle, "vports", "Viewport Configuration")),
            Small(&[(Icon::List, "vports", "Named"), (Icon::Join, "vports", "Join"), (Icon::Redo, "vports", "Restore")]),
        ],
    },
    Panel { name: "Review", items: &[Large((Icon::Preview, "compare", "DWG Compare"))] },
    Panel { name: "History", items: &[Large((Icon::List, "activityinsights", "Activity Insights"))] },
    Panel {
        name: "Palettes",
        items: &[
            Large((Icon::Blocks, "toolpalettes", "Tool Palettes")),
            Large((Icon::Properties, "properties", "Properties")),
            Large((Icon::Blocks, "ui.dialog.blocks", "Blocks")),
            Large((Icon::Share, "traces", "Traces")),
            Large((Icon::List, "count", "Count")),
            Large((Icon::Search, "geometrycleanup", "Geometry Cleanup")),
            Large((Icon::PageSetup, "sheetset", "Sheet Set Manager")),
        ],
    },
    Panel {
        name: "Interface",
        items: &[
            Large((Icon::Switcher, "ui.switch.windows", "Switch Windows")),
            Large((Icon::Switcher, "ui.toggle.filetabs", "File Tabs")),
            Large((Icon::Switcher, "ui.toggle.layouttabs", "Layout Tabs")),
            Small(&[
                (Icon::MoveUp, "syswindows", "Tile Horizontally"),
                (Icon::MoveTop, "syswindows", "Tile Vertically"),
                (Icon::MoveDown, "syswindows", "Cascade"),
            ]),
        ],
    },
];

pub const MANAGE: &[Panel] = &[
    Panel {
        name: "Customization",
        items: &[
            Large((Icon::Gear, "cui", "User Interface")),
            Large((Icon::Blocks, "customize", "Tool Palettes")),
            Small(&[(Icon::Import, "cuiimport", "Import"), (Icon::Export, "cuiexport", "Export"), (Icon::List, "aliasedit", "Edit Aliases")]),
        ],
    },
    Panel { name: "Applications", items: &[Large((Icon::Gear, "appload", "Load Application")), Large((Icon::List, "script", "Run Script"))] },
    Panel {
        name: "Cleanup",
        items: &[
            Large((Icon::Search, "geometrycleanup", "Geometry Cleanup")),
            Large((Icon::Erase, "purge", "Purge")),
            Small(&[(Icon::List, "audit", "Audit"), (Icon::Erase, "overkill", "Overkill")]),
        ],
    },
];

pub const OUTPUT: &[Panel] = &[
    Panel {
        name: "Plot",
        items: &[
            Large((Icon::Plot, "plot", "Plot")),
            Large((Icon::Publish, "publish", "Batch Plot")),
            Large((Icon::Preview, "preview", "Preview")),
            Small(&[
                (Icon::PageSetup, "pagesetup", "Page Setup Manager"),
                (Icon::List, "viewplotdetails", "View Details"),
                (Icon::Plot, "plottermanager", "Plotter Manager"),
            ]),
        ],
    },
    Panel {
        name: "Export to DWF/PDF",
        items: &[
            Large((Icon::Export, "export", "Export")),
            Rows(&[
                Row::Combo(Combo::ExportWhat),
                Row::Combo(Combo::ExportSetup),
                Row::Buttons(&[(Icon::Preview, "preview", ""), (Icon::Export, "export", ""), (Icon::Publish, "publish", "")]),
            ]),
        ],
    },
];

/// The Layout tab while a layout is current: Layout (New, Page Setup) and Layout Viewports
/// (Insert View, Rectangular, Clip, Lock).
pub const LAYOUT: &[Panel] = &[
    Panel { name: "Layout", items: &[Large((Icon::New, "layout", "New")), Large((Icon::PageSetup, "pagesetup", "Page Setup"))] },
    Panel {
        name: "Layout Viewports",
        items: &[
            Large((Icon::Insert, "insertview", "Insert View")),
            Small(&[(Icon::Rectangle, "mview", "Rectangular"), (Icon::Wipeout, "vpclip", "Clip"), (Icon::Lock, "mview", "Lock")]),
        ],
    },
];
