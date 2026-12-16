//! Fork: the Pop Up panel (C16.1): the selected design made into a pop-up card
//! (`cutting.popup`): the base's height, the struts' width, the folds' dashes and the card's
//! margin; with a pop-up alone selected, it is made again in place with them.

use craft::ui::contract::{Bind, Props as _, Show as _, ShowContainer as _};
use craft::ui::form::Field;
use craft::ui::text::NumberField;
use egui::Ui;
use serde_json::json;
use vectorcraft_cutting::popup::{BASE_PCT, DASH_MM, MARGIN_MM, Options, STRUT_MM};

use crate::VectorcraftApp;

pub const ID: &str = "cuttingPopUp";

/// What the panel keeps between frames: the settings asked for, and what the last Make said.
#[derive(Clone, Debug, Default)]
struct PopUpChoice {
    opt: Options,
    note: Option<(bool, String)>,
}

/// A number field shown with `unit` and `decimals`, stepped by `step`, kept to `lo`–`hi`.
/// `hint` says what it is, on hover over the field.
fn number_row(
    ui: &mut Ui,
    (label, hint): (&str, &str),
    id: &'static str,
    v: &mut f64,
    (unit, decimals, step): (&'static str, usize, f64),
    (lo, hi): (f64, f64),
) {
    let places = 10f64.powi(decimals.min(6) as i32);
    let shown = (*v * places).round() / places;
    let mut typed = None;
    Field::new(label.to_string()).show(ui, |ui, _| {
        typed = NumberField::new(label.to_string(), Bind::given(Some(shown)))
            .id_salt(("cutting", id))
            .unit(unit)
            .range(lo..=hi)
            .step(step)
            .commit_decimals(decimals)
            .tooltip(hint.to_string())
            .show(ui)
            .events
            .committed()
            .copied()
            .flatten();
    });
    if let Some(n) = typed.filter(|n| *n != shown) {
        *v = n.clamp(lo, hi);
    }
}

/// Whether the selection is one pop-up, which Make makes again in place.
fn popup_selected(app: &VectorcraftApp) -> bool {
    app.session.active().is_some_and(|st| {
        let mut ids = st.selection.objects.iter();
        match (ids.next(), ids.next()) {
            (Some(id), None) => st.doc.node(*id).is_some_and(|n| {
                n.extras().attrs.as_deref().is_some_and(|a| a.foreign.iter().any(|f| f.ns == vectorcraft_cutting::ops::NS && f.name == "popup"))
            }),
            _ => false,
        }
    })
}

fn popup_rows(app: &mut VectorcraftApp, ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    let mut c: PopUpChoice = crate::panels::pstate(&ctx, "cutting-popup");
    super::intro(ui, tl!("Makes the selected design into a card that folds in half, the design standing up when the card is opened."));
    let base = tl!("A bar under the design, as a share of its height, so every part stands on one straight fold.");
    number_row(ui, (tl!("Base Width"), base), "popup-base", &mut c.opt.base_pct, ("%", 1, 1.0), BASE_PCT);
    let strut = tl!("The narrow strips from the top of each part to a fold on the back of the card, holding it upright.");
    number_row(ui, (tl!("Strut Width"), strut), "popup-strut", &mut c.opt.strut_mm, ("mm", 2, 0.5), STRUT_MM);
    let dash = tl!("The folds are cut as dashes this long, with gaps as long, so the card bends along them.");
    number_row(ui, (tl!("Dash Pitch"), dash), "popup-dash", &mut c.opt.dash_mm, ("mm", 2, 0.25), DASH_MM);
    let margin = tl!("How much larger than the pop-up the card is on each side.");
    number_row(ui, (tl!("Margin"), margin), "popup-margin", &mut c.opt.margin_mm, ("mm", 1, 1.0), MARGIN_MM);
    let one = popup_selected(app);
    let selected = app.session.active().is_some_and(|st| !st.selection.is_empty());
    let label = if one { tl!("Apply to Selected Pop Up") } else { tl!("Make Pop Up") };
    let hint = tl!("A card that folds in half, the design standing up when it is opened at a right angle; the design is left to be printed.");
    if super::button(ui, label, selected, Some(hint)) {
        let o = c.opt;
        let p = json!({ "baseWidthPct": o.base_pct, "strutWidthMm": o.strut_mm, "dashPitchMm": o.dash_mm, "marginMm": o.margin_mm });
        c.note = Some(match app.run("cutting.popup", p) {
            Ok(r) => {
                let said = format!("{} {} · {} {}", r["layers"], tl!("layers"), r["struts"], tl!("struts"));
                // C16.3: why it won't cut as it is.
                match r["warnings"].as_array().and_then(|w| w.first()).and_then(|w| w.as_str()) {
                    Some(w) => (true, format!("{said}. {w}")),
                    None => (false, said),
                }
            }
            Err(e) => (true, e),
        });
    }
    super::select_hint(ui, selected, "Select the design to pop up.");
    super::outcome(ui, c.note.as_ref());
    crate::panels::set_pstate(&ctx, "cutting-popup", c);
}

/// The Pop Up panel.
pub fn show(app: &mut VectorcraftApp, ui: &mut Ui) {
    if super::has_document(app, ui) {
        popup_rows(app, ui);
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

    /// C16.1: the settings, Make Pop Up once something is selected, Apply with a pop-up selected.
    #[test]
    fn the_panel_makes_a_pop_up() {
        let which = Rc::new(Cell::new(show as Show));
        let mut p = panel(app(None), &which);
        assert!(has(&p, "Open a document to cut it."), "{:?}", p.texts());
        run(&mut p, "file.new", json!({"width": 400, "height": 400}));
        for label in ["Base Width", "Strut Width", "Dash Pitch", "Margin", "Make Pop Up", "Select the design to pop up."] {
            assert!(has(&p, label), "{label}: {:?}", p.texts());
        }
        run(&mut p, "shape.rectangle", json!({"x": 100, "y": 100, "width": 100, "height": 80}));
        assert!(!has(&p, "Select the design to pop up."));
        let r = run(&mut p, "cutting.popup", json!({}));
        run(&mut p, "select.set", json!({"ids": [r["id"]]}));
        assert!(popup_selected(&p.app()));
        assert!(has(&p, "Apply to Selected Pop Up"), "{:?}", p.texts());
    }
}
