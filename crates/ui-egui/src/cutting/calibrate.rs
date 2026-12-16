//! Fork: the Send window's Calibrate (C18.23), under the test cut, closed at first: choose a
//! setting, cut a row of test cuts a step apart in it (from the test's corner, the first marked by
//! a short line), then pick the best one: its value goes into the cut settings, and into the
//! material when it is one of the user's.

use craft::theme::variant::Tone;
use craft::ui::contract::ShowContainer as _;
use craft::ui::form::Field;
use egui::Ui;
use serde_json::{Value, json};

use crate::VectorcraftApp;
use crate::panels::cutting::{button, choice, fold, note, pick, toned, wrapped};

/// The settings a row can vary, as `cutting.calibrate` names them, and as the panel shows them.
const SETTINGS: [(&str, &str); 5] =
    [("force", "Force"), ("speed", "Speed"), ("depth", "Blade Depth"), ("overcut", "Overcut"), ("corners", "Corners")];

/// What the section keeps between frames.
#[derive(Clone, Debug, Default)]
struct State {
    setting: usize,
    /// The best cell's number, from 1; 0: none picked yet.
    best: usize,
    note: Option<(bool, String)>,
}

/// The rows: `corner` is the test cut's, `device` the machine chosen, `can` whether one can be
/// sent to now.
pub(crate) fn rows(app: &mut VectorcraftApp, ui: &mut Ui, corner: &str, device: Option<String>, can: bool) {
    fold(ui, "cutting-calibrate", tl!("Calibrate"), |ui| {
        let ctx = ui.ctx().clone();
        let mut st: State = crate::panels::pstate(&ctx, "cutting-calibrate-state");
        open_rows(app, ui, &mut st, corner, device.clone(), can);
        crate::panels::set_pstate(&ctx, "cutting-calibrate-state", st);
    });
}

/// The section's rows while it is open.
fn open_rows(app: &mut VectorcraftApp, ui: &mut Ui, st: &mut State, corner: &str, device: Option<String>, can: bool) {
    note(
        ui,
        tl!("Cut a row of test cuts, each a step apart in one setting, then pick the one that came out best. The row starts at the short line."),
    );
    let names: Vec<&str> = SETTINGS.iter().map(|(_, n)| *n).collect();
    let shown = st.setting.min(SETTINGS.len().saturating_sub(1));
    if let Some(i) = choice(ui, tl!("Setting"), ("calibrate", "setting"), Some(shown), &names) {
        st.setting = i;
        st.best = 0;
        st.note = None;
    }
    let Some((id, name)) = SETTINGS.get(st.setting.min(SETTINGS.len().saturating_sub(1))).copied() else { return };
    let cells: Vec<Value> = match app.session.execute("cutting.calibrate.cells", &json!({ "setting": id })) {
        Ok(r) => r["cells"].as_array().cloned().unwrap_or_default(),
        Err(e) => {
            toned(ui, Tone::Warn, &e.to_string());
            vec![]
        }
    };
    if cells.is_empty() {
        return;
    }
    let row: Vec<String> = cells.iter().map(|c| format!("{}: {}", c["n"], c["label"].as_str().unwrap_or_default())).collect();
    note(ui, &row.join(" · "));
    let mut p = json!({ "setting": id, "corner": corner });
    if let Some(d) = &device {
        p["device"] = json!(d);
    }
    let hint = tl!("Cuts the row at the test cut's corner, the rest of each cut as the tool settings have it");
    if button(ui, tl!("Cut Calibration Row"), can, Some(hint)) {
        st.note = Some(match app.run("cutting.calibrate", p) {
            Ok(_) => {
                (false, tl!("Cutting the row: when it's done, pick the cell whose triangle lifted out cleanly with the backing whole.").to_string())
            }
            Err(e) => (true, e),
        });
    }
    let labels: Vec<String> = cells.iter().map(|c| format!("{} ({})", c["n"], c["label"].as_str().unwrap_or_default())).collect();
    let choices: Vec<&str> = labels.iter().map(String::as_str).collect();
    // None picked yet: the list says so (its placeholder), as a mixed choice does.
    let best = st.best.checked_sub(1).filter(|k| *k < choices.len());
    Field::new(tl!("Best")).show(ui, |ui, _| {
        wrapped(ui, |ui| {
            if let Some(i) = pick(ui, tl!("Best"), ("calibrate", "best"), best, &choices) {
                st.best = i + 1;
            }
            let hint = tl!("Puts that cell's value in the tool settings, and in the material if it is one of yours");
            if button(ui, tl!("Use It"), st.best > 0, Some(hint)) {
                st.note = Some(match app.run("cutting.calibrate.choose", json!({ "setting": id, "cell": st.best })) {
                    Ok(r) => {
                        let value = r["label"].as_str().unwrap_or_default();
                        match r["savedTo"].as_str() {
                            Some(m) => (false, format!("{} {value}, {} \u{201C}{m}\u{201D}.", tl!(name), tl!("saved in"))),
                            None => (false, format!("{} {value}. {}", tl!(name), tl!("Save as Material… keeps it."))),
                        }
                    }
                    Err(e) => (true, e),
                });
            }
        });
    });
    if let Some((bad, text)) = &st.note {
        if *bad { toned(ui, Tone::Bad, text) } else { note(ui, text) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::panel_harness::Panel;

    /// Whether the latest frame shows `text`: painted, a control's name, or a control's value.
    fn says(panel: &Panel, text: &str) -> bool {
        panel.shows(text) || panel.shows_value(text) || panel.texts().iter().any(|(t, _)| t == text)
    }

    /// C18.23: closed at first; open, the setting's row of values, the button to cut it and the
    /// choice of the best cell.
    #[test]
    fn the_row_is_offered_and_its_best_cell_chosen() {
        let mut app = VectorcraftApp::new(vectorcraft_engine::Session::new(), Default::default());
        app.run("file.new", json!({"width": 200, "height": 200})).unwrap();
        let mut panel = Panel::showing(app, |app, ui| rows(app, ui, "topLeft", None, false));
        panel.room(egui::vec2(400.0, 1200.0));
        panel.frame();
        assert!(says(&panel, "Calibrate") && !says(&panel, "Cut Calibration Row"), "{:?}", panel.texts());
        crate::panels::set_pstate(panel.ctx(), "cutting-calibrate", true);
        crate::panels::set_pstate(panel.ctx(), "cutting-calibrate-state", State { setting: 3, best: 2, note: None });
        panel.frame();
        panel.frame();
        for t in ["Overcut", "Cut Calibration Row", "1: 0 mm · 2: 0.25 mm · 3: 0.5 mm · 4: 0.75 mm · 5: 1 mm", "2 (0.25 mm)", "Use It"] {
            assert!(says(&panel, t), "{t}: {:?} {:?}", panel.texts(), panel.values());
        }
        // No cutter to send to: the row can't be cut; a best cell is picked, so it can be used.
        assert!(!panel.enabled("Cut Calibration Row") && panel.enabled("Use It"));
    }
}
