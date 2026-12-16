//! Fork: the Cut Settings panel (`docs/cutting/ARCHITECTURE.md`; the id is still `cutting`, so
//! saved workspaces open it): the job in a line with Send to Cutter… (the Send window, C7.1, runs
//! the cut), the selection's operation, the document's default operation and groups, the
//! material and tool settings (cut and score side by side, C9.1), the rarely changed ones behind
//! Advanced (C7.2). Each feature has a panel of its own (C14.9, [`PANELS`]): the mat, tiles and
//! nesting in [`mat`], contour, stencil and weeding in [`lines`], sketch fill, rhinestones and
//! puzzles in [`patterns`], the registration marks in [`print`] (C12.2). It reads the engine's
//! `cutting.*` queries and acts through `app.run`, as every panel does.

use std::ops::RangeInclusive;

use craft::behavior::ColumnWidth;
use craft::theme::variant::Tone;
use craft::ui::buttons::Button;
use craft::ui::choice::Checkbox;
use craft::ui::contract::{Bind, Entry, Props as _, Show as _, ShowContainer as _};
use craft::ui::display::{Shade, Text};
use craft::ui::form::Field;
use craft::ui::layout_components::{Grid, Row, Stack};
use craft::ui::notices::Notice;
use craft::ui::pickers::Select;
use craft::ui::sections::Section;
use craft::ui::style::{TypeRole, Variant};
use craft::ui::text::{NumberField, TextField};
use egui::Ui;
use serde_json::{Value, json};

use vectorcraft_cutter_silhouette as silhouette;

use craft::host::{PickKind, PickRequest};

use crate::VectorcraftApp;
use crate::file_asks::{self, Owner};
use crate::panels::{empty_state, section};

pub mod lines;
pub mod mat;
pub mod patterns;
mod picker;
pub mod popup;
pub mod print;
pub mod projects;
pub mod templates;

pub const ID: &str = "cutting";

/// Every cutting panel (C14.9: one for each feature), in the Cutting workspace's order: Cut
/// Settings, the mat (C14.10: first, as it is set up first), what shapes the cut, then what lays
/// it on the mat.
pub const PANELS: &[&str] = &[
    ID,
    // C18.12: a guided project first: it is where a job can start.
    projects::ID,
    mat::ID,
    lines::ID,
    lines::STENCIL_ID,
    lines::WEEDING_ID,
    lines::VINYL_ID,
    patterns::ID,
    patterns::RHINESTONES_ID,
    patterns::PUZZLE_ID,
    popup::ID,
    templates::ID,
    mat::TILES_ID,
    mat::NESTING_ID,
    print::ID,
];

/// What tells one control of a panel from another: hashed into its id.
pub(crate) trait Key: std::hash::Hash + std::fmt::Debug + Copy {}
impl<T: std::hash::Hash + std::fmt::Debug + Copy> Key for T {}

/// Whether a file can be asked for. Not on the web: the cutting commands read the file at a path.
pub(crate) fn can_pick(app: &VectorcraftApp) -> bool {
    !crate::io::is_web(app) && file_asks::can(app, PickKind::Open)
}

/// Asks for a file to open (`purpose` names the request, `filter` the files it lists) and runs
/// `then` with its path once one is picked; a cancelled request runs nothing.
pub(crate) fn pick_path(
    app: &mut VectorcraftApp,
    purpose: &'static str,
    filter: (&str, &[&str]),
    owner: Owner,
    then: impl FnOnce(&mut VectorcraftApp, &str) + 'static,
) {
    let request = PickRequest::open(purpose).filter(filter.0, filter.1);
    let _ = file_asks::ask(app, request, owner, move |app, picked| {
        let path = picked.first_path().ok_or("cancelled")?;
        then(app, &path.to_string_lossy());
        Ok(Value::Null)
    });
}

/// Whether there is a document to cut; the panel's empty state when there isn't.
pub(crate) fn has_document(app: &VectorcraftApp, ui: &mut Ui) -> bool {
    let open = app.session.active().is_some();
    if !open {
        no_document(ui);
    }
    open
}

/// The empty state of a cutting panel with no document.
fn no_document(ui: &mut Ui) {
    empty_state(ui, "scissors", tl!("No document"), tl!("Open a document to cut it."));
}

/// A line of muted text: what a panel does, what a setting means, what a step did.
pub(crate) fn note(ui: &mut Ui, text: &str) {
    Text::new(text.to_string()).shade(Shade::Muted).show(ui);
}

/// A line in a tone: a warning, or why a command refused.
pub(crate) fn toned(ui: &mut Ui, tone: Tone, text: &str) {
    Text::new(text.to_string()).tone(tone).show(ui);
}

/// Why a command refused, if it did.
pub(crate) fn refusal(ui: &mut Ui, error: Option<&str>) {
    if let Some(e) = error {
        Notice::new(Tone::Bad, e.to_string()).show(ui);
    }
}

/// What a panel's last step said, if it ran: in the warning tone when it calls for attention
/// (the flag), muted otherwise.
pub(crate) fn outcome(ui: &mut Ui, said: Option<&(bool, String)>) {
    match said {
        Some((true, text)) => toned(ui, Tone::Warn, text),
        Some((false, text)) => note(ui, text),
        None => {}
    }
}

/// A feature panel's first line: what it does, in a sentence.
pub(crate) fn intro(ui: &mut Ui, text: &str) {
    note(ui, text);
}

/// Under a button that needs a selection: what to select, while nothing is.
pub(crate) fn select_hint(ui: &mut Ui, selected: bool, text: &str) {
    if !selected {
        Text::new(tl!(text).to_string()).shade(Shade::Muted).italic().show(ui);
    }
}

/// A check box with its text after it and its meaning on hover; whether it was toggled.
pub(crate) fn check_hint(ui: &mut Ui, label: &str, on: bool, hint: &str) -> bool {
    check(ui, label, on, true, Some(hint))
}

/// A check box named `label` (translated here), with `hint` (translated here) on hover; whether
/// it was toggled.
pub(crate) fn check(ui: &mut Ui, label: &str, on: bool, enabled: bool, hint: Option<&str>) -> bool {
    check_named(ui, tl!(label), on, enabled, hint.map(|h| tl!(h)))
}

/// [`check`] with the label and the hint as they are shown.
pub(crate) fn check_named(ui: &mut Ui, label: &str, on: bool, enabled: bool, hint: Option<&str>) -> bool {
    let mut b = Checkbox::new(Bind::given(on)).label(label.to_string()).enabled(enabled);
    if let Some(hint) = hint {
        b = b.tooltip(hint.to_string());
    }
    b.show(ui).events.landed().is_some_and(|next| *next != on)
}

/// A push button named `label` (as shown); whether it was clicked.
pub(crate) fn button(ui: &mut Ui, label: &str, enabled: bool, hint: Option<&str>) -> bool {
    let mut b = Button::new(label.to_string()).enabled(enabled);
    if let Some(hint) = hint {
        b = b.tooltip(hint.to_string());
    }
    b.show(ui).clicked()
}

/// A panel's main button named `label` (as shown); whether it was clicked.
pub(crate) fn primary(ui: &mut Ui, label: &str, enabled: bool) -> bool {
    Button::new(label.to_string()).variant(Variant::PRIMARY).enabled(enabled).show(ui).clicked()
}

/// A list of choices named `label` showing choice `current` of `options` (each as shown), or
/// Mixed when it is none of them; the choice picked, when it is another.
pub(crate) fn pick(ui: &mut Ui, label: &str, key: impl Key, current: Option<usize>, options: &[&str]) -> Option<usize> {
    let entries: Vec<Entry<usize>> = options.iter().enumerate().map(|(i, o)| Entry::new(i, (*o).to_string())).collect();
    let shown = current.unwrap_or(usize::MAX);
    Select::new(label.to_string(), Bind::given(shown), &entries)
        .id_salt(("cutting", key))
        .placeholder(tl!("Mixed"))
        .show(ui)
        .events
        .committed()
        .copied()
        .filter(|i| *i != shown)
}

/// [`pick`] on a row of its own, `label` beside it; the options are translated here.
pub(crate) fn choice(ui: &mut Ui, label: &str, key: impl Key, current: Option<usize>, options: &[&str]) -> Option<usize> {
    let options: Vec<&str> = options.iter().map(|o| tl!(o)).collect();
    let mut picked = None;
    Field::new(label.to_string()).show(ui, |ui, _| picked = pick(ui, label, key, current, &options));
    picked
}

/// What a number field shows and takes: its range, the step of an arrow press, the decimals a
/// typed value is kept to and the unit after it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Num {
    pub range: RangeInclusive<f64>,
    pub step: f64,
    pub decimals: usize,
    pub unit: &'static str,
}

impl Num {
    /// A whole number in `range`.
    pub(crate) fn whole(range: RangeInclusive<f64>) -> Self {
        Num { range, step: 1.0, decimals: 0, unit: "" }
    }

    /// A length in millimetres in `range`, stepped by whole millimetres and kept to hundredths.
    pub(crate) fn mm(range: RangeInclusive<f64>) -> Self {
        Num { range, step: 1.0, decimals: 2, unit: "mm" }
    }

    pub(crate) fn step(mut self, step: f64) -> Self {
        self.step = step;
        self
    }

    pub(crate) fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = decimals;
        self
    }

    pub(crate) fn unit(mut self, unit: &'static str) -> Self {
        self.unit = unit;
        self
    }
}

/// A number field named `label` (as shown) holding `value`; the value committed, when it is
/// another.
pub(crate) fn number(ui: &mut Ui, label: &str, key: impl Key, value: f64, num: &Num) -> Option<f64> {
    let places = 10f64.powi(num.decimals.min(6) as i32);
    let round = |v: f64| (v * places).round() / places;
    let shown = round(value);
    let mut field = NumberField::new(label.to_string(), Bind::given(Some(shown)))
        .id_salt(("cutting", key))
        .range(num.range.clone())
        .step(num.step)
        .commit_decimals(num.decimals);
    if !num.unit.is_empty() {
        field = field.unit(num.unit);
    }
    field.show(ui).events.committed().copied().flatten().map(round).filter(|v| *v != shown)
}

/// [`number`] on a row of its own, `label` beside it.
pub(crate) fn number_row(ui: &mut Ui, label: &str, key: impl Key, value: f64, num: &Num) -> Option<f64> {
    let mut typed = None;
    Field::new(label.to_string()).show(ui, |ui, _| typed = number(ui, label, key, value, num));
    typed
}

/// A length in millimetres named `label` (as shown), at least `min_mm`: held in mm, not in points
/// as the document's fields are, so a step lands on 2 mm and not on 1.9999 mm.
pub(crate) fn mm_field(ui: &mut Ui, label: &str, id: &'static str, mm: f64, min_mm: f64) -> Option<f64> {
    number(ui, label, id, mm, &Num::mm(min_mm..=vectorcraft_cutjob::MAX_ROLL_MM))
}

/// [`mm_field`] on a row of its own, `label` beside it.
pub(crate) fn mm_row(ui: &mut Ui, label: &str, id: &'static str, mm: f64, min_mm: f64) -> Option<f64> {
    let mut typed = None;
    Field::new(label.to_string()).show(ui, |ui, _| typed = mm_field(ui, label, id, mm, min_mm));
    typed
}

/// A section that opens and closes (closed at first; kept for the session under `key`): its body
/// while it is open.
pub(crate) fn fold(ui: &mut Ui, key: &str, label: &str, mut body: impl FnMut(&mut Ui)) {
    let ctx = ui.ctx().clone();
    let was: bool = super::pstate(&ctx, key);
    let mut open = was;
    Section::new(label.to_string()).id_salt(("cutting-fold", key)).open(Bind::bound(&mut open)).show(ui, |ui, _| body(ui));
    if open != was {
        super::set_pstate(&ctx, key, open);
    }
}

/// The tool tables' columns: the setting's name, then the cut's cell and the score's.
const TABLE: [ColumnWidth; 3] = [ColumnWidth::Content, ColumnWidth::fill(1.0), ColumnWidth::fill(1.0)];

pub(crate) fn set(app: &mut VectorcraftApp, p: Value) {
    // A refusal (a value out of range) leaves the settings as they were; the field shows them.
    let _ = app.run("cutting.settings.set", p);
}

/// A line of strong text: a heading inside a section, a state that needs the user.
pub(crate) fn strong(ui: &mut Ui, text: &str) {
    Text::new(text.to_string()).role(TypeRole::BodyStrong).show(ui);
}

/// Rows set in a level under the row above them, so they read as its own; greyed when not `enabled`.
pub(crate) fn indented(ui: &mut Ui, enabled: bool, mut body: impl FnMut(&mut Ui)) {
    // The framework may run a body more than once in a frame (a sizing pass, then the shown one).
    Stack::new().indent(1).enabled(enabled).show(ui, |ui, _| body(ui));
}

/// Controls side by side, wrapping onto more lines in a narrow panel.
pub(crate) fn wrapped(ui: &mut Ui, mut body: impl FnMut(&mut Ui)) {
    Row::new().wrap(true).show(ui, |ui, _| body(ui));
}

/// What the document cuts by default and how it groups the cut.
fn job_settings_rows(app: &mut VectorcraftApp, ui: &mut Ui, info: &Value) {
    let s = &info["settings"];
    let ops = ["Cut", "Cut Outline", "Score", "Perforate", "No Cut"];
    let op_ids = ["cut", "outline", "score", "perforate", "none"];
    let default = op_ids.iter().position(|o| s["defaultOp"] == *o).unwrap_or(0);
    // The operation of objects that, with their groups and layers, set none.
    if let Some(i) = choice(ui, tl!("Default"), "default", Some(default), &ops) {
        set(app, json!({ "defaultOp": op_ids.get(i).copied().unwrap_or("cut") }));
    }
    let groupings = ["None", "By Layer", "By Line Colour", "By Fill Colour"];
    let grouping_ids = ["none", "layer", "color", "fillColor"];
    let grouping = grouping_ids.iter().position(|g| s["grouping"] == *g).unwrap_or(0);
    // Cut in groups, with a pause before each after the first to change the tool or material.
    if let Some(i) = choice(ui, tl!("Groups"), "grouping", Some(grouping), &groupings) {
        set(app, json!({ "grouping": grouping_ids.get(i).copied().unwrap_or("none") }));
    }
    // C18.1: layered vinyl cut back to what shows of each colour, the overlap under the next.
    if grouping > 0 {
        let on = s["knockout"].as_bool().unwrap_or(false);
        let hint = "Each colour is cut only where it shows, running the Overlap under the colours above it, so stacked vinyl isn't thick.";
        if check_hint(ui, "Knockout", on, hint) {
            set(app, json!({ "knockout": !on }));
        }
        if on {
            indented(ui, true, |ui| {
                let (lo, hi) = vectorcraft_cutjob::CuttingSettings::KNOCKOUT_MM;
                let overlap = s["knockoutOverlapMm"].as_f64().unwrap_or(0.5);
                if let Some(v) = number_row(ui, tl!("Overlap"), "knockout-overlap", overlap, &Num::mm(lo..=hi)) {
                    set(app, json!({ "knockoutOverlapMm": v.clamp(lo, hi) }));
                }
            });
        }
        // C18.10: a cross cut in the same place in every group, to line the layers up by.
        let marks = s["alignMarks"].as_bool().unwrap_or(false);
        let hint = "A small cross cut in the same place on every colour, outside the design: lay each cross over the last and the layers line up.";
        if check_hint(ui, "Align Marks", marks, hint) {
            set(app, json!({ "alignMarks": !marks }));
        }
    }
}

/// A group row's material choices: the document's setup first, then every material.
fn group_choices(app: &mut VectorcraftApp) -> Vec<String> {
    let listed = app.session.execute("cutting.materials", &json!({})).unwrap_or_default();
    let names = listed["materials"].as_array().into_iter().flatten().filter_map(|m| m["name"].as_str().map(str::to_string));
    std::iter::once(tl!("Document's setup").to_string()).chain(names).collect()
}

/// Choice `i` of [`group_choices`] for group `group`: the first goes back to the document's setup,
/// the others copy that material's in.
fn choose_group_material(app: &mut VectorcraftApp, group: &str, choices: &[String], i: usize) -> Result<Value, String> {
    match (i, choices.get(i)) {
        (0, _) => app.run("cutting.group.set", json!({ "group": group, "clear": true })),
        (_, Some(name)) => app.run("cutting.group.set", json!({ "group": group, "material": name })),
        (_, None) => Err("no such material".into()),
    }
}

/// Cut in groups (C7.5): one block for each group, in the order they are cut: its name with
/// whether it is cut and whether the machine pauses before it (C14.3), then the material its
/// setup came from (or the document's setup) and the cut's force and passes, each field named
/// (C18.18). A change sets that group's own setup (`cutting.group.set`); the rest of its setup
/// is in the material. Groups without one are cut with the tool settings in Send to Cutter.
fn group_rows(app: &mut VectorcraftApp, ui: &mut Ui, info: &Value) {
    let Ok(listed) = app.session.execute("cutting.groups", &json!({})) else { return };
    let groups = listed["groups"].as_array().cloned().unwrap_or_default();
    if groups.is_empty() {
        note(ui, tl!("Nothing to cut yet."));
        return;
    }
    let choices = group_choices(app);
    let entries = picker::entries(&app.session.execute("cutting.materials", &json!({})).unwrap_or_default());
    let doc_cut = &info["settings"]["operations"]["cut"];
    let mut error = None;
    let (f_lo, f_hi) = silhouette::FORCE;
    for (i, g) in groups.iter().enumerate() {
        let Some(name) = g["name"].as_str() else { continue };
        let setup = &g["setup"];
        let on = g["on"].as_bool() != Some(false);
        wrapped(ui, |ui| {
            let changed = if setup["changed"] == true { format!(" ({})", tl!("changed")) } else { String::new() };
            let title = format!("{}. {name}{changed}", i + 1);
            if check_named(ui, &title, on, true, Some(tl!("Off: this group isn't cut."))) {
                error = app.run("cutting.group.set", json!({ "group": name, "on": !on })).err();
            }
            if i > 0 {
                let pause = g["pause"].as_bool() != Some(false);
                let tip = "The machine stops before this group, so the tool or material can be changed; press Continue in Send to Cutter.";
                if check(ui, "Pause before", pause, on, Some(tip)) {
                    error = app.run("cutting.group.set", json!({ "group": name, "pause": !pause })).err();
                }
            }
        });
        let first = choices.first().map(String::as_str);
        let shown = if setup.is_null() { first.unwrap_or_default() } else { setup["material"].as_str().unwrap_or(tl!("Set by hand")) };
        let cut = if setup.is_null() { doc_cut } else { &setup["cut"] };
        // Indented under the group's name, so its rows read as its own.
        indented(ui, on, |ui| {
            Field::new(tl!("Material")).show(ui, |ui, _| {
                if let Some(p) = picker::picker(ui, tl!("Material"), ("group", i), shown, first, &entries) {
                    let k = match p {
                        picker::Picked::First => Some(0),
                        picker::Picked::Material(m) => choices.iter().skip(1).position(|c| *c == m).map(|k| k + 1),
                    };
                    error = k.map_or_else(|| Err("no such material".to_string()), |k| choose_group_material(app, name, &choices, k)).err();
                }
            });
            let step = silhouette::force_step(cut["force"].as_f64().unwrap_or(0.3));
            let range = f64::from(f_lo)..=f64::from(f_hi);
            if let Some(v) = number_row(ui, tl!("Force"), ("group", i, "force"), f64::from(step), &Num::whole(range)) {
                let force = silhouette::force_from_step(v.clamp(f64::from(f_lo), f64::from(f_hi)).round() as u32);
                error = app.run("cutting.group.set", json!({ "group": name, "operations": { "cut": { "force": force } } })).err();
            }
            let passes = cut["passes"].as_f64().unwrap_or(1.0);
            if let Some(v) = number_row(ui, tl!("Passes"), ("group", i, "passes"), passes, &Num::whole(1.0..=10.0)) {
                error =
                    app.run("cutting.group.set", json!({ "group": name, "operations": { "cut": { "passes": v.clamp(1.0, 10.0).round() } } })).err();
            }
        });
    }
    refusal(ui, error.as_deref());
    note(ui, tl!("A group on Document's setup is cut with the tool settings in Send to Cutter…."));
}

/// Cut, Score, No Cut or the group's or layer's, for the selected objects, and what they are cut
/// along: rows only while something is selected (C9.1: one list, at the top).
fn selection_rows(app: &mut VectorcraftApp, ui: &mut Ui) {
    let objects = app.session.execute("cutting.op.get", &json!({})).ok().and_then(|r| r["objects"].as_array().cloned()).unwrap_or_default();
    if objects.is_empty() {
        select_hint(ui, false, "Select objects to choose how they are cut.");
        return;
    }
    let labels = ["Cut", "Cut Outline", "Score", "Perforate", "No Cut", "As Its Group or Layer"];
    let ids = ["cut", "outline", "score", "perforate", "none", "inherit"];
    let all = |f: &dyn Fn(&Value) -> bool| objects.iter().all(f);
    let current = if all(&|o| o["source"] != "own") {
        ids.iter().position(|id| *id == "inherit")
    } else if all(&|o| o["source"] == "own") {
        ids.iter().position(|id| all(&|o| o["op"] == *id))
    } else {
        None
    };
    if let Some(i) = choice(ui, tl!("Cut As"), "selection-op", current, &labels) {
        let _ = app.run("cutting.op.set", json!({ "op": ids.get(i).copied().unwrap_or("inherit") }));
    }
    // What they are cut along (C11.4, C11.6): the path, round the edge of what they paint, or
    // round their strokes alone.
    let labels = ["Path", "Stroke Edge", "Stroke Outline"];
    let edges = ["path", "stroke", "strokeOutline"];
    let current = edges.iter().position(|e| all(&|o| o["edge"] == *e));
    if let Some(i) = choice(ui, tl!("Cut Along"), "selection-edge", current, &labels) {
        let _ = app.run("cutting.edge.set", json!({ "edge": edges.get(i).copied().unwrap_or("path") }));
    }
}

/// The settings most cuts leave alone, behind a section that starts closed: each operation's
/// acceleration, corner overcut and blade offset, and the job's track enhancing.
fn machine_advanced_rows(app: &mut VectorcraftApp, ui: &mut Ui, info: &Value) {
    fold(ui, "cutting-tool-advanced", tl!("Advanced"), |ui| {
        let ops = &info["settings"]["operations"];
        Grid::new(&TABLE).show(ui, |ui, _| {
            table_heading(ui);
            tool_row(
                ui,
                "Accel.",
                "The machine's acceleration steps, 1–3; Auto: none sent, the machine keeps the one it was last given.",
                |ui, op| {
                    if let Some(v) = optional_cell(ui, op, "accel", "Accel.", ops[op]["accel"].as_f64(), 3) {
                        set_optional(app, op, "accel", v, 3.0);
                    }
                },
            );
            tool_row(ui, "Corners", "How far past each corner the blade goes, 0–2 mm.", |ui, op| {
                let num = Num::mm(0.0..=2.0).step(0.1).decimals(1);
                if let Some(v) = cell(ui, op, "corners", "Corners", ops[op]["cornerOvercutMm"].as_f64().unwrap_or(0.0), &num) {
                    set(app, json!({ "operations": { op: { "cornerOvercutMm": (v.clamp(0.0, 2.0) * 10.0).round() / 10.0 } } }));
                }
            });
            // The machine turns the blade round corners by this; the usual blade's until set.
            tool_row(ui, "Blade offset", "How far the blade's tip trails its axis, 0–2 mm. A pen has none.", |ui, op| {
                let offset = ops[op]["bladeOffsetMm"].as_f64().unwrap_or(silhouette::BLADE_OFFSET_MM);
                let num = Num::mm(0.0..=2.0).step(0.05);
                if silhouette::tool(ops[op]["tool"].as_str()).is_some_and(|t| t.pen) {
                    note(ui, "—");
                } else if let Some(v) = cell(ui, op, "blade-offset", "Blade offset", offset, &num) {
                    set(app, json!({ "operations": { op: { "bladeOffsetMm": (v.clamp(0.0, 2.0) * 20.0).round() / 20.0 } } }));
                }
            });
        });
        let track = info["settings"]["trackEnhancing"].as_bool() == Some(true);
        if check(ui, "Track Enhancing", track, true, None) {
            set(app, json!({ "trackEnhancing": !track }));
        }
    });
}

/// The design's own settings most cuts leave alone (C7.2), closed at first: Perforate's cuts and
/// gaps, the slower speed of small details, curves as the machine's own, and the cut order.
fn advanced_rows(app: &mut VectorcraftApp, ui: &mut Ui, info: &Value) {
    fold(ui, "cutting-advanced", tl!("Advanced"), |ui| {
        let s = &info["settings"];
        // C14.4: Perforate's cuts and gaps, for objects without a dashed stroke of their own.
        let (lo, hi) = vectorcraft_cutjob::CuttingSettings::PERFORATE_MM;
        if let Some(v) = number_row(ui, tl!("Perforate Cut"), "perforate-cut", s["perforateCutMm"].as_f64().unwrap_or(3.0), &Num::mm(lo..=hi)) {
            set(app, json!({ "perforateCutMm": v.clamp(lo, hi) }));
        }
        if let Some(v) = number_row(ui, tl!("Perforate Gap"), "perforate-gap", s["perforateGapMm"].as_f64().unwrap_or(1.0), &Num::mm(lo..=hi)) {
            set(app, json!({ "perforateGapMm": v.clamp(lo, hi) }));
        }
        // C18.7: small details cut slower.
        let slow = s["detailSlow"].as_bool().unwrap_or(false);
        if check_hint(ui, "Slow Details", slow, "Paths no larger than the size given are cut at the slower speed, so fine vinyl lifts less.") {
            set(app, json!({ "detailSlow": !slow }));
        }
        if slow {
            indented(ui, true, |ui| {
                let (lo, hi) = vectorcraft_cutjob::CuttingSettings::DETAIL_SIZE_MM;
                if let Some(v) = number_row(ui, tl!("Up To"), "detail-size", s["detailSizeMm"].as_f64().unwrap_or(10.0), &Num::mm(lo..=hi)) {
                    set(app, json!({ "detailSizeMm": v.clamp(lo, hi) }));
                }
                let (slo, shi) = vectorcraft_cutjob::ToolSettings::SPEED_MM_S;
                let num = Num::whole(slo..=shi).step(5.0).unit("mm/s");
                if let Some(v) = number_row(ui, tl!("Speed"), "detail-speed", s["detailSpeedMmS"].as_f64().unwrap_or(30.0), &num) {
                    set(app, json!({ "detailSpeedMmS": v.clamp(slo, shi) }));
                }
            });
        }
        // C4.14: curves sent as the machine's own curves.
        let curves = s["sendCurves"].as_bool().unwrap_or(true);
        let hint = "Curves go to the machine as curves, which it cuts smoother than the short straight lines they are otherwise cut as. Off: straight lines, as older versions sent.";
        if check_hint(ui, "Send Curves", curves, hint) {
            set(app, json!({ "sendCurves": !curves }));
        }
        // C14.6: the order paths are cut in (each inside another first, unless as in the document).
        let orders = vectorcraft_cutjob::Ordering::ALL;
        let labels = ["Shortest Travel", "Fewest Roller Moves", "As in the Document"];
        let now = s["ordering"].as_str().unwrap_or("insideFirst");
        let shown = orders.iter().position(|o| o.id() == now).unwrap_or(0);
        if let Some(i) = choice(ui, tl!("Cut Order"), "ordering", Some(shown), &labels)
            && let Some(o) = orders.get(i)
        {
            set(app, json!({ "ordering": o.id() }));
        }
    });
}

/// A tool's name short enough for the tool table's cell (C18.16): the list has the full names.
fn table_tool_name(t: &silhouette::Tool) -> &'static str {
    match t.id {
        "ratchet" => "Ratchet",
        "deepcut" => "Deep-cut",
        "rotary" => "Rotary",
        "punch" => "Punch",
        _ => t.label,
    }
}

/// The tool table's heading row: the two operations over their columns.
fn table_heading(ui: &mut Ui) {
    Text::new(String::new()).show(ui);
    for label in ["Cut", "Score"] {
        strong(ui, tl!(label));
    }
}

/// A row of the tool table: `label` (its range and meaning on hover), then `add` for the cut's
/// cell and the score's.
fn tool_row(ui: &mut Ui, label: &str, hover: &str, mut add: impl FnMut(&mut Ui, &'static str)) {
    Text::new(tl!(label).to_string()).shade(Shade::Muted).tooltip(tl!(hover).to_string()).show(ui);
    for op in ["cut", "score"] {
        add(ui, op);
    }
}

/// The name of a cell of the tool table: its operation and its row, for screen readers.
fn cell_name(op: &str, row: &str) -> String {
    format!("{} {}", if op == "cut" { tl!("Cut") } else { tl!("Score") }, tl!(row))
}

/// A number cell of the tool table, named by its operation and row.
fn cell(ui: &mut Ui, op: &'static str, key: &'static str, row: &str, v: f64, num: &Num) -> Option<f64> {
    number(ui, &cell_name(op, row), (op, key), v, num)
}

/// A setting the machine keeps when it isn't sent (blade depth, acceleration): Auto, or 1 to
/// `hi`. What was chosen, 0 for Auto.
fn optional_cell(ui: &mut Ui, op: &'static str, key: &'static str, row: &str, v: Option<f64>, hi: u8) -> Option<f64> {
    let steps: Vec<String> = (1..=hi).map(|n| n.to_string()).collect();
    let mut names: Vec<&str> = vec![tl!("Auto")];
    names.extend(steps.iter().map(String::as_str));
    // Whole and within 1..=hi after the clamp: the cast is exact.
    let shown = v.filter(|v| *v >= 1.0).map_or(0, |v| v.round().clamp(1.0, f64::from(hi)) as usize);
    pick(ui, &cell_name(op, row), (op, key), Some(shown), &names).map(|i| i as f64)
}

/// 0: the machine's own setting, sent as nothing.
fn set_optional(app: &mut VectorcraftApp, op: &str, key: &str, v: f64, hi: f64) {
    let step = v.clamp(0.0, hi).round();
    let value = if step < 1.0 { Value::Null } else { json!(step) };
    set(app, json!({ "operations": { op: { key: value } } }));
}

/// The job in a line and the Send window a click away (C7.1); while a cut runs, how far it has got,
/// so it shows with the window closed.
fn send_rows(app: &mut VectorcraftApp, ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    match crate::cutting::job(app, &ctx).as_deref() {
        Some(Ok(made)) => {
            let warnings = made.job.warnings.len();
            let n = made.stats.path_count;
            let paths = if n == 1 { tl!("path") } else { tl!("paths") };
            let mut line = format!("{n} {paths} · {:.0} mm · {:.0} s", made.stats.blade_mm, made.sim.total_seconds);
            if warnings > 0 {
                let word = if warnings == 1 { tl!("warning") } else { tl!("warnings") };
                line = format!("{line} · {warnings} {word}");
            }
            if warnings > 0 { toned(ui, Tone::Warn, &line) } else { note(ui, &line) }
        }
        Some(Err(e)) => toned(ui, Tone::Bad, e),
        None => {}
    }
    let status = app.session.execute("cutting.status", &json!({})).unwrap_or_default();
    if let Some(group) = status["waitingFor"].as_str() {
        strong(ui, &format!("{} {group}.", tl!("Paused before")));
    } else if status["sending"].as_bool() == Some(true) {
        let (sent, all) = (status["chunksSent"].as_u64().unwrap_or(0), status["chunks"].as_u64().unwrap_or(0));
        note(ui, &format!("{} {sent} / {all}", tl!("Sending:")));
        ctx.request_repaint_after(std::time::Duration::from_millis(250));
    }
    if primary(ui, tl!("Send to Cutter…"), true) {
        crate::cutting::send_window::set_open(&ctx, true);
    }
}

/// A document measured in pixels (C11.3, R1): it is cut at 72 px/in, and most SVGs with no units
/// were drawn at 96, so the fix is a click away.
fn pixel_rows(app: &mut VectorcraftApp, ui: &mut Ui) {
    if !app.session.active().is_some_and(|st| st.doc.units == vectorcraft_doc::Unit::Pixels) {
        return;
    }
    toned(ui, Tone::Warn, tl!("Measured in pixels: cut at 72 per inch."));
    let hover = tl!(
        "Shrinks the whole document to three quarters, so a pixel is 1/96 in, as in most SVGs, and measures it in mm. If 72 per inch is right, change the units in File › Document Setup instead."
    );
    if button(ui, tl!("Scale from 96 px/in"), true, Some(hover)) {
        // Shown only for a document in pixels, the one thing the command asks for.
        let _ = app.run("cutting.scaleFromPixels", json!({}));
    }
}

/// Whether the document is cut on a roll (C17.1), where a material keeps what's left of it.
fn info_settings_roll(app: &VectorcraftApp) -> bool {
    app.session.active().is_some_and(|st| vectorcraft_cutting::settings(&st.doc).mat == vectorcraft_cutjob::ROLL)
}

/// A name typed in a field with Save and Cancel after it: what was done with it.
pub(crate) enum Typed {
    Editing,
    Save(String),
    Cancel,
}

/// The row a name is typed in: the field (`label` while empty), Save (also Enter) and Cancel.
pub(crate) fn name_row(ui: &mut Ui, label: &str, text: &mut String) -> Typed {
    let mut done = Typed::Editing;
    wrapped(ui, |ui| {
        let entered = TextField::new(label.to_string(), Bind::bound(text)).placeholder(label.to_string()).submits().show(ui).submitted;
        let named = !text.trim().is_empty();
        if (button(ui, tl!("Save"), named, None) || entered) && named {
            done = Typed::Save(text.trim().to_string());
        } else if button(ui, tl!("Cancel"), true, None) {
            done = Typed::Cancel;
        }
    });
    done
}

/// The material the tool settings come from (C5.1): built-in starting points and the user's own,
/// whether they were changed by hand since, and saving them as a material of the user's.
fn material_rows(app: &mut VectorcraftApp, ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    let Ok(info) = app.session.execute("cutting.materials", &json!({})) else { return };
    let list: Vec<(String, bool)> = info["materials"]
        .as_array()
        .map(|a| a.iter().filter_map(|m| Some((m["name"].as_str()?.to_string(), m["builtin"].as_bool()?))).collect())
        .unwrap_or_default();
    let current = info["current"].as_str().map(str::to_string);
    let shown = current.as_deref().unwrap_or(tl!("None"));
    // C18.17: under their groups, with a filter.
    let entries = picker::entries(&info);
    Field::new(tl!("Material")).show(ui, |ui, _| {
        if let Some(picker::Picked::Material(name)) = picker::picker(ui, tl!("Material"), "material", shown, None, &entries) {
            let _ = app.run("cutting.material.apply", json!({ "name": name }));
        }
    });
    if info["changed"].as_bool() == Some(true) {
        note(ui, tl!("Changed since the material was chosen."));
    } else if current.as_deref().is_some_and(|c| list.iter().any(|(n, b)| n == c && *b)) {
        note(ui, tl!("A starting point: make a test cut first."));
    }
    // C18.15: an operation's tool the material has no settings for; C18.14: a blade set by hand,
    // how deep the material says to set it (never sent).
    for op in ["cut", "score"] {
        let chosen = &info["chosen"][op];
        if let (Some(c), Some(false)) = (current.as_deref(), chosen["forTool"].as_bool()) {
            let tool = silhouette::tool(chosen["tool"].as_str()).map_or(tl!("Unknown"), |t| t.label);
            note(ui, &no_tool_note(c, tool, op == "score"));
        }
    }
    let depth = ["cut", "score"].iter().find_map(|op| info["chosen"][op]["handDepthMm"].as_f64());
    if let Some(d) = depth {
        note(ui, &hand_depth_note(d));
    }
    // The name field only once Save as Material… is clicked (C9.1).
    let mut saving: Option<String> = super::pstate(&ctx, "cutting-material-saving");
    let mut error: Option<String> = super::pstate(&ctx, "cutting-material-error");
    let mut imported: Option<String> = super::pstate(&ctx, "cutting-material-imported");
    let mut asking: Option<ImportAsk> = super::pstate(&ctx, "cutting-material-asking");
    let mut import = false;
    if let Some(name) = &mut saving {
        match name_row(ui, tl!("Material name"), name) {
            Typed::Save(name) => {
                error = app.run("cutting.material.save", json!({ "name": name })).err();
                if error.is_none() {
                    saving = None;
                }
            }
            Typed::Cancel => (saving, error) = (None, None),
            Typed::Editing => {}
        }
    } else {
        let own = current.as_deref().is_some_and(|c| list.iter().any(|(n, b)| n == c && !*b));
        let changed = info["changed"].as_bool() == Some(true);
        wrapped(ui, |ui| {
            // C9.4: a changed material of the user's is updated in one click; a changed built-in one
            // is kept under a name of the user's, offered as its copy.
            if changed
                && own
                && let Some(c) = &current
                && button(ui, &format!("{} \u{201C}{c}\u{201D}", tl!("Update")), true, Some(tl!("Keep these settings in the material")))
            {
                error = app.run("cutting.material.save", json!({ "name": c })).err();
            }
            if button(ui, tl!("Save as Material…"), true, None) {
                let copy = match &current {
                    Some(c) if changed && !own => format!("{c} ({})", tl!("copy")),
                    _ => String::new(),
                };
                saving = Some(copy);
            }
            if own
                && button(ui, tl!("Delete"), true, None)
                && let Some(c) = &current
            {
                error = app.run("cutting.material.delete", json!({ "name": c })).err();
            }
            // C18.14: the materials of a list exported from Silhouette Studio, as the user's own.
            let hint = tl!("Add the materials of a list exported from Silhouette Studio (their Cameo 4 settings, the AutoBlade's depth too)");
            import = can_pick(app) && button(ui, tl!("Import…"), true, Some(hint));
        });
    }
    if let Some(ask) = asking.clone() {
        Text::new(ask.question()).show(ui);
        if ask.earlier > 0 {
            note(ui, tl!("Replacing also merges the ones an earlier import named after their blade into one material each."));
        }
        wrapped(ui, |ui| {
            if button(ui, tl!("Replace Mine"), true, Some(tl!("Use the list's settings; their price, pressing and roll stay"))) {
                (imported, error) = import_now(app, &ask.path, true);
                asking = None;
            }
            if button(ui, tl!("Keep Mine"), true, Some(tl!("Add only the materials you don't have yet"))) {
                (imported, error) = import_now(app, &ask.path, false);
                asking = None;
            }
            if button(ui, tl!("Cancel"), true, None) {
                asking = None;
            }
        });
    }
    if let Some(text) = imported.clone() {
        wrapped(ui, |ui| {
            note(ui, &text);
            if button(ui, tl!("Dismiss"), true, None) {
                imported = None;
            }
        });
    }
    // C18.16: a material of the user's keeps its group, price, pressing and roll in a section of
    // their own, closed at first: they are about the material, not how it is cut.
    let own = current.as_deref().and_then(|c| info["materials"].as_array()?.iter().find(|m| m["name"] == c && m["builtin"] == false)).cloned();
    if let (Some(c), Some(m)) = (&current, &own) {
        fold(ui, "cutting-material-details", tl!("Material Details"), |ui| material_details(app, ui, c, m, &entries, &mut error));
    }
    refusal(ui, error.as_deref());
    super::set_pstate(&ctx, "cutting-material-saving", saving);
    super::set_pstate(&ctx, "cutting-material-error", error);
    super::set_pstate(&ctx, "cutting-material-imported", imported);
    super::set_pstate(&ctx, "cutting-material-asking", asking);
    // After the panel's state is kept: the answer writes it.
    if import {
        pick_path(app, "cutting-materials", (tl!("Material list (CSV)"), &["csv"]), Owner::Free, import_picked);
    }
}

/// The material list at `path` was picked (C18.19): a look first, and the materials already the
/// user's are replaced only when asked; the others come in at once.
fn import_picked(app: &mut VectorcraftApp, path: &str) {
    let Some(ctx) = app.ui_ctx.clone() else { return };
    let (mut asking, mut imported, mut error) = (None, None, None);
    match app.run("cutting.material.import", json!({ "path": path, "preview": true })) {
        Ok(r) => match ImportAsk::from_preview(path, &r) {
            Some(ask) => asking = Some(ask),
            None => (imported, error) = import_now(app, path, false),
        },
        Err(e) => error = Some(e),
    }
    super::set_pstate(&ctx, "cutting-material-asking", asking);
    super::set_pstate(&ctx, "cutting-material-imported", imported);
    super::set_pstate(&ctx, "cutting-material-error", error);
}

/// Material Details of `m`, the user's material named `c`: the group it is listed under (C18.17),
/// its price for the job's quote (C18.3), how it is pressed for the job sheet (C18.8) and, when
/// the job is cut on a roll, what is left of its roll (C18.11).
fn material_details(app: &mut VectorcraftApp, ui: &mut Ui, c: &str, m: &Value, entries: &[picker::Entry], error: &mut Option<String>) {
    group_row(app, ui, c, m, entries, error);
    let price = &m["price"];
    let amount = price["amount"].as_f64();
    let per_metre = price["per"] == "metre";
    Field::new(tl!("Price")).show(ui, |ui, _| {
        wrapped(ui, |ui| {
            let num = Num::whole(0.0..=1_000_000.0).step(0.1).decimals(2);
            let r = number(ui, tl!("Price"), "material-price", amount.unwrap_or(0.0), &num);
            let pers = [tl!("per sheet"), tl!("per metre")];
            let per = pick(ui, tl!("Price per"), "material-price-per", Some(usize::from(per_metre)), &pers);
            let (amount, per_metre) = (r.unwrap_or(amount.unwrap_or(0.0)), per.map_or(per_metre, |i| i == 1));
            if r.is_some() || per.is_some() {
                let wasted = price["wastePct"].as_f64().unwrap_or(10.0);
                let p = json!({ "name": c, "amount": amount.max(0.0), "per": if per_metre { "metre" } else { "sheet" }, "wastePct": wasted });
                *error = app.run("cutting.material.price", p).err();
            }
        });
    });
    let press = &m["press"];
    let pressed = press.is_object();
    if check_hint(ui, "Heat press", pressed, "Heat-press settings for the job sheet") {
        let p = if pressed { json!({ "name": c, "tempC": null }) } else { json!({ "name": c, "tempC": 150, "seconds": 15 }) };
        *error = app.run("cutting.material.press", p).err();
    }
    // Its numbers on rows of their own, so a narrow panel doesn't clip them.
    if pressed {
        indented(ui, true, |ui| {
            let (t, sec) = (press["tempC"].as_f64().unwrap_or(150.0), press["seconds"].as_f64().unwrap_or(15.0));
            let nt = number_row(ui, tl!("Temperature"), "press-temp", t, &Num::whole(50.0..=250.0).step(5.0).unit("°C"));
            let ns = number_row(ui, tl!("Time"), "press-seconds", sec, &Num::whole(1.0..=300.0).unit("s"));
            let peels = ["hot", "warm", "cold"];
            let i = peels.iter().position(|p| press["peel"] == *p).unwrap_or(1);
            let np = choice(ui, tl!("Peel"), "press-peel", Some(i), &["peel hot", "peel warm", "peel cold"]);
            if nt.is_some() || ns.is_some() || np.is_some() {
                let p = json!({
                    "name": c,
                    "tempC": nt.unwrap_or(t).clamp(50.0, 250.0),
                    "seconds": ns.unwrap_or(sec).clamp(1.0, 300.0),
                    "pressure": press["pressure"].as_str().unwrap_or("medium"),
                    "peel": peels.get(np.unwrap_or(i)).copied().unwrap_or("warm"),
                });
                *error = app.run("cutting.material.press", p).err();
            }
        });
    }
    if info_settings_roll(app) {
        let left = m["rollLeftMm"].as_f64();
        if check_hint(ui, "Roll Left", left.is_some(), "Keep what's left of the roll: each send takes off what it cuts.") {
            let kept = if left.is_some() { Value::Null } else { json!(5000.0) };
            *error = app.run("cutting.material.roll", json!({ "name": c, "leftMm": kept })).err();
        }
        if let Some(l) = left {
            indented(ui, true, |ui| {
                let num = Num::whole(0.0..=vectorcraft_cutjob::MAX_ROLL_MM / 1000.0).step(0.1).decimals(2).unit("m");
                if let Some(v) = number_row(ui, tl!("Length"), "roll-left", l / 1000.0, &num) {
                    let left = (v * 1000.0).clamp(0.0, vectorcraft_cutjob::MAX_ROLL_MM);
                    *error = app.run("cutting.material.roll", json!({ "name": c, "leftMm": left })).err();
                }
            });
        }
    }
}

/// The depth to set a hand-adjusted blade to, for material `d` mm.
fn hand_depth_note(d: f64) -> String {
    format!("{} {d:.1} mm.", tl!("Set the blade by hand to"))
}

/// The material `material` has no settings for `tool`, which the cut (or the score) is cut with.
fn no_tool_note(material: &str, tool: &str, score: bool) -> String {
    let used = if score { tl!("its score settings are used.") } else { tl!("its cut settings are used.") };
    format!("{material}: {} {tool}; {used}", tl!("no settings for the"))
}

/// C18.17: Material Details' Group: the one its name suggests unless the user chose one: the
/// suggested groups, the user's own in use, or a new one typed in.
fn group_row(app: &mut VectorcraftApp, ui: &mut Ui, name: &str, m: &Value, entries: &[picker::Entry], error: &mut Option<String>) {
    let ctx = ui.ctx().clone();
    let group = m["group"].as_str().unwrap_or(vectorcraft_cutjob::OTHER_GROUP);
    let set = m["groupSet"].as_bool() == Some(true);
    let mut typing: Option<String> = super::pstate(&ctx, "cutting-material-new-group");
    // The suggested groups, then the user's own in use, then a new one.
    let mut groups: Vec<&str> = vectorcraft_cutjob::GROUPS.iter().map(|(g, _)| *g).chain([vectorcraft_cutjob::OTHER_GROUP]).collect();
    for e in entries.iter().filter(|e| !e.builtin) {
        if !groups.contains(&e.group.as_str()) {
            groups.push(&e.group);
        }
    }
    // By its name (saying which group that is), the groups, then a new one.
    let by_name = if set { tl!("By its name").to_string() } else { format!("{} ({})", picker::group_label(group), tl!("by name")) };
    let shown: Vec<&str> =
        std::iter::once(by_name.as_str()).chain(groups.iter().map(|g| picker::group_label(g))).chain([tl!("New Group…")]).collect();
    let current = if set { groups.iter().position(|g| *g == group).map(|k| k + 1) } else { Some(0) };
    let mut picked = None;
    Field::new(tl!("Group")).show(ui, |ui, _| picked = pick(ui, tl!("Group"), "material-group", current, &shown));
    let value = match picked {
        Some(0) => Some(Value::Null),
        Some(k) if k + 1 == shown.len() => {
            typing = Some(String::new());
            None
        }
        Some(k) => groups.get(k - 1).map(|g| json!(g)),
        None => None,
    };
    if let Some(v) = value {
        *error = app.run("cutting.material.group", json!({ "name": name, "group": v })).err();
    }
    if let Some(text) = &mut typing {
        match name_row(ui, tl!("Group name"), text) {
            Typed::Save(group) => {
                *error = app.run("cutting.material.group", json!({ "name": name, "group": group })).err();
                if error.is_none() {
                    typing = None;
                }
            }
            Typed::Cancel => typing = None,
            Typed::Editing => {}
        }
    }
    super::set_pstate(&ctx, "cutting-material-new-group", typing);
}

/// C18.19: an import waiting for the user to say what becomes of the materials already theirs.
#[derive(Clone, Debug, Default, PartialEq)]
struct ImportAsk {
    path: String,
    /// The list's materials the user already has.
    existing: usize,
    /// Of those, the ones an earlier import named after their blade ("Board (Kraft Blade)").
    earlier: usize,
}

impl ImportAsk {
    /// What a preview found already the user's; none when there is nothing to ask.
    fn from_preview(path: &str, r: &Value) -> Option<Self> {
        let existing = r["existing"].as_array().filter(|e| !e.is_empty())?;
        let earlier = existing
            .iter()
            .filter(|e| {
                let name = e["name"].as_str().unwrap_or_default();
                e["yours"].as_array().is_some_and(|y| y.iter().any(|n| n.as_str().is_some_and(|n| !n.eq_ignore_ascii_case(name))))
            })
            .count();
        Some(Self { path: path.to_string(), existing: existing.len(), earlier })
    }

    fn question(&self) -> String {
        if self.existing == 1 {
            tl!("1 material in the list is already yours. Replace it with the list's settings?").to_string()
        } else {
            format!("{} {}", self.existing, tl!("materials in the list are already yours. Replace them with the list's settings?"))
        }
    }
}

/// Imports the list at `path`, replacing the user's materials of the same names or not: the note
/// saying what it did, or the error.
fn import_now(app: &mut VectorcraftApp, path: &str, replace: bool) -> (Option<String>, Option<String>) {
    match app.run("cutting.material.import", json!({ "path": path, "replace": replace })) {
        Ok(r) => (Some(import_note(&r)), None),
        Err(e) => (None, Some(e)),
    }
}

/// What an import (`cutting.material.import`'s answer) did, in a line: how many were added and
/// which were skipped, and why, and the list's actions not used.
fn import_note(r: &Value) -> String {
    let replaced = r["replaced"].as_array().map_or(0, Vec::len);
    let n = r["imported"].as_array().map_or(0, Vec::len).saturating_sub(replaced);
    let kept = r["existing"].as_array().map_or(0, Vec::len);
    // C18.19: the ones already the user's are counted, not listed: there can be hundreds.
    let skipped: Vec<String> = r["skipped"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|k| !r["existing"].as_array().is_some_and(|e| e.iter().any(|e| e["name"] == k["name"])))
        .filter_map(|k| Some(format!("{} ({})", k["name"].as_str()?, k["reason"].as_str()?)))
        .collect();
    let unused: Vec<&str> = r["unused"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    let mut note = if n == 1 { tl!("1 material added.").to_string() } else { format!("{n} {}", tl!("materials added.")) };
    if replaced > 0 {
        note = format!("{note} {replaced} {}", tl!("replaced."));
    }
    if kept > 0 {
        note = format!("{note} {kept} {}", tl!("of yours kept as they were."));
    }
    if !skipped.is_empty() {
        note = format!("{note} {} {}", tl!("Skipped:"), skipped.join("; "));
    }
    if !unused.is_empty() {
        note = format!("{note} {} {}.", tl!("Not used:"), unused.join(", "));
    }
    note
}

/// How each operation drives the blade: force and speed in the machine's own steps (C5.2),
/// passes, overcut and blade depth, set through `cutting.settings.set` (values typed out of range
/// are brought into it); cut and score side by side, their ranges on hover (C9.1); the rest is in
/// [`machine_advanced_rows`].
fn tool_rows(app: &mut VectorcraftApp, ui: &mut Ui, info: &Value) {
    material_rows(app, ui);
    let ops = &info["settings"]["operations"];
    let get = |op: &str, k: &str, d: f64| ops[op][k].as_f64().unwrap_or(d);
    let set_tool = |app: &mut VectorcraftApp, op: &str, key: &str, v: f64| set(app, json!({ "operations": { op: { key: v } } }));
    // In the machine's own steps (C5.2): what its maker's software and guides use.
    let (f_lo, f_hi) = silhouette::FORCE;
    let (s_lo, s_hi) = silhouette::SPEED;
    let force_hint = format!("{f_lo}–{f_hi}: {}", tl!("the machine's own force steps"));
    let speed_hint = format!("{s_lo}–{s_hi}: {}", tl!("the machine's own speed steps"));
    let kind = |op: &str| silhouette::tool(ops[op]["tool"].as_str());
    Grid::new(&TABLE).show(ui, |ui, _| {
        table_heading(ui);
        // C10.2: the tool decides the holder; the AutoBlade (the usual one) is kept as none.
        let labels: Vec<&str> = silhouette::TOOLS.iter().map(table_tool_name).collect();
        tool_row(
            ui,
            "Tool",
            "Holder 1 (left): the AutoBlade, the pen and the blades in adapters; holder 2 (right): the 3 mm Kraft, rotary and punch tools.",
            |ui, op| {
                let shown = kind(op).and_then(|t| silhouette::TOOLS.iter().position(|x| x.id == t.id));
                if let Some(i) = pick(ui, &cell_name(op, "Tool"), (op, "tool"), shown, &labels)
                    && let Some(t) = silhouette::TOOLS.get(i)
                {
                    let id = if t.id == silhouette::AUTOBLADE.id { Value::Null } else { json!(t.id) };
                    set(app, json!({ "operations": { op: { "tool": id } } }));
                }
            },
        );
        tool_row(ui, "Force", &force_hint, |ui, op| {
            let step = silhouette::force_step(get(op, "force", 0.3));
            if let Some(v) = cell(ui, op, "force", "Force", f64::from(step), &Num::whole(f64::from(f_lo)..=f64::from(f_hi))) {
                let step = v.clamp(f64::from(f_lo), f64::from(f_hi)).round() as u32;
                set_tool(app, op, "force", silhouette::force_from_step(step));
            }
        });
        tool_row(ui, "Speed", &speed_hint, |ui, op| {
            let step = silhouette::speed_step(get(op, "speedMmS", 100.0));
            if let Some(v) = cell(ui, op, "speed", "Speed", f64::from(step), &Num::whole(f64::from(s_lo)..=f64::from(s_hi))) {
                let step = v.clamp(f64::from(s_lo), f64::from(s_hi)).round() as u32;
                set_tool(app, op, "speedMmS", silhouette::speed_from_step(step));
            }
        });
        tool_row(ui, "Passes", "1–10 times round each path.", |ui, op| {
            if let Some(v) = cell(ui, op, "passes", "Passes", get(op, "passes", 1.0), &Num::whole(1.0..=10.0)) {
                set_tool(app, op, "passes", v.clamp(1.0, 10.0).round());
            }
        });
        tool_row(ui, "Overcut", "How far past the start a closed path is cut again, 0–5 mm.", |ui, op| {
            let num = Num::mm(0.0..=5.0).step(0.5).decimals(1);
            if let Some(v) = cell(ui, op, "overcut", "Overcut", get(op, "overcutMm", 0.0), &num) {
                set_tool(app, op, "overcutMm", (v.clamp(0.0, 5.0) * 10.0).round() / 10.0);
            }
        });
        tool_row(
            ui,
            "Blade depth",
            "The AutoBlade's depth setting, 1–10; Auto: none sent, the blade stays at the depth it was last set to (by the last job, or Silhouette Studio). A material can set one. Other tools take none.",
            |ui, op| {
                if kind(op).is_some_and(|t| !t.autoblade) {
                    note(ui, "—");
                } else if let Some(v) = optional_cell(ui, op, "depth", "Blade depth", ops[op]["depth"].as_f64(), 10) {
                    set_optional(app, op, "depth", v, 10.0);
                }
            },
        );
    });
    // Which holder each goes in, once one is holder 2's.
    if ["cut", "score"].iter().any(|op| kind(op).is_some_and(|t| t.holder == 2)) {
        let holder = |op: &str| kind(op).map_or(1, |t| t.holder);
        note(ui, &format!("{} {} · {} {}", tl!("Cut: holder"), holder("cut"), tl!("Score: holder"), holder("score")));
    }
}

pub fn show(app: &mut VectorcraftApp, ui: &mut Ui) {
    let Ok(info) = app.session.execute("cutting.settings.get", &json!({})) else {
        no_document(ui);
        return;
    };
    send_rows(app, ui);
    pixel_rows(app, ui);
    // C18.18: what is set for the selection and what for the whole job, each under its heading.
    section(tl!("Selection")).show(ui, |ui, _| selection_rows(app, ui));
    section(tl!("Whole Job")).show(ui, |ui, _| job_settings_rows(app, ui, &info));
    if info["settings"]["grouping"] != "none" {
        section(tl!("Cutting Order")).show(ui, |ui, _| group_rows(app, ui, &info));
    }
    advanced_rows(app, ui, &info);
    // C14.8: tuned at the machine, beside the test cut.
    note(ui, tl!("The material, tool, force and speed are set in Send to Cutter…, beside the test cut."));
}

/// The material and the tool settings, and the machine's Advanced ones (C14.8: in the Send
/// window, beside the test cut that tunes them; C5.1, C5.2, C9.1, C10.2).
pub(crate) fn tool_settings(app: &mut VectorcraftApp, ui: &mut Ui) {
    let Ok(info) = app.session.execute("cutting.settings.get", &json!({})) else { return };
    section(tl!("Tool Settings")).show(ui, |ui, _| {
        tool_rows(app, ui, &info);
        // C14.7: for material cut from the back, such as heat transfer vinyl (C14.11: here, with
        // the material it is for).
        let mirror = info["settings"]["mirror"].as_bool() == Some(true);
        if check(ui, "Cut Mirrored", mirror, true, None) {
            set(app, json!({ "mirror": !mirror }));
        }
        machine_advanced_rows(app, ui, &info);
    });
}

#[cfg(test)]
mod tests {
    use egui::vec2;

    use super::*;
    use crate::tests::panel_harness::Panel;

    /// Room for the whole panel, every section open, with nothing scrolled away.
    const ROOM: egui::Vec2 = vec2(400.0, 2400.0);

    /// A new app with a document `w` points wide and `h` high.
    fn app(w: u32, h: u32) -> VectorcraftApp {
        let mut app = VectorcraftApp::new(vectorcraft_engine::Session::new(), Default::default());
        app.run("file.new", json!({"width": w, "height": h})).unwrap();
        app
    }

    fn roomy(mut panel: Panel) -> Panel {
        panel.room(ROOM);
        panel.frame();
        panel
    }

    /// The Cut Settings panel over `app`.
    fn settings(app: VectorcraftApp) -> Panel {
        roomy(Panel::new(app, show))
    }

    /// What [`tool_settings`] draws (C14.8: the Send window's) over `app`.
    fn tools(app: VectorcraftApp) -> Panel {
        roomy(Panel::new(app, tool_settings))
    }

    /// Whether the panel shows `t`: as painted text, or as a control's name or its value.
    fn has(panel: &Panel, t: &str) -> bool {
        !panel.painted(t).is_empty() || panel.shows(t) || panel.shows_value(t)
    }

    /// Whether the panel paints a text `matches` holds for.
    fn paints(panel: &Panel, matches: impl Fn(&str) -> bool) -> bool {
        panel.texts().iter().any(|(t, _)| matches(t))
    }

    /// Every text the panel paints, for a failed assertion's message.
    fn all(panel: &Panel) -> Vec<String> {
        let mut texts: Vec<String> = panel.texts().into_iter().map(|(t, _)| t).collect();
        texts.extend(panel.values());
        texts
    }

    /// Runs `id` on the panel's app, then draws the panel again.
    fn run(panel: &mut Panel, id: &str, p: Value) -> Value {
        let r = panel.app().run(id, p).unwrap();
        panel.frame();
        panel.frame();
        r
    }

    /// Sets what the panel keeps for the session under `key`, then draws it again.
    fn keep<T: Clone + Send + Sync + 'static>(panel: &mut Panel, key: &str, value: T) {
        crate::panels::set_pstate(panel.ctx(), key, value);
        panel.frame();
        panel.frame();
    }

    #[test]
    fn the_panel_draws_headless_with_and_without_a_job() {
        let mut panel = settings(VectorcraftApp::new(vectorcraft_engine::Session::new(), Default::default()));
        run(&mut panel, "file.new", json!({"width": 200, "height": 200}));
        run(&mut panel, "shape.rectangle", json!({"x": 10, "y": 10, "width": 50, "height": 50}));
        run(&mut panel, "cutting.settings.set", json!({"mat": "custom", "offsetMm": [300, 0]}));
        let ctx = panel.ctx().clone();
        assert!(crate::cutting::job(&panel.app(), &ctx).is_some_and(|j| j.is_err()), "off the mat: no job");
    }

    /// A blade depth not set shows as Auto (nothing is sent), not as a depth of 0; set, as itself.
    #[test]
    fn an_unset_depth_is_auto() {
        let mut panel = tools(app(200, 200));
        let depths = |panel: &Panel| (panel.value("Cut Blade depth"), panel.value("Score Blade depth"));
        assert_eq!(depths(&panel), (Some("Auto".into()), Some("Auto".into())));
        run(&mut panel, "cutting.settings.set", json!({"operations": {"cut": {"depth": 3}}}));
        assert_eq!(depths(&panel), (Some("3".into()), Some("Auto".into())));
    }

    /// C7.1: the panel sums the job up and opens the Send window; the cutter is chosen there.
    #[test]
    fn the_panel_opens_the_send_window() {
        let mut panel = settings(app(200, 200));
        run(&mut panel, "shape.rectangle", json!({"x": 10, "y": 10, "width": 50, "height": 50}));
        assert!(paints(&panel, |t| t.starts_with("1 path · ")), "{:?}", all(&panel));
        assert!(!has(&panel, "Find Cutters") && !has(&panel, "Cut length: 159 mm"), "the window's now: {:?}", all(&panel));
        assert!(!crate::cutting::send_window::is_open(panel.ctx()));
        panel.click("Send to Cutter…");
        assert!(crate::cutting::send_window::is_open(panel.ctx()));
    }

    /// C5.3: the Groups choice shows what the document cuts by.
    #[test]
    fn the_panel_shows_the_grouping() {
        let mut panel = settings(app(200, 200));
        run(&mut panel, "cutting.settings.set", json!({"grouping": "color"}));
        assert_eq!(panel.value("Groups").as_deref(), Some("By Line Colour"), "{:?}", all(&panel));
    }

    fn two_layers() -> VectorcraftApp {
        let mut app = app(300, 300);
        app.run("shape.rectangle", json!({"x": 10, "y": 10, "width": 50, "height": 50})).unwrap();
        app.run("layer.new", json!({"name": "Gold"})).unwrap();
        app.run("shape.rectangle", json!({"x": 100, "y": 100, "width": 50, "height": 50})).unwrap();
        app
    }

    /// C14.3: each group's row has On, and after the first Pause; switched off, its Pause is
    /// greyed and the job leaves it out.
    #[test]
    fn the_groups_table_switches_groups() {
        let mut panel = settings(two_layers());
        run(&mut panel, "cutting.settings.set", json!({"grouping": "layer"}));
        // C18.18: each group's switch carries its name; Pause before, not before the first.
        assert!(has(&panel, "1. Layer 1") && has(&panel, "2. Gold"), "{:?}", all(&panel));
        assert_eq!(panel.painted("Pause before").len(), 1, "not before the first: {:?}", all(&panel));
        assert!(!paints(&panel, |t| t.contains("tool settings below")), "they are in Send to Cutter: {:?}", all(&panel));
        let first = panel.app().session.execute("cutting.groups", &json!({})).unwrap()["groups"][0]["name"].clone();
        run(&mut panel, "cutting.group.set", json!({"group": first, "on": false}));
        assert_eq!(panel.app().session.execute("cutting.job", &json!({})).unwrap()["job"]["paths"].as_array().unwrap().len(), 1);
    }

    /// C7.5: cut by layer, a row for each layer in cutting order; a material chosen on a row is
    /// that group's setup, the first choice the document's again.
    #[test]
    fn the_groups_table_sets_each_groups_material() {
        let mut panel = settings(two_layers());
        assert!(!has(&panel, "2. Gold"), "not cut in groups");
        run(&mut panel, "cutting.settings.set", json!({"grouping": "layer"}));
        assert!(has(&panel, "2. Gold"), "{:?}", all(&panel));
        assert_eq!(panel.values().iter().filter(|v| *v == "Document's setup").count(), 2, "{:?}", all(&panel));
        let choices = group_choices(&mut panel.app());
        let card = choices.iter().position(|c| c == "Cardstock").unwrap();
        choose_group_material(&mut panel.app(), "Gold", &choices, card).unwrap();
        panel.frame();
        assert!(panel.shows_value("Cardstock") && !panel.shows_value_with(|v| v.ends_with("(changed)")), "{:?}", all(&panel));
        run(&mut panel, "cutting.group.set", json!({"group": "Gold", "operations": {"cut": {"passes": 4}}}));
        assert!(panel.shows_value_with(|v| v.ends_with("(changed)")), "{:?}", all(&panel));
        choose_group_material(&mut panel.app(), "Gold", &choices, 0).unwrap();
        let groups = panel.app().session.execute("cutting.groups", &json!({})).unwrap();
        assert!(groups["groups"][1]["setup"].is_null(), "back to the document's");
    }

    /// C7.2: the settings most cuts leave alone are behind Advanced, closed at first.
    #[test]
    fn advanced_settings_start_folded() {
        let mut panel = settings(app(200, 200));
        assert!(has(&panel, "Advanced"), "{:?}", all(&panel));
        assert!(!has(&panel, "Cut Order") && !has(&panel, "Mat"), "folded, and the mat is the other panel's: {:?}", all(&panel));
        // C14.8: the tool table and the machine's Advanced are the Send window's, folded there too.
        assert!(!has(&panel, "Force") && !has(&panel, "Blade offset"), "{:?}", all(&panel));
        assert!(paints(&panel, |t| t.contains("set in Send to Cutter")), "{:?}", all(&panel));
        // C14.6: the cut order, shortest travel at first.
        keep(&mut panel, "cutting-advanced", true);
        assert_eq!(panel.value("Cut Order").as_deref(), Some("Shortest Travel"), "{:?}", all(&panel));
        run(&mut panel, "cutting.settings.set", json!({"ordering": "rollers"}));
        assert_eq!(panel.value("Cut Order").as_deref(), Some("Fewest Roller Moves"));

        let mut tools = tools(app(200, 200));
        assert!(has(&tools, "Advanced") && has(&tools, "Force"), "{:?}", all(&tools));
        assert!(!has(&tools, "Blade offset") && !has(&tools, "Track Enhancing") && !has(&tools, "Cut Order"), "{:?}", all(&tools));
        keep(&mut tools, "cutting-tool-advanced", true);
        assert_eq!(tools.painted("Blade offset").len(), 1, "cut and score in one row: {:?}", all(&tools));
        assert!(has(&tools, "Track Enhancing"), "{:?}", all(&tools));
    }

    /// C18.16: a material's price, pressing and roll in Material Details, closed at first; the
    /// pressing's checkbox named; C18.17: its group, by its name until one is chosen, a new one
    /// typed in. The millimetre fields say their unit, whole.
    #[test]
    fn the_tool_settings_are_tidy() {
        let mut tools = tools(app(200, 200));
        keep(&mut tools, "cutting-tool-advanced", true);
        for label in ["Overcut", "Corners", "Blade offset"] {
            assert!(has(&tools, label), "{label}: {:?}", all(&tools));
        }
        for cell in ["Cut Overcut", "Score Overcut", "Cut Blade offset", "Score Blade offset"] {
            assert!(tools.shows(cell), "{cell}: {:?}", all(&tools));
        }
        assert!(paints(&tools, |t| t == "mm" || t.ends_with(" mm")), "the unit shows: {:?}", all(&tools));
        assert!(!tools.elided_texts().iter().any(|t| t.contains("mm")), "no unit cut short: {:?}", tools.elided_texts());
        keep(&mut tools, "cutting-tool-advanced", false);
        assert!(!has(&tools, "Material Details"), "a built-in material has none: {:?}", all(&tools));
        run(&mut tools, "cutting.material.save", json!({"name": "UI Details"}));
        assert!(has(&tools, "Material Details") && !has(&tools, "Price") && !has(&tools, "Pressing"), "{:?}", all(&tools));
        keep(&mut tools, "cutting-material-details", true);
        let open = all(&tools);
        let opened = has(&tools, "Group") && has(&tools, "Other (by name)") && has(&tools, "Price") && has(&tools, "Heat press");
        run(&mut tools, "cutting.material.press", json!({"name": "UI Details", "tempC": 150}));
        let pressed = (has(&tools, "peel warm"), all(&tools));
        run(&mut tools, "cutting.material.group", json!({"name": "UI Details", "group": "UI Shop"}));
        let grouped = (has(&tools, "UI Shop"), all(&tools));
        keep(&mut tools, "cutting-material-new-group", Some("Bags".to_string()));
        let typing = (has(&tools, "Bags") && has(&tools, "Cancel"), all(&tools));
        run(&mut tools, "cutting.material.delete", json!({"name": "UI Details"}));
        assert!(opened, "{open:?}");
        assert!(pressed.0, "{:?}", pressed.1);
        assert!(grouped.0, "{:?}", grouped.1);
        assert!(typing.0, "{:?}", typing.1);
    }

    /// C18.16 (owner, 2026-11-06: "Units in blade offset and overcut are clipped"): the tool
    /// settings fit a narrow dock, Advanced and Material Details open, nothing drawn past its edge
    /// and no cell cut short.
    #[test]
    fn the_tool_settings_fit_a_narrow_panel() {
        // The Send window's settings column (C18.16: the owner's screenshot), its margins in.
        const W: f32 = 280.0;
        let mut app = app(200, 200);
        app.run("cutting.material.save", json!({"name": "UI Narrow"})).unwrap();
        app.run("cutting.material.press", json!({"name": "UI Narrow", "tempC": 150})).unwrap();
        app.run("cutting.settings.set", json!({"operations": {"cut": {"tool": "deepcut", "bladeOffsetMm": 0.25}}})).unwrap();
        let mut tools = Panel::new(app, tool_settings);
        crate::panels::set_pstate(tools.ctx(), "cutting-tool-advanced", true);
        crate::panels::set_pstate(tools.ctx(), "cutting-material-details", true);
        tools.room(vec2(W, 2400.0));
        for _ in 0..3 {
            tools.frame();
        }
        let right = tools.texts().iter().map(|(_, r)| r.max.x).fold(0.0, f32::max);
        let left = tools.texts().iter().map(|(_, r)| r.min.x).fold(W, f32::min);
        let cut: Vec<String> = tools.cut_texts().into_iter().filter(|t| t.chars().next().is_some_and(|c| c.is_ascii_digit()) || t == "mm").collect();
        let seen = tools.shows("Cut Blade offset") && tools.shows("Heat press");
        run(&mut tools, "cutting.material.delete", json!({"name": "UI Narrow"}));
        assert!(seen, "Advanced and Material Details are open");
        assert!(right <= W, "drawn to {right}, past the {W} panel");
        assert!(left >= 0.0, "drawn from {left}, before the panel");
        assert!(cut.is_empty(), "a number or its unit cut short: {cut:?}");
    }

    /// C18.14: Import… shows only where a file can be picked; the note says what was added and
    /// what was skipped, and why.
    #[test]
    fn materials_are_imported_from_a_list() {
        assert!(!has(&tools(app(200, 200)), "Import…"), "no open dialog here");
        let mut picking = app(200, 200);
        let _picker = crate::tests::picks::scripted(&mut picking);
        let mut tools = tools(picking);
        assert!(has(&tools, "Import…"), "{:?}", all(&tools));
        let r = json!({"imported": ["A", "B"], "skipped": [{"name": "Felt", "reason": "only emboss, which VectorCraft doesn't do"}], "unused": ["emboss", "stipple"]});
        assert_eq!(import_note(&r), "2 materials added. Skipped: Felt (only emboss, which VectorCraft doesn't do) Not used: emboss, stipple.");
        assert_eq!(import_note(&json!({"imported": ["A"], "skipped": []})), "1 material added.");
        // C18.19: the ones already the user's are counted, not listed.
        let r = json!({"imported": ["A", "B", "C"], "replaced": [{"name": "B"}, {"name": "C"}], "existing": [], "skipped": []});
        assert_eq!(import_note(&r), "1 material added. 2 replaced.");
        let r = json!({"imported": [], "existing": [{"name": "B"}], "skipped": [{"name": "B", "reason": "already one of yours"}]});
        assert_eq!(import_note(&r), "0 materials added. 1 of yours kept as they were.");
        // C18.19: a preview with materials already the user's asks; one without doesn't.
        assert_eq!(ImportAsk::from_preview("l.csv", &json!({"existing": []})), None);
        let preview = json!({"existing": [{"name": "Board", "yours": ["Board (Kraft Blade)"]}, {"name": "Card", "yours": ["Card"]}]});
        let ask = ImportAsk::from_preview("l.csv", &preview).unwrap();
        assert_eq!((ask.existing, ask.earlier), (2, 1));
        keep(&mut tools, "cutting-material-asking", Some(ask));
        for t in ["2 materials in the list are already yours. Replace them with the list's settings?", "Replace Mine", "Keep Mine"] {
            assert!(has(&tools, t), "{t}: {:?}", all(&tools));
        }
        keep(&mut tools, "cutting-material-asking", None::<ImportAsk>);
        keep(&mut tools, "cutting-material-imported", Some("1 material added.".to_string()));
        assert!(has(&tools, "1 material added."), "{:?}", all(&tools));
        // C18.15: a material only cut with a Kraft blade: with the AutoBlade it says it has no
        // settings for it; with the Kraft blade, how deep to set it by hand.
        let list = "full_name,cutter_class_id,(force.pressure),(speed),(tool.type),(blade_depth),category,uuid,parent_uuid,action\n\
                    UI Board,desktop,1,1,x,0,group,g,r,\nUI Board for M,cameo4,12,3,kraft2,0.9,leaf,l,g,kraft_cut\n";
        run(&mut tools, "cutting.material.import", json!({"text": list}));
        run(&mut tools, "cutting.material.apply", json!({"name": "UI Board"}));
        let no_settings = "UI Board: no settings for the AutoBlade; its cut settings are used.";
        let auto = (has(&tools, no_settings), paints(&tools, |t| t.starts_with("Set the blade by hand")), all(&tools));
        run(&mut tools, "cutting.settings.set", json!({"operations": {"cut": {"tool": "kraft3"}}}));
        let kraft = (has(&tools, "Set the blade by hand to 0.9 mm."), paints(&tools, |t| t.contains("no settings for")), all(&tools));
        run(&mut tools, "cutting.material.delete", json!({"name": "UI Board"}));
        assert!(auto.0 && !auto.1, "{:?}", auto.2);
        assert!(kraft.0 && !kraft.1, "{:?}", kraft.2);
    }

    /// C9.1: cut and score side by side, one row each setting, no range squeezed into a field; the
    /// selection's operation one dropdown at the top, only with a selection; the material's name
    /// field only once saving is asked for.
    #[test]
    fn the_panel_is_compact() {
        let mut tools = tools(app(200, 200));
        for label in ["Force", "Speed", "Passes", "Overcut", "Blade depth"] {
            assert_eq!(tools.painted(label).len(), 1, "{label}: {:?}", all(&tools));
        }
        assert!(!paints(&tools, |t| t.contains("(1–") || t.contains("machine's)")), "{:?}", all(&tools));
        assert!(has(&tools, "Save as Material…") && !has(&tools, "Material name"), "{:?}", all(&tools));
        keep(&mut tools, "cutting-material-saving", Some(String::new()));
        assert!(has(&tools, "Material name") && has(&tools, "Cancel"), "{:?}", all(&tools));

        let mut panel = settings(app(200, 200));
        assert!(!has(&panel, "Cut As"), "nothing selected: {:?}", all(&panel));
        assert!(has(&panel, "Select objects to choose how they are cut."), "{:?}", all(&panel));
        run(&mut panel, "shape.rectangle", json!({"x": 10, "y": 10, "width": 50, "height": 50}));
        let top = |label: &str| panel.painted(label).first().map(|r| r.top()).unwrap_or_else(|| panic!("{label}: {:?}", all(&panel)));
        assert!(top("Selection") < top("Cut As") && top("Cut As") < top("Whole Job"), "{:?}", all(&panel));
        assert!(panel.painted("Default").iter().any(|r| r.top() > top("Whole Job")), "{:?}", all(&panel));
        assert_eq!(panel.value("Cut As").as_deref(), Some("As Its Group or Layer"), "{:?}", all(&panel));
        run(&mut panel, "cutting.op.set", json!({"op": "score"}));
        assert_eq!(panel.value("Cut As").as_deref(), Some("Score"), "{:?}", all(&panel));
    }

    /// C9.4: a material of the user's changed by hand offers Update "name", which keeps the change
    /// in it; a built-in one doesn't (it can't be changed), nor does one not changed.
    #[test]
    fn a_changed_material_can_be_updated() {
        let mut tools = tools(app(200, 200));
        let update = |tools: &Panel| all(tools).iter().any(|t| t.starts_with("Update \u{201C}"));
        run(&mut tools, "cutting.material.apply", json!({"name": "Cardstock"}));
        run(&mut tools, "cutting.settings.set", json!({"operations": {"cut": {"passes": 3}}}));
        assert!(has(&tools, "Changed since the material was chosen.") && !update(&tools), "built-in: {:?}", all(&tools));
        let name = "C9.4 panel test material";
        run(&mut tools, "cutting.material.save", json!({"name": name}));
        assert!(!update(&tools), "just saved: nothing changed");
        run(&mut tools, "cutting.settings.set", json!({"operations": {"cut": {"passes": 5}}}));
        let button = format!("Update \u{201C}{name}\u{201D}");
        assert!(has(&tools, &button), "{:?}", all(&tools));
        // The button: the material keeps the change, the document is on it again.
        tools.click(&button);
        let m = tools.app().session.execute("cutting.materials", &json!({})).unwrap();
        let mine = m["materials"].as_array().unwrap().iter().find(|x| x["name"] == name).unwrap().clone();
        run(&mut tools, "cutting.material.delete", json!({"name": name}));
        assert_eq!((mine["cut"]["passes"].clone(), m["changed"].clone()), (json!(5), json!(false)));
    }

    /// C10.2: a Tool row at the head of the table, the AutoBlade at first; a holder 2 tool says
    /// which holder each goes in, and takes no depth.
    #[test]
    fn the_table_chooses_the_tool() {
        let mut tools = tools(app(200, 200));
        assert!(has(&tools, "Tool"), "{:?}", all(&tools));
        assert_eq!((tools.value("Cut Tool").as_deref(), tools.value("Score Tool").as_deref()), (Some("AutoBlade"), Some("AutoBlade")));
        assert!(!paints(&tools, |t| t.starts_with("Cut: holder")), "{:?}", all(&tools));
        run(&mut tools, "cutting.settings.set", json!({"operations": {"score": {"tool": "rotary"}}}));
        assert_eq!(tools.value("Score Tool").as_deref(), Some("Rotary"), "{:?}", all(&tools));
        assert!(has(&tools, "Cut: holder 1 · Score: holder 2"), "{:?}", all(&tools));
        assert!(has(&tools, "—") && !tools.shows("Score Blade depth"), "no depth for the rotary blade: {:?}", all(&tools));
    }

    /// C11.3: a document in pixels offers the scale, and the button scales it.
    #[test]
    fn a_pixel_document_offers_the_scale() {
        let mut panel = settings(app(300, 300));
        assert!(!has(&panel, "Scale from 96 px/in"));
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="96" height="96"><rect width="96" height="96"/></svg>"#;
        run(&mut panel, "document.open", json!({"name": "a.svg", "dataBase64": vectorcraft_format::base64_encode(svg.as_bytes())}));
        assert!(has(&panel, "Scale from 96 px/in"), "{:?}", all(&panel));
        panel.click("Scale from 96 px/in");
        assert!(!has(&panel, "Scale from 96 px/in"));
    }

    /// C11.4: with a selection, Cut Along says what it is cut along.
    #[test]
    fn the_selection_row_shows_the_edge() {
        let mut panel = settings(app(300, 300));
        assert!(!has(&panel, "Cut Along"), "nothing selected");
        run(&mut panel, "shape.rectangle", json!({"x": 10, "y": 10, "width": 50, "height": 50}));
        assert_eq!(panel.value("Cut Along").as_deref(), Some("Path"), "{:?}", all(&panel));
        run(&mut panel, "cutting.edge.set", json!({"edge": "stroke"}));
        assert_eq!(panel.value("Cut Along").as_deref(), Some("Stroke Edge"));
        run(&mut panel, "cutting.edge.set", json!({"edge": "strokeOutline"}));
        assert_eq!(panel.value("Cut Along").as_deref(), Some("Stroke Outline"), "C11.6");
    }

    /// Every cutting panel is on the Window menu; of them, only Cut Settings is in the default icon
    /// column (the feature panels' icons are the Cutting workspace's own column).
    #[test]
    fn every_cutting_panel_is_on_the_window_menu() {
        let app = VectorcraftApp::new(vectorcraft_engine::Session::new(), Default::default());
        let entries = crate::menus::menu_entries(&app);
        for &panel in PANELS {
            assert!(
                entries.iter().any(|e| e.command.as_deref() == Some("window.panel")
                    && e.params["panel"] == panel
                    && e.path.iter().map(String::as_str).take(2).eq(["Window", "Cutting"])),
                "{panel} on the Window menu"
            );
            let in_column = crate::state::ICON_PANEL_GROUPS.iter().any(|g| g.contains(&panel));
            assert_eq!(in_column, panel == ID, "{panel} in the default icon column");
        }
    }

    /// Window → Workspace → Cutting is the cutting mode: the mat shows, Cut Settings is docked
    /// open under Layers and each feature's panel is an icon beside it; another workspace hides
    /// the mat.
    #[test]
    fn the_cutting_workspace_is_the_cutting_mode() {
        use crate::panel_docking::{column_of, layout_of};
        let mut app = VectorcraftApp::new(vectorcraft_engine::Session::new(), Default::default());
        assert!(!app.ui.view.cutting);
        crate::workspaces::switch(&mut app, crate::workspaces::CUTTING).unwrap();
        assert!(app.ui.view.cutting);
        let docked_open = |app: &VectorcraftApp| {
            let layout = layout_of(&app.ui);
            layout.contains(&ID.to_string()) && !layout.opens_in_flyout(&ID.to_string())
        };
        assert!(docked_open(&app), "Cut Settings docked open");
        // C14.9: each feature an icon of its own, opened with a click.
        for &panel in &PANELS[1..] {
            assert!(layout_of(&app.ui).opens_in_flyout(&panel.to_string()), "{panel} an icon");
        }
        let (_, column) = column_of(layout_of(&app.ui), ID).unwrap();
        let group = |panel: &str| column.groups.iter().position(|g| g.panels.iter().any(|p| p == panel));
        assert!(group("layers").is_some_and(|layers| group(ID).is_some_and(|cut| layers < cut)), "under Layers, in its column");
        assert!(column.groups.iter().any(|g| g.active_panel().is_some_and(|p| p == "layers")), "Layers in front");
        crate::workspaces::switch(&mut app, crate::workspaces::ESSENTIALS).unwrap();
        assert!(!app.ui.view.cutting);
        assert!(!layout_of(&app.ui).opens_in_flyout(&PANELS[1].to_string()), "the features' column is the Cutting workspace's");
        // Back as it was left, and as it was made after a reset.
        crate::workspaces::switch(&mut app, crate::workspaces::CUTTING).unwrap();
        assert!(app.ui.view.cutting && docked_open(&app));
        crate::workspaces::reset(&mut app);
        assert!(app.ui.view.cutting && docked_open(&app), "reset: still the cutting mode, with its own layout");
    }
}
