//! Fork: the Print & Cut panel (C12.2, taken out of Cutting Mat): the switch, the registration
//! marks' length, thickness and inset (each edge's own behind a fold, C12.1), and the marks layer
//! added, replaced or removed.

use craft::ui::contract::ShowContainer as _;
use egui::Ui;
use serde_json::{Value, json};

use super::{mm_row, set};
use crate::VectorcraftApp;
use crate::panels::section;

pub const ID: &str = "cuttingPrint";

/// Print & Cut (C6.1): the switch, how far in the registration marks go, and the marks layer
/// added, replaced or removed.
fn print_and_cut_rows(app: &mut VectorcraftApp, ui: &mut Ui, info: &Value) {
    let s = &info["settings"];
    let on = s["printAndCut"].as_bool() == Some(true);
    super::intro(ui, tl!("Print the artboard with registration marks; the machine finds the marks, then cuts round the print."));
    if super::check_named(ui, tl!("Print & Cut"), on, true, None) {
        set(app, json!({ "printAndCut": !on }));
    }
    if !on {
        return;
    }
    section(tl!("Registration Marks")).show(ui, |ui, _| {
        mark_rows(app, ui, s);
        let has_marks = app.session.active().is_some_and(|st| vectorcraft_cutting::marks::marks_layer(&st.doc).is_some());
        super::wrapped(ui, |ui| {
            let label = if has_marks { tl!("Update Marks") } else { tl!("Add Marks") };
            if super::button(ui, label, true, None) {
                let _ = app.run("cutting.marks.add", json!({}));
            }
            if has_marks && super::button(ui, tl!("Remove Marks"), true, None) {
                let _ = app.run("cutting.marks.remove", json!({}));
            }
        });
        let note = if has_marks {
            tl!("Print the artboard, then put the sheet on the mat with the square mark at the top left.")
        } else {
            tl!("Add the marks, then print the artboard with them.")
        };
        super::note(ui, note);
    });
}

/// The registration marks (C12.1): the arms' length, the line width and the inset, one for all
/// edges or, behind Each Edge, each its own; Restore Defaults puts the usual marks back.
fn mark_rows(app: &mut VectorcraftApp, ui: &mut Ui, s: &Value) {
    use vectorcraft_cutjob::marks::{DEFAULT_INSET_MM, DEFAULT_LENGTH_MM, DEFAULT_LINE_MM, INSET_MM, LENGTH_MM, LINE_MM};
    let num = |key: &str, default: f64| s[key].as_f64().unwrap_or(default);
    let length = num("markLengthMm", DEFAULT_LENGTH_MM);
    if let Some(v) = mm_row(ui, tl!("Mark length"), "mark-length", length, LENGTH_MM.0) {
        set(app, json!({ "markLengthMm": v.clamp(LENGTH_MM.0, LENGTH_MM.1) }));
    }
    let line = num("markLineMm", DEFAULT_LINE_MM);
    if let Some(v) = mm_row(ui, tl!("Thickness"), "mark-line", line, LINE_MM.0) {
        set(app, json!({ "markLineMm": v.clamp(LINE_MM.0, LINE_MM.1) }));
    }
    let inset = num("markInsetMm", DEFAULT_INSET_MM);
    let each: Option<Vec<f64>> = s["markInsetsMm"].as_array().map(|a| a.iter().map(|v| v.as_f64().unwrap_or(inset)).collect());
    if each.is_none()
        && let Some(v) = mm_row(ui, tl!("Inset"), "mark-inset", inset, INSET_MM.0)
    {
        set(app, json!({ "markInsetMm": v.clamp(INSET_MM.0, INSET_MM.1) }));
    }
    super::fold(ui, "cutting-mark-edges", tl!("Each Edge"), |ui| {
        let sides = each.clone().unwrap_or_else(|| vec![inset; 4]);
        let names = [tl!("Left"), tl!("Top"), tl!("Right"), tl!("Bottom")];
        let ids = ["mark-inset-left", "mark-inset-top", "mark-inset-right", "mark-inset-bottom"];
        for (k, (name, id)) in names.iter().zip(ids).enumerate() {
            let v = sides.get(k).copied().unwrap_or(inset);
            if let Some(v) = mm_row(ui, name, id, v, INSET_MM.0) {
                let mut new = sides.clone();
                if let Some(slot) = new.get_mut(k) {
                    *slot = v.clamp(INSET_MM.0, INSET_MM.1);
                }
                set(app, json!({ "markInsetsMm": new }));
            }
        }
        if each.is_some() && super::button(ui, tl!("Same on Every Edge"), true, None) {
            set(app, json!({ "markInsetsMm": null }));
        }
    });
    if super::button(ui, tl!("Restore Defaults"), true, Some(tl!("The usual marks: 20 mm long, 0.5 mm thick, 15.88 mm in from each edge."))) {
        set(app, json!({ "markLengthMm": DEFAULT_LENGTH_MM, "markLineMm": DEFAULT_LINE_MM, "markInsetMm": DEFAULT_INSET_MM, "markInsetsMm": null }));
    }
}

/// Print bleed (C12.3): how far, and the bleed layer added, made again or removed; what the last
/// Add said.
fn bleed_rows(app: &mut VectorcraftApp, ui: &mut Ui, s: &Value) {
    let (lo, hi) = vectorcraft_cutjob::CuttingSettings::BLEED_MM;
    let radius = s["bleedMm"].as_f64().unwrap_or(vectorcraft_cutjob::CuttingSettings::DEFAULT_BLEED_MM);
    if let Some(v) = mm_row(ui, tl!("Bleed"), "bleed", radius, lo) {
        set(app, json!({ "bleedMm": v.clamp(lo, hi) }));
    }
    let ctx = ui.ctx().clone();
    let mut note: Option<(bool, String)> = crate::panels::pstate(&ctx, "cutting-bleed");
    let has = app.session.active().is_some_and(|st| vectorcraft_cutting::bleed::bleed_layer(&st.doc).is_some());
    super::wrapped(ui, |ui| {
        let label = if has { tl!("Update Bleed") } else { tl!("Add Bleed") };
        let hover = tl!(
            "Spreads each printed object's outer colour past its edge on a layer at the bottom, so a cut a little off the print still lands in colour."
        );
        if super::button(ui, label, true, Some(hover)) {
            note = Some(match app.run("cutting.bleed.add", json!({})) {
                Ok(r) => (false, format!("{} {}", r["objects"], tl!("objects bleed"))),
                Err(e) => (true, e),
            });
        }
        if has && super::button(ui, tl!("Remove Bleed"), true, None) {
            let _ = app.run("cutting.bleed.remove", json!({}));
            note = None;
        }
    });
    super::outcome(ui, note.as_ref());
    crate::panels::set_pstate(&ctx, "cutting-bleed", note);
}

pub fn show(app: &mut VectorcraftApp, ui: &mut Ui) {
    if !super::has_document(app, ui) {
        return;
    }
    let Ok(info) = app.session.execute("cutting.settings.get", &json!({})) else { return };
    print_and_cut_rows(app, ui, &info);
    if info["settings"]["printAndCut"].as_bool() == Some(true) {
        section(tl!("Print Bleed")).show(ui, |ui, _| bleed_rows(app, ui, &info["settings"]));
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

    /// C6.1: Print & Cut on, the panel adds the marks and then offers to update or remove them.
    #[test]
    fn print_and_cut_adds_the_marks() {
        let which = Rc::new(Cell::new(show as Show));
        let mut p = panel(app(Some((612, 792))), &which);
        assert!(has(&p, "Print & Cut"), "{:?}", p.texts());
        run(&mut p, "cutting.settings.set", json!({"printAndCut": true}));
        assert!(has(&p, "Add Marks"), "{:?}", p.texts());
        run(&mut p, "cutting.marks.add", json!({}));
        assert!(has(&p, "Update Marks") && has(&p, "Remove Marks"), "{:?}", p.texts());
    }

    /// C12.1: the marks' length, thickness and inset; each edge's own behind a fold, and the
    /// defaults back in one click.
    #[test]
    fn the_marks_can_be_set() {
        let which = Rc::new(Cell::new(show as Show));
        let mut p = panel(app(Some((612, 792))), &which);
        run(&mut p, "cutting.settings.set", json!({"printAndCut": true}));
        for label in ["Mark length", "Thickness", "Inset", "Each Edge", "Restore Defaults"] {
            assert!(has(&p, label), "{label}: {:?}", p.texts());
        }
        assert!(!has(&p, "Left"), "folded");
        run(&mut p, "cutting.settings.set", json!({"markInsetsMm": [10, 20, 30, 40]}));
        assert!(!has(&p, "Inset"), "each edge's own: {:?}", p.texts());
    }

    /// C12.3: Print Bleed shows with Print & Cut on, and offers Update and Remove once added.
    #[test]
    fn the_panel_adds_a_bleed() {
        let which = Rc::new(Cell::new(show as Show));
        let mut p = panel(app(Some((612, 792))), &which);
        assert!(!has(&p, "Add Bleed"), "Print & Cut off");
        run(&mut p, "cutting.settings.set", json!({"printAndCut": true}));
        assert!(has(&p, "Print Bleed") && has(&p, "Add Bleed"), "{:?}", p.texts());
        run(&mut p, "shape.rectangle", json!({"x": 200, "y": 300, "width": 100, "height": 100}));
        run(&mut p, "cutting.bleed.add", json!({}));
        assert!(has(&p, "Update Bleed") && has(&p, "Remove Bleed"), "{:?}", p.texts());
    }
}
