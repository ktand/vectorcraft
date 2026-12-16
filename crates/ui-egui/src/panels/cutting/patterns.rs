//! Fork: the panels of designs made from the selected art or the artboard for the machine to draw
//! or cut (C14.0, one panel each since C14.9): the Sketch Fill panel, lines for the pen (C13.3,
//! patterns C14.5); the Rhinestones panel, a rhinestone template (C13.4, stone sizes and a radial
//! fill C14.5); and the Puzzle panel (C13.5).

use craft::ui::contract::ShowContainer as _;
use craft::ui::form::Field;
use egui::Ui;
use serde_json::json;
use vectorcraft_cutting::hatch::Pattern;
use vectorcraft_cutting::stones::Fill;

use super::{Num, button, choice, mm_row, number_row, outcome, pick};
use crate::VectorcraftApp;

/// The Sketch Fill panel: the id is the one Patterns had, so a saved workspace still opens it.
pub const ID: &str = "cuttingPatterns";
pub const RHINESTONES_ID: &str = "cuttingRhinestones";
pub const PUZZLE_ID: &str = "cuttingPuzzle";

/// What the Sketch Fill section keeps between frames: the pattern, spacing, angle and
/// cross-hatching asked for, and what the last Add Sketch Fill said.
#[derive(Clone, Debug)]
struct SketchChoice {
    pattern: Pattern,
    spacing_mm: f64,
    angle_deg: f64,
    cross: bool,
    note: Option<(bool, String)>,
}

impl Default for SketchChoice {
    fn default() -> Self {
        use vectorcraft_cutting::hatch::{DEFAULT_ANGLE_DEG, DEFAULT_SPACING_MM};
        SketchChoice { pattern: Pattern::Lines, spacing_mm: DEFAULT_SPACING_MM, angle_deg: DEFAULT_ANGLE_DEG, cross: false, note: None }
    }
}

/// Sketch fill for the selected art (C13.3): lines across it for a pen, rings or a spiral, how far
/// apart, and for lines at what angle, crossed or not (`cutting.sketchFill`, one undo step).
fn sketch_rows(app: &mut VectorcraftApp, ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    let mut c: SketchChoice = crate::panels::pstate(&ctx, "cutting-sketch");
    super::intro(ui, tl!("Fills the selected shapes with lines for a pen to draw, since a pen draws lines, not areas."));
    let patterns = [Pattern::Lines, Pattern::Concentric, Pattern::Spiral];
    let labels = ["Lines", "Concentric", "Spiral"];
    let shown = patterns.iter().position(|p| *p == c.pattern).unwrap_or(0);
    if let Some(i) = choice(ui, tl!("Pattern"), "sketch-pattern", Some(shown), &labels) {
        c.pattern = patterns.get(i).copied().unwrap_or_default();
    }
    let (lo, hi) = vectorcraft_cutting::hatch::SPACING_MM;
    if let Some(v) = mm_row(ui, tl!("Spacing"), "sketch-spacing", c.spacing_mm, lo) {
        c.spacing_mm = v.clamp(lo, hi);
    }
    // The angle and crossing are the straight lines' alone.
    if c.pattern == Pattern::Lines {
        let num = Num::whole(-180.0..=180.0).step(15.0).unit("°");
        if let Some(v) = number_row(ui, tl!("Angle"), "sketch-angle", c.angle_deg, &num) {
            c.angle_deg = v.clamp(-180.0, 180.0);
        }
        if super::check_hint(ui, "Cross-Hatch", c.cross, "A second set of lines across the first.") {
            c.cross = !c.cross;
        }
    }
    let selected = app.session.active().is_some_and(|st| !st.selection.is_empty());
    let hint = tl!("Lines across the selected shapes for a pen to draw. Choose the Pen as the tool in Send to Cutter's Tool Settings to draw them.");
    if button(ui, tl!("Add Sketch Fill"), selected, Some(hint)) {
        let p = json!({ "pattern": c.pattern.id(), "spacingMm": c.spacing_mm, "angleDeg": c.angle_deg, "cross": c.cross });
        c.note = Some(match app.run("cutting.sketchFill", p) {
            Ok(r) => (false, format!("{} {}", r["lines"], tl!("lines added"))),
            Err(e) => (true, e),
        });
    }
    super::select_hint(ui, selected, "Select the shapes to fill first.");
    outcome(ui, c.note.as_ref());
    crate::panels::set_pstate(&ctx, "cutting-sketch", c);
}

/// What the Rhinestones section keeps between frames: the hole and gap asked for, what fills the
/// inside, and what the last Add Template said.
#[derive(Clone, Debug)]
struct StoneChoice {
    hole_mm: f64,
    gap_mm: f64,
    fill: Fill,
    note: Option<(bool, String)>,
}

impl Default for StoneChoice {
    fn default() -> Self {
        use vectorcraft_cutting::stones::{DEFAULT_GAP_MM, DEFAULT_HOLE_MM};
        StoneChoice { hole_mm: DEFAULT_HOLE_MM, gap_mm: DEFAULT_GAP_MM, fill: Fill::None, note: None }
    }
}

/// A rhinestone template from the selected art (C13.4): the stone (a size that sets the hole) or
/// the hole itself, the spacing, and what fills the inside (`cutting.rhinestones`, one undo step;
/// the art hidden and set to No Cut).
fn stone_rows(app: &mut VectorcraftApp, ui: &mut Ui) {
    use vectorcraft_cutting::stones::{GAP_MM, HOLE_ALLOWANCE_MM, HOLE_MM, STONES};
    let ctx = ui.ctx().clone();
    let mut c: StoneChoice = crate::panels::pstate(&ctx, "cutting-stones");
    super::intro(ui, tl!("A template sheet with a hole for each rhinestone, along the selected shapes."));
    // Stone sizes are names (SS6…), shown as they are; any other hole is Custom.
    let mut sizes: Vec<String> = STONES.iter().map(|(id, mm)| format!("{} ({mm} mm)", id.to_uppercase())).collect();
    sizes.push(tl!("Custom").to_string());
    let names: Vec<&str> = sizes.iter().map(String::as_str).collect();
    let shown = STONES.iter().position(|(_, mm)| (mm + HOLE_ALLOWANCE_MM - c.hole_mm).abs() < 1e-6).unwrap_or(STONES.len());
    let mut picked = None;
    Field::new(tl!("Stone")).show(ui, |ui, _| picked = pick(ui, tl!("Stone"), "stone-size", Some(shown), &names));
    if let Some((_, mm)) = picked.and_then(|i| STONES.get(i)) {
        c.hole_mm = mm + HOLE_ALLOWANCE_MM;
    }
    if let Some(v) = mm_row(ui, tl!("Hole"), "stone-hole", c.hole_mm, HOLE_MM.0) {
        c.hole_mm = v.clamp(HOLE_MM.0, HOLE_MM.1);
    }
    if let Some(v) = mm_row(ui, tl!("Gap"), "stone-gap", c.gap_mm, GAP_MM.0) {
        c.gap_mm = v.clamp(GAP_MM.0, GAP_MM.1);
    }
    let fills = [Fill::None, Fill::Grid, Fill::Radial];
    let fill_labels = ["Outline Only", "Grid", "Radial"];
    let shown = fills.iter().position(|f| *f == c.fill).unwrap_or(0);
    if let Some(i) = choice(ui, tl!("Fill Inside"), "stone-fill", Some(shown), &fill_labels) {
        c.fill = fills.get(i).copied().unwrap_or_default();
    }
    let selected = app.session.active().is_some_and(|st| !st.selection.is_empty());
    let hint = tl!("Holes for rhinestones round the selected shapes, a little larger than the stones. The art is hidden and set to No Cut.");
    if button(ui, tl!("Add Template"), selected, Some(hint)) {
        let fill = match c.fill {
            Fill::None => "none",
            Fill::Grid => "grid",
            Fill::Radial => "radial",
        };
        c.note = Some(match app.run("cutting.rhinestones", json!({ "holeMm": c.hole_mm, "gapMm": c.gap_mm, "fill": fill })) {
            Ok(r) => (false, format!("{} {}", r["stones"], tl!("holes"))),
            Err(e) => (true, e),
        });
    }
    super::select_hint(ui, selected, "Select the shapes first.");
    outcome(ui, c.note.as_ref());
    crate::panels::set_pstate(&ctx, "cutting-stones", c);
}

/// What the Puzzle section keeps between frames: its size and shape, the seed, and what the last
/// Add Puzzle said.
#[derive(Clone, Debug)]
struct PuzzleChoice {
    rows: f64,
    cols: f64,
    curvature: bool,
    curve: f64,
    ripple: f64,
    wobble: f64,
    seed: u32,
    note: Option<(bool, String)>,
}

impl Default for PuzzleChoice {
    fn default() -> Self {
        PuzzleChoice { rows: 4.0, cols: 4.0, curvature: true, curve: 100.0, ripple: 100.0, wobble: 100.0, seed: 1, note: None }
    }
}

/// A whole-number field in the Puzzle section, `lo` to `hi`.
fn count_row(ui: &mut Ui, label: &str, id: &'static str, v: &mut f64, unit: &'static str, (lo, hi): (f64, f64)) {
    if let Some(n) = number_row(ui, label, id, *v, &Num::whole(lo..=hi).unit(unit)) {
        *v = n.round().clamp(lo, hi);
    }
}

/// Whether the selection is one puzzle, which Randomize makes again in place.
fn puzzle_selected(app: &VectorcraftApp) -> bool {
    app.session.active().is_some_and(|st| {
        let mut ids = st.selection.objects.iter();
        match (ids.next(), ids.next()) {
            (Some(id), None) => st.doc.node(*id).is_some_and(|n| {
                n.extras().attrs.as_deref().is_some_and(|a| a.foreign.iter().any(|f| f.ns == vectorcraft_cutting::ops::NS && f.name == "puzzle"))
            }),
            _ => false,
        }
    })
}

/// A jigsaw over the selection, or the artboard with nothing selected (C13.5): rows and columns,
/// the knobs' curve, the sides' ripple and the grid's wobble; Randomize makes the selected puzzle
/// again with another seed (`cutting.puzzle`, one undo step).
fn puzzle_rows(app: &mut VectorcraftApp, ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    let mut c: PuzzleChoice = crate::panels::pstate(&ctx, "cutting-puzzle");
    super::intro(ui, tl!("Jigsaw cut lines over the selected art, or the whole artboard when nothing is selected. The art stays, to be printed."));
    let (lo, hi) = vectorcraft_cutting::puzzle::ROWS;
    let rows = (f64::from(lo), f64::from(hi));
    count_row(ui, tl!("Rows"), "puzzle-rows", &mut c.rows, "", rows);
    count_row(ui, tl!("Columns"), "puzzle-cols", &mut c.cols, "", rows);
    if super::check_hint(ui, "Curvature", c.curvature, "Knobs and waves. Off: a plain grid of rectangles.") {
        c.curvature = !c.curvature;
    }
    if c.curvature {
        count_row(ui, tl!("Curve"), "puzzle-curve", &mut c.curve, "%", (0.0, 100.0));
        count_row(ui, tl!("Ripple"), "puzzle-ripple", &mut c.ripple, "%", (0.0, 100.0));
        count_row(ui, tl!("Wobble"), "puzzle-wobble", &mut c.wobble, "%", (0.0, 100.0));
    }
    let one = puzzle_selected(app);
    let selected = app.session.active().is_some_and(|st| !st.selection.is_empty());
    let run = |app: &mut VectorcraftApp, c: &mut PuzzleChoice| {
        // The fields hold whole numbers as f64; the command takes integers.
        let (rows, cols) = (c.rows.round() as u32, c.cols.round() as u32);
        let p =
            json!({ "rows": rows, "cols": cols, "curvature": c.curvature, "curve": c.curve, "ripple": c.ripple, "wobble": c.wobble, "seed": c.seed });
        c.note = Some(match app.run("cutting.puzzle", p) {
            Ok(r) => (false, format!("{} {}", r["pieces"], tl!("pieces"))),
            Err(e) => (true, e),
        });
    };
    let label = if one {
        tl!("Apply to Selected Puzzle")
    } else if selected {
        tl!("Add Puzzle over Selection")
    } else {
        tl!("Add Puzzle over Artboard")
    };
    if button(ui, label, true, Some(tl!("A jigsaw's cut lines on top of the art, which stays as it is to be printed."))) {
        run(app, &mut c);
    }
    // Only with a puzzle selected: a greyed button that rarely applies is noise.
    if one && button(ui, tl!("Randomize Selected Puzzle"), true, Some(tl!("The same puzzle with another layout of knobs and wobble."))) {
        // Another seed, the next in a fixed sequence: deterministic, never the same twice running.
        c.seed = c.seed.wrapping_mul(1_103_515_245).wrapping_add(12_345) % 1_000_000;
        run(app, &mut c);
    }
    outcome(ui, c.note.as_ref());
    crate::panels::set_pstate(&ctx, "cutting-puzzle", c);
}

/// The Sketch Fill panel.
pub fn show(app: &mut VectorcraftApp, ui: &mut Ui) {
    if super::has_document(app, ui) {
        sketch_rows(app, ui);
    }
}

/// The Rhinestones panel.
pub fn show_rhinestones(app: &mut VectorcraftApp, ui: &mut Ui) {
    if super::has_document(app, ui) {
        stone_rows(app, ui);
    }
}

/// The Puzzle panel.
pub fn show_puzzle(app: &mut VectorcraftApp, ui: &mut Ui) {
    if super::has_document(app, ui) {
        puzzle_rows(app, ui);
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

    /// C13.3: the Sketch Fill section; its button adds lines to the selection.
    #[test]
    fn the_panel_adds_a_sketch_fill() {
        let which = Rc::new(Cell::new(show as Show));
        let mut p = panel(app(Some((300, 300))), &which);
        assert!(has(&p, "Add Sketch Fill") && has(&p, "Cross-Hatch"), "{:?}", p.texts());
        // C14.5: the pattern; rings have no angle.
        assert!(has(&p, "Lines"), "{:?} {:?}", p.texts(), p.values());
        let mut c: SketchChoice = crate::panels::pstate(p.ctx(), "cutting-sketch");
        c.pattern = Pattern::Concentric;
        crate::panels::set_pstate(p.ctx(), "cutting-sketch", c);
        redraw(&mut p);
        assert!(has(&p, "Concentric") && !has(&p, "Cross-Hatch"), "{:?} {:?}", p.texts(), p.values());
        run(&mut p, "shape.rectangle", json!({"x": 10, "y": 10, "width": 100, "height": 100}));
        assert!(run(&mut p, "cutting.sketchFill", json!({}))["lines"].as_u64().unwrap() > 5);
    }

    /// C13.4: the Rhinestones section; its command makes holes round the selection.
    #[test]
    fn the_panel_adds_a_rhinestone_template() {
        let which = Rc::new(Cell::new(show_rhinestones as Show));
        let mut p = panel(app(Some((300, 300))), &which);
        assert!(has(&p, "Add Template") && has(&p, "Fill Inside"), "{:?}", p.texts());
        // C14.5: the stone's size, the hole a little larger.
        assert!(has(&p, "SS10 (2.8 mm)") && has(&p, "Outline Only"), "{:?} {:?}", p.texts(), p.values());
        run(&mut p, "shape.rectangle", json!({"x": 10, "y": 10, "width": 100, "height": 100}));
        assert!(run(&mut p, "cutting.rhinestones", json!({}))["stones"].as_u64().unwrap() > 20);
    }

    /// C13.5: the Puzzle section; with nothing selected it goes over the artboard, and with the
    /// puzzle selected it is made again in place.
    #[test]
    fn the_panel_adds_a_puzzle() {
        let which = Rc::new(Cell::new(show_puzzle as Show));
        let mut p = panel(app(Some((300, 300))), &which);
        for label in ["Add Puzzle over Artboard", "Curvature", "Curve", "Ripple", "Wobble"] {
            assert!(has(&p, label), "{label}: {:?} {:?}", p.texts(), p.values());
        }
        // C18.18: Randomize only once a puzzle is selected.
        assert!(!has(&p, "Randomize Selected Puzzle"), "{:?}", p.texts());
        let r = run(&mut p, "cutting.puzzle", json!({}));
        assert_eq!(r["pieces"], json!(16));
        run(&mut p, "select.set", json!({"ids": [r["id"]]}));
        assert!(super::puzzle_selected(&p.app()));
        assert!(has(&p, "Apply to Selected Puzzle"), "{:?}", p.texts());
    }
}
