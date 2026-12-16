//! Fork: the Cutting Mat panel (C7.2): what is set once for a document, the mat, where the
//! artboard lies on it and whether it goes off it (a mirrored cut is the Send window's since
//! C14.11, with the material it is for); and, one panel each since
//! C14.9, the Tiles panel (C14.7) and the Nesting panel (C8.5). Print & Cut is its own panel since
//! C12.2 ([`super::print`]); only what asks for something is said (C9.1), and how the canvas shows
//! the mat is in the View menu. Cut Settings (the parent module) holds what is set per object and per cut.

use craft::theme::variant::Tone;
use craft::ui::contract::{Bind, Entry, Props as _, Show as _, ShowContainer as _};
use craft::ui::display::{Shade, Text};
use craft::ui::form::Field;
use craft::ui::layout_components::Row;
use craft::ui::pickers::Select;
use egui::Ui;
use serde_json::{Value, json};

use super::{Num, mm_field, mm_row, set};
use crate::VectorcraftApp;

pub const ID: &str = "cuttingMat";
pub const TILES_ID: &str = "cuttingTiles";
pub const NESTING_ID: &str = "cuttingNesting";

/// The mat, where the artboard lies on it, and whether it fits.
fn mat_rows(app: &mut VectorcraftApp, ui: &mut Ui, info: &Value) {
    let s = &info["settings"];
    let mats: Vec<&Value> = info["mats"].as_array().map(|a| a.iter().collect()).unwrap_or_default();
    let mat = s["mat"].as_str().unwrap_or_default();
    let custom = mat == "custom";
    // C17.1: material fed from the roll, with no mat: its width and the length to cut.
    let roll = mat == vectorcraft_cutjob::ROLL;
    let mut labels: Vec<&str> = mats.iter().map(|m| m["label"].as_str().unwrap_or_default()).collect();
    labels.push(tl!("Custom"));
    labels.push(tl!("Roll (no mat)"));
    let current = if custom {
        Some(mats.len())
    } else if roll {
        Some(mats.len() + 1)
    } else {
        mats.iter().position(|m| m["id"] == mat)
    };
    let approximate = !custom && !roll && info["mat"]["approximate"].as_bool() == Some(true);
    Field::new(tl!("Mat")).show(ui, |ui, _| {
        Row::new().show(ui, |ui, _| {
            if let Some(i) = super::pick(ui, tl!("Mat"), "mat", current, &labels) {
                let id = match mats.get(i).and_then(|m| m["id"].as_str()) {
                    Some(id) => id,
                    None if i == mats.len() => "custom",
                    None => vectorcraft_cutjob::ROLL,
                };
                set(app, json!({ "mat": id }));
            }
            // A note, not a warning: every built-in mat's cut area is measured, not published.
            if approximate {
                Text::new("≈").shade(Shade::Muted).tooltip(tl!("The cut area isn't from the maker's specifications: check it on the mat.")).show(ui);
            }
        });
    });
    if custom || roll {
        let size = |i: usize| s["customMatMm"][i].as_f64().unwrap_or(304.8);
        // C18.18: each field named, as the roll's width and length aren't a mat's width and height.
        if let Some(w) = mm_row(ui, tl!("Width"), "mat-w", size(0), 10.0) {
            set(app, json!({ "customMatMm": [w, size(1)] }));
        }
        let label = if roll { tl!("Length") } else { tl!("Height") };
        Field::new(label).show(ui, |ui, _| {
            Row::new().show(ui, |ui, _| {
                if let Some(h) = mm_field(ui, label, "mat-h", size(1), 10.0) {
                    set(app, json!({ "customMatMm": [size(0), h] }));
                }
                if roll {
                    super::note(ui, tl!("to cut"));
                }
            });
        });
    }
    let orientations = ["Portrait", "Landscape"];
    let landscape = s["orientation"] == "landscape";
    if let Some(i) = super::choice(ui, tl!("Orientation"), "orientation", Some(usize::from(landscape)), &orientations) {
        set(app, json!({ "orientation": if i == 1 { "landscape" } else { "portrait" } }));
    }
    let artboards: Vec<String> = app.session.active().map(|st| st.doc.artboards.iter().map(|a| a.name.clone()).collect()).unwrap_or_default();
    if artboards.len() > 1 {
        let names: Vec<&str> = artboards.iter().map(String::as_str).collect();
        let i = s["artboard"].as_u64().and_then(|i| usize::try_from(i).ok()).unwrap_or(0);
        let mut picked = None;
        Field::new(tl!("Artboard")).show(ui, |ui, _| picked = super::pick(ui, tl!("Artboard"), "artboard", Some(i), &names));
        if let Some(i) = picked {
            set(app, json!({ "artboard": i }));
        }
    }
    let offset = |i: usize| s["offsetMm"][i].as_f64().unwrap_or(0.0);
    // The artboard's place on the mat, from the cut area's top-left corner: each field named
    // (C18.18: two bare fields read as a size).
    Field::new(tl!("Offset")).show(ui, |ui, _| {
        Row::new().wrap(true).show(ui, |ui, _| {
            super::note(ui, "X");
            if let Some(x) = mm_field(ui, "X", "offset-x", offset(0), -3_000.0) {
                set(app, json!({ "offsetMm": [x, offset(1)] }));
            }
            super::note(ui, "Y");
            if let Some(y) = mm_field(ui, "Y", "offset-y", offset(1), -3_000.0) {
                set(app, json!({ "offsetMm": [offset(0), y] }));
            }
        });
    });
    let clip = s["clipToMat"].as_bool() == Some(true);
    if super::check_hint(
        ui,
        "Clip to Mat",
        clip,
        "Lines that run off the cut area are cut up to its edge. Off: a job that runs off the mat isn't sent.",
    ) {
        set(app, json!({ "clipToMat": !clip }));
    }
    if info["placement"]["fits"].as_bool() == Some(false) {
        super::toned(ui, Tone::Bad, tl!("The artboard goes off the mat."));
    }
}

/// What the Tiles section keeps between frames: the overlap asked for and what the last Tile said.
#[derive(Clone, Debug)]
struct TileChoice {
    overlap_mm: f64,
    note: Option<(bool, String)>,
}

impl Default for TileChoice {
    fn default() -> Self {
        TileChoice { overlap_mm: vectorcraft_cutting::tile::DEFAULT_OVERLAP_MM, note: None }
    }
}

/// Tiles (C14.7): a design larger than the mat as artboards the mat's size, overlapping, each cut
/// on its own sheet (`cutting.tile`, one undo step).
fn tile_rows(app: &mut VectorcraftApp, ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    let mut c: TileChoice = crate::panels::pstate(&ctx, "cutting-tile");
    super::intro(
        ui,
        tl!("Cut a design larger than the mat in parts, each on its own sheet. Works on the selection, or the artboard when nothing is selected."),
    );
    let (lo, hi) = vectorcraft_cutting::tile::OVERLAP_MM;
    if let Some(v) = mm_row(ui, tl!("Overlap"), "tile-overlap", c.overlap_mm, lo) {
        c.overlap_mm = v.clamp(lo, hi);
    }
    let hint = tl!(
        "Artboards the size of the mat over the selection, or over the artboard, each cut on its own sheet: choose one as the Artboard in Cutting Mat, or step through them in Send to Cutter."
    );
    if super::button(ui, tl!("Tile onto Mats"), true, Some(hint)) {
        c.note = Some(match app.run("cutting.tile", json!({ "overlapMm": c.overlap_mm })) {
            Ok(r) => (false, format!("{} {} ({} × {})", r["artboards"].as_array().map_or(0, Vec::len), tl!("tiles"), r["cols"], r["rows"])),
            Err(e) => (true, e),
        });
    }
    super::outcome(ui, c.note.as_ref());
    crate::panels::set_pstate(&ctx, "cutting-tile", c);
}

/// What the Nesting section keeps between frames: the gap and turns asked for, and what the last
/// Nest said.
#[derive(Clone, Debug)]
struct NestChoice {
    gap_mm: f64,
    rotate: bool,
    /// Every 15°, not quarter turns (C13.2).
    fine: bool,
    /// What doesn't fit goes onto new sheets (C8.6).
    sheets: bool,
    /// Replicate (C13.1): this many more of each piece, nested with them.
    copies: usize,
    note: Option<(bool, String)>,
}

impl Default for NestChoice {
    fn default() -> Self {
        NestChoice { gap_mm: 2.0, rotate: true, fine: false, sheets: false, copies: 0, note: None }
    }
}

/// Nesting (C8.5): the pieces placed close together on the mat by their true shapes, the selected
/// ones or all, one undo step (`cutting.nest`).
fn nest_rows(app: &mut VectorcraftApp, ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    let mut c: NestChoice = crate::panels::pstate(&ctx, "cutting-nest");
    super::intro(ui, tl!("Packs the pieces close together on the mat by their shapes. Each top-level object or group is one piece."));
    if let Some(v) = mm_row(ui, tl!("Gap"), "nest-gap", c.gap_mm, 0.0) {
        c.gap_mm = v.clamp(0.0, 50.0);
    }
    let choices = ["Off", "Quarter Turns", "Every 15°"];
    let shown = match (c.rotate, c.fine) {
        (false, _) => 0,
        (true, false) => 1,
        (true, true) => 2,
    };
    if let Some(i) = super::choice(ui, tl!("Turn Pieces"), "nest-turns", Some(shown), &choices) {
        (c.rotate, c.fine) = (i > 0, i == 2);
    }
    if super::check_hint(ui, "Onto New Sheets", c.sheets, "What doesn't fit goes onto new artboards beside this one, each cut on its own.") {
        c.sheets = !c.sheets;
    }
    // More of each piece, made and nested with them (0: just the pieces).
    let max = vectorcraft_cutting::nest::MAX_COPIES as f64;
    if let Some(v) = super::number_row(ui, tl!("Extra Copies"), "nest-copies", c.copies as f64, &Num::whole(0.0..=max)) {
        // Whole and in range after the clamp: the cast is exact.
        c.copies = v.round().clamp(0.0, max) as usize;
    }
    let selected = app.session.active().is_some_and(|st| !st.selection.is_empty());
    let label = if selected { "Nest Selected" } else { "Nest All" };
    if super::button(ui, tl!(label), true, None) {
        let turns = if !c.rotate {
            "none"
        } else if c.fine {
            "fine"
        } else {
            "quarter"
        };
        let p = json!({ "gapMm": c.gap_mm, "turns": turns, "sheets": c.sheets, "copies": c.copies });
        c.note = Some(match app.run("cutting.nest", p) {
            Ok(r) => nest_note(&r, c.sheets),
            Err(e) => (true, e),
        });
    }
    // C18.4: the selection as the template of a batch, one copy a data set, when there are some.
    let records = app.session.active().map_or(0, |st| st.doc.variables.datasets.len());
    if selected && records > 0 {
        let hint = tl!(
            "One copy of the selected design for each data set (Window › Variables), with each record's text in it, nested onto as few sheets as hold them; the design itself is hidden. Bind the text that changes to a variable first."
        );
        if super::button(ui, tl!("Batch from Data Sets"), true, Some(hint)) {
            c.note = Some(match app.run("cutting.batch", json!({ "gapMm": c.gap_mm, "rotate": c.rotate })) {
                Ok(r) => {
                    let (n, sheets) = (r["records"].as_array().map_or(0, Vec::len), r["sheets"].as_array().map_or(0, Vec::len));
                    (false, format!("{n} {} {sheets} {}", tl!("records nested on"), tl!("sheets")))
                }
                Err(e) => (true, e),
            });
        }
    }
    // C18.13: the selected pieces moved to another sheet by hand.
    let sheets: Vec<String> = app.session.active().map(|st| st.doc.artboards.iter().map(|a| a.name.clone()).collect()).unwrap_or_default();
    if selected && sheets.len() > 1 {
        let entries: Vec<Entry<usize>> = sheets.iter().enumerate().map(|(i, name)| Entry::new(i, name.clone())).collect();
        let mut picked = None;
        Field::new(tl!("Move to")).show(ui, |ui, _| {
            // No sheet is the current one: the list is a command, named by its placeholder.
            picked = Select::new(tl!("Move to"), Bind::given(usize::MAX), &entries)
                .id_salt(("cutting", "sheet-move"))
                .placeholder(tl!("Sheet…"))
                .show(ui)
                .events
                .committed()
                .copied()
                .filter(|i| *i < sheets.len());
        });
        if let Some(i) = picked {
            c.note = Some(match app.run("cutting.sheet.move", json!({ "sheet": i })) {
                Ok(r) => (false, format!("{} {}", r["moved"].as_array().map_or(0, Vec::len), tl!("moved"))),
                Err(e) => (true, e),
            });
        }
    }
    super::outcome(ui, c.note.as_ref());
    crate::panels::set_pstate(&ctx, "cutting-nest", c);
}

/// What a nesting did, in a line, and whether it calls for attention.
fn nest_note(r: &Value, sheets: bool) -> (bool, String) {
    let moved = r["moved"].as_array().map_or(0, Vec::len);
    let left = r["unplaced"].as_array().map_or(0, Vec::len);
    let used = r["usedLengthMm"].as_f64().unwrap_or(0.0);
    let (mut bad, mut text) = if sheets {
        let n = r["sheets"].as_array().map_or(0, Vec::len);
        let mut text = format!("{moved} {} {n} {}", tl!("nested on"), tl!("sheets"));
        if left > 0 {
            text = format!("{text}; {left} {}", tl!("too large for a sheet stayed where they were"));
        }
        (left > 0, text)
    } else if left > 0 {
        (true, format!("{moved} {} {used:.0} mm; {left} {}", tl!("nested in"), tl!("didn't fit and stayed where they were")))
    } else if r.get("copies").is_some() {
        (false, format!("{moved} {}", tl!("nested")))
    } else {
        (false, format!("{moved} {} {used:.0} mm {}", tl!("nested in"), tl!("of the mat")))
    };
    if let Some(out) = r["copiesLeftOut"].as_u64().filter(|n| *n > 0) {
        bad = true;
        text = format!("{text}; {out} {}", tl!("copies didn't fit and were left out"));
    }
    (bad, text)
}

pub fn show(app: &mut VectorcraftApp, ui: &mut Ui) {
    if !super::has_document(app, ui) {
        return;
    }
    let Ok(info) = app.session.execute("cutting.settings.get", &json!({})) else { return };
    super::intro(ui, tl!("The mat the machine takes, and where the artboard lies on it."));
    mat_rows(app, ui, &info);
}

/// The Tiles panel.
pub fn show_tiles(app: &mut VectorcraftApp, ui: &mut Ui) {
    if super::has_document(app, ui) {
        tile_rows(app, ui);
    }
}

/// The Nesting panel.
pub fn show_nesting(app: &mut VectorcraftApp, ui: &mut Ui) {
    if super::has_document(app, ui) {
        nest_rows(app, ui);
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use serde_json::{Value, json};

    use super::*;
    use crate::tests::panel_harness::Panel;

    type Show = fn(&mut VectorcraftApp, &mut Ui);

    /// `app` with the panel `which` names drawn over it: a test changes `which` to draw another.
    fn panel(app: VectorcraftApp, which: &Rc<Cell<Show>>) -> Panel {
        let which = Rc::clone(which);
        Panel::showing(app, move |app, ui| (which.get())(app, ui))
    }

    /// A new app, with a document `size` points wide and high when one is given.
    fn app(size: Option<(u32, u32)>) -> VectorcraftApp {
        let mut app = VectorcraftApp::new(vectorcraft_engine::Session::new(), Default::default());
        if let Some((w, h)) = size {
            app.run("file.new", json!({"width": w, "height": h})).unwrap();
        }
        app
    }

    /// Whether the panel shows `t`: as painted text, or as a control's name or its value.
    fn has(panel: &Panel, t: &str) -> bool {
        !panel.painted(t).is_empty() || panel.shows(t) || panel.shows_value(t)
    }

    /// Runs `id` on the panel's app, then draws the panel again.
    fn run(panel: &mut Panel, id: &str, p: Value) -> Value {
        let r = panel.app().run(id, p).unwrap();
        redraw(panel);
        r
    }

    /// Draws the panel again, as after a change it didn't make itself.
    fn redraw(panel: &mut Panel) {
        panel.frame();
        panel.frame();
    }

    /// The mat and the artboard on it; no cutting settings, no view switches (the View menu's),
    /// and a line only when the artboard goes off the mat (C9.1).
    #[test]
    fn the_panel_shows_the_mat() {
        let which = Rc::new(Cell::new(show as Show));
        let mut p = panel(app(None), &which);
        assert!(has(&p, "Open a document to cut it."), "{:?}", p.texts());
        run(&mut p, "file.new", json!({"width": 200, "height": 200}));
        for label in ["Mat", "Orientation", "Offset", "Clip to Mat"] {
            assert!(has(&p, label), "{label}: {:?}", p.texts());
        }
        for gone in
            ["Cut Mirrored", "Force", "Send to Cutter…", "Cutting View", "Show Toolpaths", "The artboard fits the mat.", "Overlap", "Nest All"]
        {
            assert!(!has(&p, gone), "{gone}: {:?}", p.texts());
        }
        assert!(!p.texts().iter().any(|(x, _)| x.starts_with("The cut area isn't")), "a hover note now: {:?}", p.texts());
        // C14.9: tiles and nesting are panels of their own.
        which.set(show_tiles);
        redraw(&mut p);
        assert!(has(&p, "Overlap") && has(&p, "Tile onto Mats"), "{:?}", p.texts());
        which.set(show);
        run(&mut p, "cutting.settings.set", json!({"offsetMm": [300, 0]}));
        assert!(has(&p, "The artboard goes off the mat."), "{:?}", p.texts());
        // C17.1: fed from the roll, its width and the length to cut.
        run(&mut p, "cutting.settings.set", json!({"mat": "roll", "offsetMm": [0, 0]}));
        assert!(has(&p, "Roll (no mat)") && has(&p, "Width") && has(&p, "Length"), "{:?} {:?}", p.texts(), p.values());
        // C18.18: the offset's fields are named.
        assert!(has(&p, "X") && has(&p, "Y"), "{:?}", p.texts());
    }

    /// C8.5: the Nesting section nests every piece, or the selection when there is one.
    #[test]
    fn the_panel_nests_the_pieces() {
        let which = Rc::new(Cell::new(show_nesting as Show));
        let mut p = panel(app(Some((1200, 300))), &which);
        run(&mut p, "shape.rectangle", json!({"x": 1000, "y": 20, "width": 100, "height": 100}));
        assert!(has(&p, "Nest Selected"), "the new rectangle is selected");
        run(&mut p, "select.none", json!({}));
        assert!(has(&p, "Nest All") && has(&p, "Turn Pieces") && has(&p, "Gap"), "{:?}", p.texts());
        assert!(p.app().run("cutting.job", json!({})).is_err(), "off the mat");
        run(&mut p, "cutting.nest", json!({}));
        assert!(p.app().run("cutting.job", json!({})).is_ok(), "nested onto it");
        assert!(has(&p, "Extra Copies"), "Replicate (C13.1)");
        let r = run(&mut p, "cutting.nest", json!({"copies": 3}));
        assert_eq!(super::nest_note(&r, false), (false, "4 nested".to_string()));
        let left = json!({"moved": [1], "unplaced": [], "copies": 1, "copiesLeftOut": 7});
        assert!(super::nest_note(&left, false).0 && super::nest_note(&left, false).1.contains("7 copies didn't fit"));
    }
}
