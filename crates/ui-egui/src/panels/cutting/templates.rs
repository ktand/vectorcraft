//! Fork: the Templates panel (C15.1): a template made to size (`cutting.template`): which one,
//! its sizes (inside sizes unless Outside Sizes is on), a flat picture of its net, and Add; with a
//! template alone selected, Apply makes it again in place with the panel's values.

use craft::theme::variant::Tone;
use craft::ui::choice::Segmented;
use craft::ui::contract::{Bind, Entry, Props as _, Show as _, ShowContainer as _};
use craft::ui::display::Divider;
use craft::ui::form::Field;
use craft::ui::pickers::Select;
use craft::ui::runtime::env::Env;
use craft::ui::style::StyleCx;
use egui::{Color32, Pos2, Stroke, Ui, Vec2};
use serde_json::{Map, Value, json};
use vectorcraft_cutting::template::{self, KINDS, Kind, Net, Unit};

use super::{Num, button, check_hint, check_named, note, number_row, outcome, toned};
use crate::VectorcraftApp;
use crate::file_asks::Owner;
use crate::panels::section;

pub const ID: &str = "cuttingTemplates";

/// What the panel keeps between frames: the template chosen, the values asked for, and what the
/// last Add said.
#[derive(Clone, Debug, Default)]
struct TemplateChoice {
    kind: Option<&'static str>,
    values: Vec<(&'static str, f64)>,
    outside: bool,
    /// The folds perforated instead of scored.
    perforate: bool,
    /// Sized to the selected art (C15.7).
    fit: bool,
    /// Papercraft: the model's longest side, mm (0: not set yet, 150).
    craft_mm: f64,
    note: Option<(bool, String)>,
}

impl TemplateChoice {
    fn kind(&self) -> Option<&'static Kind> {
        self.kind.and_then(template::kind).or_else(|| KINDS.first())
    }

    fn value(&self, k: &Kind, key: &str) -> f64 {
        let default = k.params.iter().find(|p| p.key == key).map_or(0.0, |p| p.default);
        self.values.iter().find(|(v, _)| *v == key).map_or(default, |(_, v)| *v)
    }

    fn set(&mut self, key: &'static str, v: f64) {
        match self.values.iter_mut().find(|(k, _)| *k == key) {
            Some(slot) => slot.1 = v,
            None => self.values.push((key, v)),
        }
    }
}

/// Whether the selection is one template, which Apply makes again in place.
fn template_selected(app: &VectorcraftApp) -> bool {
    app.session.active().is_some_and(|st| {
        let mut ids = st.selection.objects.iter();
        match (ids.next(), ids.next()) {
            (Some(id), None) => st.doc.node(*id).is_some_and(|n| {
                n.extras().attrs.as_deref().is_some_and(|a| a.foreign.iter().any(|f| f.ns == vectorcraft_cutting::ops::NS && f.name == "template"))
            }),
            _ => false,
        }
    })
}

/// The picture's height and its greatest width, points.
const PICTURE: Vec2 = Vec2::new(260.0, 110.0);

/// The net drawn flat, fitted into `size`: the outline, the folds dashed, the glue shaded.
fn picture(ui: &mut Ui, net: &Net, size: Vec2) {
    let env = Env::of(ui);
    let cx = StyleCx::of_env(ui.ctx(), &env);
    let colors = &env.tokens.color;
    let (outline, fold) = (cx.color(colors.text.normal).egui(), cx.color(colors.overlay.line).egui());
    let glue = cx.color(colors.text.faint).egui().gamma_multiply(0.35);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let (w, h) = net.size();
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    let pad = 6.0;
    let scale = ((f64::from(rect.width() - 2.0 * pad) / w).min(f64::from(rect.height() - 2.0 * pad) / h)) as f32;
    let origin = rect.center() - Vec2::new(w as f32 * scale, h as f32 * scale) / 2.0;
    let at = |p: craft_geom::Point| Pos2::new(origin.x + p.x as f32 * scale, origin.y + p.y as f32 * scale);
    // Each subpath's curves as points (8 to a segment), the closing segment included.
    let points = |sp: &craft_geom::SubPath| -> Vec<Pos2> {
        use craft_geom::ParamCurve;
        let mut pts: Vec<Pos2> = sp.anchors.first().map(|a| at(a.p)).into_iter().collect();
        for i in 0..sp.segment_count() {
            let c = sp.segment(i);
            pts.extend((1..=8).map(|k| at(c.eval(f64::from(k) / 8.0))));
        }
        pts
    };
    let painter = ui.painter_at(rect);
    for s in &net.glue.subpaths {
        let pts: Vec<Pos2> = s.anchors.iter().map(|a| at(a.p)).collect();
        painter.add(egui::Shape::convex_polygon(pts, glue, Stroke::NONE));
    }
    // C15.5: the art printed on it (an animal's face), under the cut.
    for a in &net.art {
        let [r, g, b] = [(a.color >> 16) as u8, (a.color >> 8) as u8, a.color as u8];
        let color = Color32::from_rgb(r, g, b);
        for s in &a.path.subpaths {
            match a.stroke_mm {
                Some(w) => painter.add(egui::Shape::line(points(s), Stroke::new((w as f32 * scale).max(0.5), color))),
                None => painter.add(egui::Shape::convex_polygon(points(s), color, Stroke::NONE)),
            };
        }
    }
    for s in &net.cut.subpaths {
        painter.add(egui::Shape::line(points(s), Stroke::new(1.0, outline)));
    }
    for s in &net.folds.subpaths {
        painter.extend(egui::Shape::dashed_line(&points(s), Stroke::new(1.0, fold), 3.0, 2.0));
    }
}

fn template_rows(app: &mut VectorcraftApp, ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    let mut c: TemplateChoice = crate::panels::pstate(&ctx, "cutting-templates");
    let Some(kind) = c.kind() else { return };
    super::intro(ui, tl!("Boxes, cards and other nets made to the size you give, ready to cut and fold."));
    // Under their families' headings.
    let mut entries: Vec<Entry<&'static str>> = Vec::new();
    let mut family = "";
    for k in KINDS {
        if k.family != family {
            family = k.family;
            entries.push(Entry::heading(tl!(family)));
        }
        entries.push(Entry::new(k.id, tl!(k.name)));
    }
    Field::new(tl!("Template")).show(ui, |ui, _| {
        let picked = Select::new(tl!("Template"), Bind::given(kind.id), &entries).id_salt(("cutting", "template-kind")).show(ui);
        if let Some(id) = picked.events.committed().copied() {
            c.kind = Some(id);
        }
    });
    let Some(kind) = c.kind() else { return };
    // The net first, under the choice of template, so it shows without scrolling; the sizes below
    // it change it on the next frame.
    let values = kind.values(&|k| Some(c.value(kind, k)), None, c.outside);
    match values.and_then(|v| kind.make(&v)) {
        Ok(net) => {
            let (w, h) = net.size();
            picture(ui, &net, Vec2::new(ui.available_width().min(PICTURE.x), PICTURE.y));
            note(ui, &format!("{} {w:.0} × {h:.0} mm", tl!("Flat size:")));
        }
        Err(e) => toned(ui, Tone::Warn, &e),
    }
    for p in kind.params {
        if p.unit == Unit::Toggle {
            let on = c.value(kind, p.key) > 0.5;
            if check_named(ui, tl!(p.label), on, true, Some(tl!(p.help))) {
                c.set(p.key, if on { 0.0 } else { 1.0 });
            }
            continue;
        }
        let (unit, decimals, step) = match p.unit {
            Unit::Mm => ("mm", if p.max <= 10.0 { 2 } else { 1 }, if p.max <= 10.0 { 0.1 } else { 1.0 }),
            Unit::Deg => ("°", 0, 1.0),
            Unit::Count | Unit::Toggle => ("", 0, 1.0),
        };
        let num = Num { range: p.min..=p.max, step, decimals, unit };
        if let Some(n) = number_row(ui, tl!(p.label), ("template", p.key), c.value(kind, p.key), &num) {
            c.set(p.key, n.clamp(p.min, p.max));
        }
    }
    if kind.sized
        && check_hint(
            ui,
            "Outside Sizes",
            c.outside,
            "Off: the sizes are what goes inside; on: the finished size, the material's thickness taken off.",
        )
    {
        c.outside = !c.outside;
    }
    let folds = [Entry::new(false, tl!("Score")), Entry::new(true, tl!("Perforate"))];
    Field::new(tl!("Folds")).show(ui, |ui, _| {
        if let Some(perforate) = Segmented::new(tl!("Folds"), Bind::given(c.perforate), &folds).show(ui).events.committed().copied() {
            c.perforate = perforate;
        }
    });
    let mut params: Map<String, Value> = kind.params.iter().map(|p| (p.key.to_string(), json!(c.value(kind, p.key)))).collect();
    let has_art = app.session.active().is_some_and(|st| !st.selection.is_empty()) && !template_selected(app);
    if kind.fit.is_some() {
        let hint = if has_art {
            tl!("Its face as large as the selected art, with a 2 mm margin, and placed under it, ready to print and cut.")
        } else {
            tl!("Select the art to size it to.")
        };
        if check_named(ui, tl!("Size to Selected Art"), c.fit, has_art, Some(hint)) {
            c.fit = !c.fit;
        }
    }
    let fit = c.fit && has_art && kind.fit.is_some();
    let one = template_selected(app);
    let label = if one { tl!("Apply to Selected Template") } else { tl!("Add Template") };
    let hint = tl!("The net as one group: its outline set to Cut, its folds to Score or Perforate, its glue areas marked.");
    if button(ui, label, true, Some(hint)) {
        params.insert("kind".to_string(), json!(kind.id));
        params.insert("outside".to_string(), json!(c.outside && kind.sized));
        if fit {
            params.insert("fit".to_string(), json!(true));
        }
        params.insert("folds".to_string(), json!(if c.perforate { "perforate" } else { "score" }));
        c.note = Some(match app.run("cutting.template", Value::Object(params)) {
            Ok(r) => {
                let said = format!("{:.0} × {:.0} mm", r["widthMm"].as_f64().unwrap_or(0.0), r["heightMm"].as_f64().unwrap_or(0.0));
                match r["warnings"].as_array().and_then(|w| w.first()).and_then(|w| w.as_str()) {
                    Some(w) => (true, format!("{said}. {w}")),
                    None => (false, said),
                }
            }
            Err(e) => (true, e),
        });
    }
    outcome(ui, c.note.as_ref());
    papercraft_rows(app, ui, &mut c);
    crate::panels::set_pstate(&ctx, "cutting-templates", c);
}

/// Papercraft from a 3D model (C15.6): the size, and the button that picks the model.
fn papercraft_rows(app: &mut VectorcraftApp, ui: &mut Ui, c: &mut TemplateChoice) {
    // C18.18: a heading of its own, as it isn't one of the templates above.
    Divider::horizontal().show(ui);
    section(tl!("Papercraft")).show(ui, |ui, _| {
        note(ui, tl!("Unfold a 3D model (.obj or .stl) into numbered pieces to cut, fold and glue."));
        if c.craft_mm <= 0.0 {
            c.craft_mm = 150.0;
        }
        let num = Num::whole(20.0..=2000.0).step(10.0).unit("mm");
        if let Some(n) = number_row(ui, tl!("Model Size"), "papercraft-size", c.craft_mm, &num) {
            c.craft_mm = n.clamp(20.0, 2000.0);
        }
        // The web opens a dropped or picked file as a document; a path is read on the desktop only.
        let can = super::can_pick(app);
        let hint = if can {
            tl!("Unfolds an .obj or .stl model into pieces to cut, fold and glue: its longest side the Model Size, each cut edge numbered on both sides.")
        } else {
            tl!("Papercraft reads a model from a file on the desktop app.")
        };
        if button(ui, tl!("Papercraft from 3D Model…"), can, Some(hint)) {
            let size = c.craft_mm;
            // The model goes into the document the button was pressed in.
            super::pick_path(app, "cutting-papercraft", (tl!("3D models"), &["obj", "stl"]), Owner::Document, move |app, path| {
                match papercraft(app, path, size) {
                    Ok(said) => app.status(said),
                    Err(e) => app.status(e),
                }
            });
        }
    });
}

/// The picked model at `path` unfolded (`cutting.papercraft`) → what to say.
fn papercraft(app: &mut VectorcraftApp, path: &str, size: f64) -> Result<String, String> {
    let r = app.run("cutting.papercraft", json!({ "path": path, "sizeMm": size }))?;
    let mut said =
        format!("{} {} · {:.0} × {:.0} mm", r["pieces"], tl!("pieces"), r["widthMm"].as_f64().unwrap_or(0.0), r["heightMm"].as_f64().unwrap_or(0.0));
    if let Some(w) = r["warnings"].as_array().and_then(|w| w.first()).and_then(Value::as_str) {
        said = format!("{said}. {w}");
    }
    Ok(said)
}

/// The Templates panel.
pub fn show(app: &mut VectorcraftApp, ui: &mut Ui) {
    if super::has_document(app, ui) {
        template_rows(app, ui);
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

    /// C15.1: the template, its sizes and its net's size; Add, then Apply with a template selected.
    #[test]
    fn the_panel_adds_a_template() {
        let which = Rc::new(Cell::new(show as Show));
        let mut p = panel(app(None), &which);
        assert!(has(&p, "Open a document to cut it."), "{:?}", p.texts());
        run(&mut p, "file.new", json!({"width": 800, "height": 800}));
        for label in [
            "Template",
            "Tuck End Box",
            "Length",
            "Width",
            "Height",
            "Thickness",
            "Outside Sizes",
            "Folds",
            "Score",
            "Perforate",
            "Size to Selected Art",
            "Add Template",
            "Model Size",
            "Papercraft from 3D Model…",
        ] {
            assert!(has(&p, label), "{label}: {:?} {:?}", p.texts(), p.values());
        }
        // The first template, a card-deck tuck box: 17.84 + 2 × 63.3 + 2 × 22.3 across.
        assert!(has(&p, "Flat size: 189 × 162 mm"), "{:?}", p.texts());
        assert!(!template_selected(&p.app()));
        let r = run(&mut p, "cutting.template", json!({"kind": "tray"}));
        run(&mut p, "select.set", json!({"ids": [r["id"]]}));
        assert!(template_selected(&p.app()));
        assert!(has(&p, "Apply to Selected Template"), "{:?}", p.texts());
    }
}
