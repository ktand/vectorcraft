//! Fork: the Send window (C7.1, `docs/cutting/IMPLEMENTATION_PLAN.md` › Phase 7). Running a cut
//! is a sequence of its own (look at the mat and the warnings, choose the machine, send, follow
//! it, change the material at a pause), so it has a window of its own rather than the foot of the
//! Cutting panel. The window isn't modal: the canvas still pans and zooms while the machine cuts,
//! and closing it leaves the cut running (the Cutting panel says how far it is; opening the window
//! again shows it). It reads the engine's `cutting.*` queries and acts through `app.run`.

use std::cell::RefCell;

use craft::behavior::ColumnWidth;
use craft::theme::variant::Tone;
use craft::ui::buttons::Link;
use craft::ui::contract::{Bind, Props as _, Scroll, Show as _, ShowContainer as _, clicked};
use craft::ui::dialog::Dialog;
use craft::ui::display::{Progress, Shade, Text};
use craft::ui::form::Field;
use craft::ui::layout_components::{Grid, Row, Stack};
use craft::ui::runtime::env::Env;
use craft::ui::runtime::focus::Initial;
use craft::ui::runtime::keys;
use craft::ui::runtime::memory::SaveKey;
use craft::ui::runtime::overlay::{self, OpenFilter};
use craft::ui::sections::{DialogRole, FooterButton};
use craft::ui::style::StyleCx;
use egui::Ui;
use serde_json::{Value, json};

use crate::VectorcraftApp;
use crate::panels::cutting::{Num, button, check_named, choice, fold, mm_row, note, number_row, pick, primary, set, strong, toned, wrapped};
use crate::panels::section;

/// The UI command that opens the window.
pub(crate) const COMMAND: &str = "cutting.sendWindow";
/// Most of a job's warnings the window lists before "n more".
const SHOWN_WARNINGS: usize = 12;
/// The share of the app window's height the preview and what is over and under it take at most.
const OPEN_HEIGHT: f32 = 0.6;
/// The share of the app window's width the window opens at at most (C9.2: it opens large).
const OPEN_WIDTH: f32 = 0.9;
/// The job's numbers: each name beside its value.
const STATS: [ColumnWidth; 2] = [ColumnWidth::Content, ColumnWidth::fill(1.0)];

fn open_key() -> egui::Id {
    egui::Id::unique("cutting-send-window-open")
}

pub(crate) fn is_open(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(open_key())).unwrap_or(false)
}

pub(crate) fn set_open(ctx: &egui::Context, open: bool) {
    ctx.data_mut(|d| d.insert_temp(open_key(), open));
    ctx.request_repaint();
}

/// [`COMMAND`]: opens the window over the active document (File › Send to Cutter…, the
/// Cutting panel's button, the control channel).
pub(crate) fn open(app: &mut VectorcraftApp) -> Result<Value, String> {
    if app.session.active().is_none() {
        return Err("no document".into());
    }
    // The window lives in the egui context the app draws in; before its first frame there is none.
    let ctx = app.ui_ctx.clone().ok_or("the app hasn't drawn a frame yet")?;
    set_open(&ctx, true);
    Ok(Value::Null)
}

/// The machines last found: (id, label), and the one chosen.
#[derive(Clone, Debug, Default)]
struct Machines {
    found: Option<Vec<(String, String)>>,
    chosen: usize,
    /// What the last Send said: its warnings, or why it didn't start.
    note: Option<(bool, String)>,
    /// What the machine last said is in its holders (C10.3): the device asked, and
    /// `cutting.tools`' answer or why there is none. Asked once a machine is found, and again on
    /// Check Tools: asking is the machine's I/O, not each frame's.
    tools: Option<(String, Result<Value, String>)>,
    /// C14.12: Send was pressed with a material cut from the back: the device to send to and the
    /// material, until Cut Mirrored or As Is is chosen.
    ask_mirror: Option<(String, String)>,
    /// C12.5: what to know before sending (Silhouette Studio running), from when the machines
    /// were last looked for.
    notes: Vec<String>,
}

/// A note of two kinds: what went wrong, or what was done.
fn outcome_note(ui: &mut Ui, bad: bool, text: &str) {
    if bad { toned(ui, Tone::Bad, text) } else { note(ui, text) }
}

/// The material the document is cut with, when it is cut from the back and the job isn't Print &
/// Cut (never cut mirrored, C14.7): Send asks whether to cut mirrored (C14.12).
fn from_the_back(app: &mut VectorcraftApp) -> Option<String> {
    let listed = app.session.execute("cutting.materials", &json!({})).ok()?;
    let current = listed["current"].as_str()?;
    let print = app.session.execute("cutting.settings.get", &json!({})).ok()?["settings"]["printAndCut"].as_bool() == Some(true);
    let marked = listed["materials"].as_array()?.iter().any(|m| m["name"] == current && m["mirror"] == json!(true));
    (marked && !print).then(|| current.to_string())
}

/// What a send answered: its warnings in a line, or why it didn't start.
fn sent_note(r: Result<Value, String>) -> (bool, String) {
    match r {
        Ok(r) => (false, r["warnings"].as_array().map(|w| w.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(" ")).unwrap_or_default()),
        Err(e) => (true, e),
    }
}

/// Send the job to `device`; what it said goes in `m.note`.
fn send(app: &mut VectorcraftApp, m: &mut Machines, device: &str) {
    m.note = Some(sent_note(app.run("cutting.send", json!({ "device": device }))));
}

/// C14.12: asked before a send with a material cut from the back: Cut Mirrored (the default) or
/// As Is sets Cut Mirrored and sends; Cancel, Escape or the close box sends nothing.
fn ask_mirror_dialog(app: &mut VectorcraftApp, ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    let mut m: Machines = crate::panels::pstate(&ctx, "cutting-machines");
    let Some((device, material)) = m.ask_mirror.clone() else { return };
    let text = format!("{material}: {}", tl!("cut from the back, so the design is usually cut mirrored."));
    let shown = Dialog::prompt(tl!("Cut mirrored?"))
        .close_on_enter(true)
        .buttons([
            FooterButton::new(tl!("Cut Mirrored"), DialogRole::Accept),
            FooterButton::new(tl!("As Is"), DialogRole::Other),
            FooterButton::new(tl!("Cancel"), DialogRole::Cancel),
        ])
        .show(ui, |ui, _| {
            Text::new(text.clone()).show(ui);
        });
    let mirror = match shown.output.picked {
        Some(0) => Some(true),
        Some(1) => Some(false),
        Some(_) => None,
        None if shown.output.closed.is_some() => None,
        None => return,
    };
    m.ask_mirror = None;
    if let Some(mirror) = mirror {
        match app.run("cutting.settings.set", json!({ "mirror": mirror })) {
            Ok(_) => send(app, &mut m, &device),
            Err(e) => m.note = Some((true, e)),
        }
    }
    crate::panels::set_pstate(&ctx, "cutting-machines", m);
}

/// `cutting.tools`' holders as the driver reads them, holder 1 first.
fn fitted(answer: &Value) -> Vec<vectorcraft_cutter_silhouette::Fitted> {
    use vectorcraft_cutter_silhouette::Fitted;
    answer["holders"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|h| match h["state"].as_str() {
            Some("empty") => Fitted::Empty,
            Some("tool") => Fitted::Tool(h["tool"].as_str().unwrap_or_default().to_string()),
            Some("error") => Fitted::Error,
            _ => Fitted::Unknown(h["code"].as_str().unwrap_or_default().to_string()),
        })
        .collect()
}

/// What is in each holder, and where the job needs a tool that isn't fitted (C10.3). The job is
/// checked against the last answer each frame, so a tool chosen since is checked too.
fn tools_rows(app: &mut VectorcraftApp, ui: &mut Ui, m: &mut Machines, device: &str, sending: bool) {
    let stale = m.tools.as_ref().is_none_or(|(asked, _)| asked != device);
    if stale && !sending {
        m.tools = Some((device.to_string(), app.session.execute("cutting.tools", &json!({ "device": device })).map_err(|e| e.to_string())));
    }
    let Some((_, answer)) = &m.tools else { return };
    let mut ask_again = false;
    let mut said = |ui: &mut Ui, text: &str| {
        wrapped(ui, |ui| {
            note(ui, text);
            ask_again = button(ui, tl!("Check Tools"), !sending, None);
        });
    };
    match answer {
        Ok(a) if a["canTell"] != true => {}
        Ok(a) if a["answered"] != true => said(ui, tl!("The cutter didn't say which tools are fitted.")),
        Ok(a) => {
            let line: Vec<String> = a["holders"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|h| {
                    let what = match h["state"].as_str() {
                        Some("empty") => tl!("empty").to_string(),
                        Some("tool") => h["label"].as_str().unwrap_or_default().to_string(),
                        Some("error") => tl!("can't tell").to_string(),
                        _ => format!("{} {}", tl!("unknown tool"), h["code"].as_str().unwrap_or_default()),
                    };
                    format!("{} {}: {what}", tl!("Holder"), h["holder"])
                })
                .collect();
            said(ui, &line.join(" · "));
            let holders = fitted(a);
            let job = crate::cutting::job(app, ui.ctx());
            if let Some(Ok(made)) = job.as_deref() {
                for w in vectorcraft_cutter_silhouette::tool_warnings(&made.job, &holders) {
                    toned(ui, Tone::Warn, &w);
                }
            }
        }
        Err(e) => said(ui, e),
    }
    if ask_again {
        m.tools = None;
    }
}

fn find_machines(app: &mut VectorcraftApp) -> (Vec<(String, String)>, Vec<String>) {
    let r = app.session.execute("cutting.devices", &json!({})).unwrap_or_default();
    let notes = r["notes"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect();
    let found = r["devices"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|d| {
                    let model = d["model"].as_str()?;
                    // A machine that isn't there says so wherever it is named.
                    let label = if d["simulated"] == true { format!("{model} {}", tl!("(simulated)")) } else { model.to_string() };
                    Some((d["id"].as_str()?.to_string(), label))
                })
                .collect()
        })
        .unwrap_or_default();
    (found, notes)
}

/// Draws the window while it is open: a tool window (C18.27: Esc or its close box closes it, and
/// the cut carries on), resizable, its place and size kept (C9.2).
pub(crate) fn show(app: &mut VectorcraftApp, ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    if !is_open(&ctx) {
        return;
    }
    let status = app.session.execute("cutting.status", &json!({})).unwrap_or_default();
    let sending = status["sending"].as_bool() == Some(true);
    // With no document there is nothing to show, unless a cut is still running.
    if app.session.active().is_none() && !sending {
        set_open(&ctx, false);
        return;
    }
    // C18.27: Esc closes it (the cut carries on), unless a field, an open list or a dialog over it
    // takes Esc first. The framework's tool window, having no footer to answer Esc, ignores it, so
    // the window answers it itself.
    let popup = overlay::top(&ctx).and_then(|id| overlay::entry(&ctx, id)).is_some_and(|e| e.rank == overlay::Rank::Popup);
    let free = !popup && !overlay::any_open(&ctx, OpenFilter::AnyModal) && ctx.memory(|m| m.focused().is_none());
    // The framework routes the keys: its Escape presses of this pass, and egui's where it leaves one.
    let escape = !keys::escape_places(&ctx).is_empty() | ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
    if free && escape {
        set_open(&ctx, false);
        return;
    }
    let mut open = true;
    let shown = Dialog::new(tl!("Send to Cutter"))
        .modeless()
        .resizable(true)
        .remember(SaveKey::new("vectorcraft.cutting.send"))
        .initial_focus(Initial::Keep)
        .opened(Bind::bound(&mut open))
        .show(ui, |ui, _| body(app, ui, &status));
    if !open || shown.output.closed.is_some() {
        set_open(&ctx, false);
    }
    ask_mirror_dialog(app, ui);
    if sending {
        ctx.request_repaint_after(std::time::Duration::from_millis(250));
    }
}

/// The window's body: the mat's preview with the playback under it, and beside them the column:
/// the job, where it goes, the cutter, the tool settings, the test cut and the history, scrolling
/// when the window is shorter than it, over a foot that stays in sight (C18.18): Send and how the
/// cut is going.
fn body(app: &mut VectorcraftApp, ui: &mut Ui, status: &Value) {
    let tall = ui.ctx().content_rect().height() * OPEN_HEIGHT;
    let app = RefCell::new(app);
    Row::new().show(ui, |ui, _| {
        // The preview fills what the column leaves, the mat's proportions kept; the playback that
        // moves the blade over it right under it (C18.18).
        Stack::new().fill_width().show(ui, |ui, _| {
            let app = &mut **app.borrow_mut();
            // C18.29: the zoom row and the playback as tall as they were last drawn (measured, not
            // guessed), so the preview with them is as tall as the column beside it and no taller.
            let around: f32 = crate::panels::pstate(ui.ctx(), "cutting-send-around");
            let preview = zoomable_preview(app, ui, tall - around);
            if let Some(job) = crate::cutting::job(app, ui.ctx())
                && let Ok(made) = &*job
                && !made.job.paths.is_empty()
            {
                crate::cutting::playback_controls(ui, &made.sim, false);
            }
            if !craft::ui::runtime::measure::active(ui.ctx()) {
                let around = (ui.min_rect().height() - preview).max(0.0);
                crate::panels::set_pstate(ui.ctx(), "cutting-send-around", around);
            }
        });
        Stack::new()
            .width(craft::ui::contract::LeastWidth::DockColumn)
            .scroll(Scroll::vertical())
            .room_height(tall.max(Env::of(ui).tokens.size.plot.height))
            .footer(|ui, _| send_rows(&mut app.borrow_mut(), ui, status))
            .show(ui, |ui, _| {
                let app = &mut **app.borrow_mut();
                section(tl!("Job")).show(ui, |ui, _| {
                    job_rows(app, ui);
                    sheet_rows(app, ui, status);
                });
                section(tl!("Placement")).show(ui, |ui, _| placement_rows(app, ui, status));
                section(tl!("Cutter")).show(ui, |ui, _| cutter_rows(app, ui, status));
                // C14.8: tuned here, the test cut under them.
                crate::panels::cutting::tool_settings(app, ui);
                section(tl!("Test Cut")).show(ui, |ui, _| test_rows(app, ui, status));
                history_rows(app, ui, status);
            });
    });
}

/// The job: its numbers and every warning, or why there is none; the blade's run played back on
/// the preview.
fn job_rows(app: &mut VectorcraftApp, ui: &mut Ui) {
    let Some(job) = crate::cutting::job(app, ui.ctx()) else {
        note(ui, tl!("Open a document to cut it."));
        return;
    };
    // C18.2: a warning naming an object selects it on a click.
    let mut picked: Option<u64> = None;
    let mut sheet: Option<&'static str> = None;
    match &*job {
        Ok(made) => {
            let (j, s) = (&made.job, &made.stats);
            // C18.3: the material it takes and, where the material has a price, what it costs.
            let settings = app.session.active().map(|st| vectorcraft_cutting::settings(&st.doc));
            let quote = settings.map(|settings| {
                let listed = app.session.execute("cutting.materials", &json!({})).unwrap_or_default();
                let prices: Vec<(String, vectorcraft_cutjob::Price)> = listed["materials"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|m| Some((m["name"].as_str()?.to_string(), vectorcraft_cutjob::Price::from_value(&m["price"])?)))
                    .collect();
                let price_of = |name: &str| prices.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, p)| *p);
                vectorcraft_cutting::quote::quote(&settings, j, &price_of)
            });
            // C18.18: the numbers in two columns, each name beside its value.
            let mut rows = vec![
                (tl!("Paths"), s.path_count.to_string()),
                // C18.31: the material to have ready, as wide and as tall as the cut.
                (tl!("Size"), s.bounds_mm.map_or_else(|| "—".to_string(), |b| format!("{:.1} × {:.1} mm", b.width(), b.height()))),
                (tl!("Cut length"), format!("{:.0} mm", s.blade_mm)),
                (tl!("Travel"), format!("{:.0} mm", s.travel_mm)),
                (tl!("Estimated time"), duration(made.sim.total_seconds)),
            ];
            if let Some(q) = &quote {
                let metres: f64 = q.shares.iter().map(|g| g.metres).sum();
                let sheets: f64 = q.shares.iter().map(|g| g.sheets).sum();
                let used = if metres > 0.0 {
                    format!("{metres:.2} m")
                } else if (sheets - 1.0).abs() < 1e-9 {
                    tl!("1 sheet").to_string()
                } else {
                    format!("{sheets:.0} {}", tl!("sheets"))
                };
                rows.push((tl!("Material"), used));
                if let Some(c) = q.cost {
                    rows.push((tl!("Cost"), format!("{c:.2}")));
                }
            }
            let priced = quote.as_ref().is_some_and(|q| q.cost.is_some());
            Grid::new(&STATS).show(ui, |ui, _| {
                for (name, value) in &rows {
                    let mut label = Text::new(*name).shade(Shade::Muted);
                    if *name == tl!("Material") && !priced {
                        label = label.tooltip(tl!("Give one of your own materials a price under Tool Settings › Material Details for the cost."));
                    }
                    label.show(ui);
                    Text::new(value.clone()).show(ui);
                }
            });
            // C12.5: a Print & Cut job, and how far apart the marks it looks for are.
            if let Some(r) = &j.registration {
                Text::new(format!("{}: {:.0} × {:.0} mm", tl!("Print & Cut, marks"), r.size_mm[0], r.size_mm[1]))
                    .tone(Tone::Info)
                    .tooltip(tl!("The cutter finds the printed registration marks first (about 20 s), then cuts. Load the printed sheet at the mat's top-left corner, the square mark at the top left."))
                    .show(ui);
            }
            if quote.is_some() {
                wrapped(ui, |ui| {
                    // C18.8: a page to print for the machine and the press.
                    if button(ui, tl!("Job Sheet…"), true, Some(tl!("Save a page listing each group, its material, settings and pressing"))) {
                        sheet = Some("cutting.jobSheet");
                    }
                    // C18.9: what to pull away after the cut.
                    if button(ui, tl!("Weeding Map…"), true, Some(tl!("Save a page showing what to pull away (grey) and what stays (white)"))) {
                        sheet = Some("cutting.weedingMap");
                    }
                });
            }
            for (i, w) in j.warnings.iter().take(SHOWN_WARNINGS).enumerate() {
                match w.source {
                    Some(src) => {
                        let link = Link::new(w.message.clone()).tone(Tone::Warn).id_salt(("cutting-warning", i)).tooltip(tl!("Click to select it"));
                        if clicked(&link.show(ui)) {
                            picked = Some(src.node);
                        }
                    }
                    None => toned(ui, Tone::Warn, &w.message),
                }
            }
            if j.warnings.len() > SHOWN_WARNINGS {
                note(ui, &format!("{} {}", j.warnings.len() - SHOWN_WARNINGS, tl!("more warnings")));
            }
        }
        Err(e) => toned(ui, Tone::Bad, e),
    }
    if let Some(node) = picked
        && let Err(e) = app.run("select.set", json!({ "ids": [node] }))
    {
        app.status(e);
    }
    if let Some(cmd) = sheet {
        let name = app.session.execute(cmd, &json!({})).ok().and_then(|v| v["name"].as_str().map(str::to_string)).unwrap_or_else(|| "job.svg".into());
        if let Err(e) = crate::io::save_command_output_named(app, cmd, &name, json!({}), |_, _| Ok(Value::Null))
            && e != "cancelled"
        {
            app.status(e);
        }
    }
}

/// `seconds` as a person reads a cut's length: "45 s", "3 min 20 s", "1 h 5 min".
fn duration(seconds: f64) -> String {
    if !seconds.is_finite() || seconds < 0.0 {
        return "—".into();
    }
    // Finite and at least 0: the cast is exact for any cut's length (it saturates past u64).
    let s = seconds.round() as u64;
    match (s / 3600, (s % 3600) / 60, s % 60) {
        (0, 0, sec) => format!("{sec} s"),
        (0, min, 0) => format!("{min} min"),
        (0, min, sec) => format!("{min} min {sec} s"),
        (h, min, _) => format!("{h} h {min} min"),
    }
}

/// Most history entries the window lists.
const SHOWN_HISTORY: usize = 8;

/// Job history (C8.4), folded at first: the latest sends, newest first, what they were cut with
/// and how they ended; the settings of one that went well put back on the document; a failed
/// one's report to share.
fn history_rows(app: &mut VectorcraftApp, ui: &mut Ui, status: &Value) {
    fold(ui, "cutting-history", tl!("History"), |ui| {
        let ctx = ui.ctx().clone();
        // Send Again (C8.8): to the machine chosen above, for an entry cut from this document.
        let mut m: Machines = crate::panels::pstate(&ctx, "cutting-machines");
        let device = m.found.as_ref().and_then(|f| f.get(m.chosen).or(f.first())).map(|(id, _)| id.clone());
        let idle = status["sending"].as_bool() != Some(true);
        let title = app.session.active().map(|d| d.title());
        let listed = app.session.execute("cutting.history", &json!({})).unwrap_or_default();
        let entries = listed["entries"].as_array().cloned().unwrap_or_default();
        if entries.is_empty() {
            note(ui, tl!("Nothing sent yet."));
            return;
        }
        for (row, e) in entries.iter().take(SHOWN_HISTORY).enumerate() {
            let text = |k: &str| e[k].as_str().unwrap_or_default().to_string();
            let test = if e["test"] == true { format!(" · {}", tl!("test cut")) } else { String::new() };
            strong(ui, &format!("{} · {}{test}", text("shownTime"), text("document")));
            let outcome = text("outcome");
            let (shown, bad) = match outcome.as_str() {
                "done" => (tl!("cut").to_string(), false),
                "cancelled" => (tl!("cancelled").to_string(), false),
                "sending" => (tl!("sending").to_string(), false),
                other => (other.to_string(), true),
            };
            let material = e["material"].as_str().map_or_else(|| tl!("no material").to_string(), str::to_string);
            let took = e["seconds"].as_f64().map_or(String::new(), |s| format!(" · {}", duration(s)));
            outcome_note(ui, bad, &format!("{material} · {shown}{took}"));
            Row::new().wrap(true).id_salt(("cutting-history", row)).show(ui, |ui, _| {
                let Some(i) = e["index"].as_u64() else { return };
                if button(ui, tl!("Use Settings"), true, None) {
                    let _ = app.run("cutting.history.apply", json!({ "index": i }));
                }
                let this_document = title.as_deref() == e["document"].as_str();
                if this_document && button(ui, tl!("Send Again"), device.is_some() && idle, Some(tl!("Cut this document again with these settings")))
                {
                    let device = device.clone().unwrap_or_default();
                    m.note = Some(sent_note(app.run("cutting.history.send", json!({ "index": i, "device": device }))));
                    crate::panels::set_pstate(&ctx, "cutting-machines", m.clone());
                }
                if let Some(report) = e["report"].as_str() {
                    note(ui, &format!("{} {report}", tl!("Report:")));
                }
            });
        }
        if button(ui, tl!("Clear History"), true, None) {
            let _ = app.run("cutting.history.clear", json!({}));
        }
    });
}

/// The test cut's warnings, and the document, corner and group they were worked out for.
type Ahead = (std::sync::Arc<vectorcraft_doc::Document>, usize, Option<usize>, Vec<String>);

/// The test cut's corner and the setup it tests (C8.1).
#[derive(Clone, Debug, Default)]
struct TestChoice {
    corner: usize,
    /// Index into the groups; none: the document's setup.
    group: Option<usize>,
    note: Option<(bool, String)>,
    /// What the test would warn about, and what it was worked out for (the document, held so a
    /// new one at a freed address can't pass for it; the corner; the group), so the design's job
    /// isn't made again each frame.
    ahead: Option<Ahead>,
}

/// The test cut (C8.1): a small shape at a corner of the mat with the setup a real cut would
/// use (the document's, or one group's), to check the blade before the sheet; it says first when
/// the test would land on the design.
fn test_rows(app: &mut VectorcraftApp, ui: &mut Ui, status: &Value) {
    use vectorcraft_cutting::test_cut::Corner;
    let ctx = ui.ctx().clone();
    let mut c: TestChoice = crate::panels::pstate(&ctx, "cutting-test");
    let m: Machines = crate::panels::pstate(&ctx, "cutting-machines");
    let found = m.found.clone().unwrap_or_default();
    let corners = ["Top Left", "Top Right", "Bottom Left", "Bottom Right"];
    if let Some(i) = choice(ui, tl!("Test at"), ("test", "corner"), Some(c.corner.min(corners.len() - 1)), &corners) {
        c.corner = i;
    }
    let groups: Vec<String> = app
        .session
        .execute("cutting.groups", &json!({}))
        .ok()
        .and_then(|g| g["groups"].as_array().map(|a| a.iter().filter_map(|g| g["name"].as_str().map(str::to_string)).collect()))
        .unwrap_or_default();
    if !groups.is_empty() {
        let mut names: Vec<&str> = vec![tl!("Document's setup")];
        names.extend(groups.iter().map(String::as_str));
        let shown = c.group.filter(|g| *g < groups.len()).map_or(0, |g| g + 1);
        Field::new(tl!("Setup")).show(ui, |ui, _| {
            if let Some(i) = pick(ui, tl!("Setup"), ("test", "group"), Some(shown), &names) {
                c.group = i.checked_sub(1);
            }
        });
    }
    let corner = Corner::CHOICES.get(c.corner).map_or(Corner::TopLeft, |(_, k)| *k);
    let group = c.group.and_then(|g| groups.get(g)).cloned();
    let mut p = json!({ "corner": corner.id() });
    if let Some(g) = &group {
        p["group"] = json!(g);
    }
    // Said before cutting, not after.
    let doc = app.session.active().map(|st| st.doc.clone());
    let fresh = match (&c.ahead, &doc) {
        (Some((d, corner, g, _)), Some(now)) => std::sync::Arc::ptr_eq(d, now) && *corner == c.corner && *g == c.group,
        _ => false,
    };
    if !fresh && let Some(now) = doc {
        let warnings = app
            .session
            .execute("cutting.test.job", &p)
            .map(|j| j["warnings"].as_array().map(|w| w.iter().filter_map(Value::as_str).map(str::to_string).collect()).unwrap_or_default())
            .unwrap_or_else(|e| vec![e.to_string()]);
        c.ahead = Some((now, c.corner, c.group, warnings));
    }
    let ahead = c.ahead.as_ref().map(|a| a.3.clone()).unwrap_or_default();
    for w in &ahead {
        toned(ui, Tone::Warn, w);
    }
    let sending = status["sending"].as_bool() == Some(true);
    let can = !found.is_empty() && !sending;
    if button(ui, tl!("Test Cut"), can, None) {
        if let Some((id, _)) = found.get(m.chosen).or(found.first()) {
            p["device"] = json!(id);
        }
        c.note = Some(match app.run("cutting.test", p) {
            Ok(_) => (false, tl!("Cutting the test: the triangle should lift out and the square stay.").to_string()),
            Err(e) => (true, e),
        });
    }
    if let Some((bad, text)) = &c.note {
        outcome_note(ui, *bad, text);
    }
    let device = found.get(m.chosen).or(found.first()).map(|(id, _)| id.clone());
    // C18.23: a row of test cuts to find a setting by.
    super::calibrate::rows(app, ui, corner.id(), device.clone(), can);
    origin_rows(app, ui, &mut c.note);
    curve_test_rows(app, ui, device, can, &mut c.note);
    crate::panels::set_pstate(&ctx, "cutting-test", c);
}

/// What the preview's zoom keeps between frames (C18.28): the view, and whether it follows the
/// blade while the run plays or is stepped.
#[derive(Clone, Copy, Debug, Default)]
struct Zoom {
    view: crate::canvas::cutting_overlay::PreviewView,
    follow: bool,
}

/// The preview, as wide as its column and at most `tall` high (how high it is drawn is returned), zoomed with the wheel round the
/// pointer, moved by dragging, back to the whole mat on a double-click or Mat; over it −, +, Fit
/// (the cut, C18.34) and Mat, and Follow while zoomed.
fn zoomable_preview(app: &mut VectorcraftApp, ui: &mut Ui, tall: f32) -> f32 {
    use crate::canvas::cutting_overlay::{PREVIEW_MAX_ZOOM, PreviewView, blade_at, preview_fit, preview_size, preview_xf, preview_zoomed};
    let ctx = ui.ctx().clone();
    let mut z: Zoom = crate::panels::pstate(&ctx, "cutting-preview-zoom");
    let env = Env::of(ui);
    let least = env.tokens.size.plot;
    // While the window measures its rows, the room offered is the widest it may be: the preview asks
    // there for the width the mat takes at its height (C9.2: the window opens large), as far as the
    // app's window has room beside the column, and fills its column once the window has its size.
    let offered = if craft::ui::runtime::measure::active(&ctx) {
        ctx.content_rect().width() * OPEN_WIDTH - env.tokens.size.dock.column
    } else {
        ui.available_width()
    };
    let size = preview_size(app, offered.max(least.width), tall.max(least.height));
    // Last pass's rect: where the buttons over the preview zoom about.
    let last: Option<egui::Rect> = crate::panels::pstate(&ctx, "cutting-preview-rect");
    // Zoom by `factor` keeping the document point under `at` where it is.
    let zoom_by = |app: &VectorcraftApp, z: &mut Zoom, rect: egui::Rect, factor: f64, at: egui::Pos2| {
        let Some(xf) = preview_xf(app, rect, &z.view) else { return };
        let before = xf.to_doc(at);
        let next = (z.view.zoom.max(1.0) * factor).clamp(1.0, PREVIEW_MAX_ZOOM);
        if next <= 1.0 {
            z.view = PreviewView::default();
            return;
        }
        z.view = PreviewView { zoom: next, center: Some(xf.center) };
        if let Some(after) = preview_xf(app, rect, &z.view).map(|x| x.to_doc(at))
            && let Some(c) = z.view.center
        {
            z.view.center = Some(c + (before - after));
        }
    };
    let zoom = z.view.zoom.max(1.0);
    Row::new().wrap(true).show(ui, |ui, _| {
        let Some(rect) = last else { return };
        if button(ui, "\u{2212}", zoom > 1.0, Some(tl!("Zoom out"))) {
            zoom_by(app, &mut z, rect, 0.5, rect.center());
        }
        if button(ui, "+", zoom < PREVIEW_MAX_ZOOM, Some(tl!("Zoom in"))) {
            zoom_by(app, &mut z, rect, 2.0, rect.center());
        }
        // C18.34: the cut as large as the preview takes it; off with nothing to cut or when it is so.
        let bounds = crate::cutting::job(app, &ctx).and_then(|job| (*job).as_ref().ok().and_then(|made| made.stats.bounds_mm));
        let fit = bounds.and_then(|b| preview_fit(app, rect, b));
        if button(ui, tl!("Fit"), fit.is_some_and(|f| f != z.view), Some(tl!("The cut, as large as it fits")))
            && let Some(f) = fit
        {
            z.view = f;
        }
        if button(ui, tl!("Mat"), zoom > 1.0, Some(tl!("The whole mat"))) {
            z.view = PreviewView::default();
        }
        if zoom > 1.0 {
            if check_named(ui, tl!("Follow"), z.follow, true, Some(tl!("Keep the blade in view while the run plays"))) {
                z.follow = !z.follow;
            }
            note(ui, &format!("{:.0} %", zoom * 100.0));
        }
    });
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click_and_drag());
    let response = response.on_hover_text(tl!("Scroll to zoom, drag to move, double-click for the whole mat"));
    if response.hovered() {
        let scroll = ctx.input(|i| i.smooth_scroll_delta.y);
        if scroll != 0.0
            && scroll.is_finite()
            && let Some(at) = response.hover_pos()
        {
            // About 1.13 times for each notch of a wheel (50 points).
            zoom_by(app, &mut z, rect, f64::from(scroll / 400.0).exp(), at);
        }
    }
    if response.dragged()
        && z.view.zoom > 1.0
        && let Some(xf) = preview_xf(app, rect, &z.view)
    {
        let c = rect.center();
        z.view.center = Some(xf.center + (xf.to_doc(c) - xf.to_doc(c + response.drag_delta())));
        z.follow = false;
    }
    if response.double_clicked() {
        z = Zoom { follow: z.follow, ..Zoom::default() };
    }
    if z.follow
        && z.view.zoom > 1.0
        && let Some(blade) = blade_at(app, &ctx)
    {
        z.view.center = Some(blade);
    }
    let pasteboard = StyleCx::of_env(&ctx, &env).color(env.tokens.color.surface.canvas).egui();
    ui.painter().rect_filled(rect, env.tokens.shape.radius.control, pasteboard);
    preview_zoomed(app, ui, rect, &z.view);
    crate::panels::set_pstate(&ctx, "cutting-preview-rect", Some(rect));
    crate::panels::set_pstate(&ctx, "cutting-preview-zoom", z);
    rect.height()
}

/// The curve test's rows, as the choice shows them and as `cutting.testCurves` takes them.
const CURVE_ROWS: [(&str, Option<&str>); 4] =
    [("All Three Rows", None), ("Straight Moves", Some("segments")), ("Béziers (BZ)", Some("bezier")), ("Circle (W)", Some("circle"))];

/// C4.9: the curve test (hardware checks step 18), closed at first: whether the machine cuts
/// its own curve commands as well as straight moves. An error or what to look for goes to the
/// test's note.
fn curve_test_rows(app: &mut VectorcraftApp, ui: &mut Ui, device: Option<String>, can: bool, said: &mut Option<(bool, String)>) {
    fold(ui, "cutting-curves", tl!("Curve Test"), |ui| {
        let ctx = ui.ctx().clone();
        let mut row: usize = crate::panels::pstate(&ctx, "cutting-curves-row");
        let names: Vec<&str> = CURVE_ROWS.iter().map(|(n, _)| *n).collect();
        if let Some(i) = choice(ui, tl!("Rows"), ("curves", "row"), Some(row.min(names.len() - 1)), &names) {
            row = i;
        }
        let hint = tl!(
            "A 10 mm circle and a 50 mm S-curve in three rows: as straight moves, as the machine's own Bézier curves, and the circle as its own circle command. Compare how round and smooth each row is (hardware checks, step 18)."
        );
        if button(ui, tl!("Cut Curve Test"), can, Some(hint)) {
            let mut p = json!({});
            if let Some(only) = CURVE_ROWS.get(row).and_then(|(_, id)| *id) {
                p["only"] = json!(only);
            }
            if let Some(id) = &device {
                p["device"] = json!(id);
            }
            *said = Some(match app.run("cutting.testCurves", p) {
                Ok(_) => {
                    (false, tl!("Cutting the curve test: compare the rows, top to bottom: straight moves, Béziers, the circle command.").to_string())
                }
                Err(e) => (true, e),
            });
        }
        // C4.12: the sheet to measure the machine by, added to the document to cut as any design.
        let hint = tl!(
            "Adds a 112 mm sheet to the artboard's middle: 100 mm lines to measure the scale, a square and a circle that must close, and small sharp corners; with Print & Cut, rings round printed crosses. Cut it, then measure (hardware checks, step 21)."
        );
        if button(ui, tl!("Add Calibration Sheet"), true, Some(hint)) {
            *said = Some(match app.run("cutting.calibration", json!({})) {
                Ok(_) => (false, tl!("The calibration sheet is on the artboard: send it, then measure it.").to_string()),
                Err(e) => (true, e),
            });
        }
        crate::panels::set_pstate(&ctx, "cutting-curves-row", row);
    });
}

/// The machine's origin adjustment (C4.6), under the test cut that measures it: how far every
/// cut is moved on the mat, for a machine and mat that cut off the grid (`cutting.machine.set`,
/// kept next to the preferences). An error goes to the test's note.
fn origin_rows(app: &mut VectorcraftApp, ui: &mut Ui, said: &mut Option<(bool, String)>) {
    let now = app.session.execute("cutting.machine.get", &json!({})).unwrap_or_default();
    let adjust = |i: usize| now["originAdjustMm"][i].as_f64().unwrap_or(0.0);
    let (mut across, mut down) = (adjust(0), adjust(1));
    let lim = vectorcraft_engine::cmd::cutting::machine::ORIGIN_ADJUST_MM;
    // Closed at first, set once for the machine and mat; what it is set to shows when it isn't 0.
    let title = if across == 0.0 && down == 0.0 {
        tl!("Origin Adjustment").to_string()
    } else {
        format!("{} ({across:+.1}, {down:+.1} mm)", tl!("Origin Adjustment"))
    };
    fold(ui, "cutting-origin", &title, |ui| {
        note(ui, tl!("Moves every cut on the mat, + to the right and down: set how far a test cut lands from where it should."));
        let num = Num::mm(-lim..=lim).step(0.1).decimals(1);
        let mut changed = false;
        for (label, id, v) in [(tl!("Across"), "origin-across", &mut across), (tl!("Down"), "origin-down", &mut down)] {
            if let Some(n) = number_row(ui, label, id, *v, &num) {
                *v = ((n * 10.0).round() / 10.0).clamp(-lim, lim);
                changed = true;
            }
        }
        if changed && let Err(e) = app.run("cutting.machine.set", json!({ "originAdjustMm": [across, down] })) {
            *said = Some((true, e));
        }
    });
}

/// C18.32: where the job goes on the mat: where the artboard puts it, or against a corner, the
/// margin in from its two edges (for a small piece of material pushed into that corner). Kept with
/// the document; not changed while a job is being sent, which was laid out before.
fn placement_rows(app: &mut VectorcraftApp, ui: &mut Ui, status: &Value) {
    use vectorcraft_cutjob::{CuttingSettings, JobCorner};
    let Some(st) = app.session.active() else { return };
    let s = vectorcraft_cutting::settings(&st.doc);
    let labels = ["As on Artboard", "Top Left", "Top Right", "Bottom Left", "Bottom Right"];
    let shown = JobCorner::ALL.iter().position(|c| *c == s.job_corner).unwrap_or(0);
    let sending = status["sending"].as_bool() == Some(true);
    Stack::new()
        .enabled(!sending && !s.print_and_cut)
        .tooltip(tl!("Move the cut into a corner of the mat, for a small piece of material pushed into that corner. Only the cut moves: the document stays as it is."))
        .show(ui, |ui, _| {
            if let Some(i) = choice(ui, tl!("Position"), ("send", "corner"), Some(shown), &labels)
                && let Some(c) = JobCorner::ALL.get(i)
            {
                set(app, json!({ "jobCorner": c.id() }));
            }
            if s.job_corner != JobCorner::Artboard
                && let Some(v) = mm_row(ui, tl!("Margin"), "send-corner-margin", s.job_margin_mm, CuttingSettings::JOB_MARGIN_MM.0)
            {
                set(app, json!({ "jobMarginMm": v.clamp(CuttingSettings::JOB_MARGIN_MM.0, CuttingSettings::JOB_MARGIN_MM.1) }));
            }
        });
    if s.print_and_cut {
        note(ui, tl!("Print & Cut is cut where the registration marks are."));
    }
}

/// With more than one artboard, which sheet is on the mat (C8.6), and the next one once this is
/// cut: each sheet is a send of its own, with the mat changed in between.
fn sheet_rows(app: &mut VectorcraftApp, ui: &mut Ui, status: &Value) {
    let Some(st) = app.session.active() else { return };
    let names: Vec<String> = st.doc.artboards.iter().map(|a| a.name.clone()).collect();
    if names.len() < 2 {
        return;
    }
    let at = usize::try_from(vectorcraft_cutting::settings(&st.doc).artboard).unwrap_or(0);
    let name = names.get(at).cloned().unwrap_or_default();
    strong(ui, &format!("{} {} {} {}: {name}", tl!("Sheet"), at + 1, tl!("of"), names.len()));
    let sending = status["sending"].as_bool() == Some(true);
    wrapped(ui, |ui| {
        if at > 0 && !sending && button(ui, tl!("Previous Sheet"), true, None) {
            let _ = app.run("cutting.settings.set", json!({ "artboard": at - 1 }));
        }
        if at + 1 < names.len() && !sending && button(ui, tl!("Next Sheet"), true, None) {
            let _ = app.run("cutting.settings.set", json!({ "artboard": at + 1 }));
        }
    });
    if status["outcome"] == "done" && at + 1 < names.len() {
        note(ui, tl!("Load the next sheet's material, then Next Sheet and Send."));
    }
}

/// The machines, looked for once and again on Find Cutters, not each frame (that asks the system
/// for its USB devices): the list, and the chosen one's id.
fn machines(app: &mut VectorcraftApp, m: &mut Machines) -> (Vec<(String, String)>, Option<String>) {
    let found = match m.found.clone() {
        Some(f) => f,
        None => {
            let (f, notes) = find_machines(app);
            m.found = Some(f.clone());
            m.notes = notes;
            // Machines found again: what they have fitted is asked again too.
            m.tools = None;
            f
        }
    };
    let device = found.get(m.chosen).or(found.first()).map(|(id, _)| id.clone());
    (found, device)
}

/// The machine to send to (C4.5) with Find Cutters beside it, and what it has in its holders
/// (C10.3).
fn cutter_rows(app: &mut VectorcraftApp, ui: &mut Ui, status: &Value) {
    let ctx = ui.ctx().clone();
    let mut m: Machines = crate::panels::pstate(&ctx, "cutting-machines");
    let (found, device) = machines(app, &mut m);
    let sending = status["sending"].as_bool() == Some(true);
    wrapped(ui, |ui| {
        match found.as_slice() {
            [] => note(ui, tl!("No cutter is connected.")),
            [(_, model)] => {
                Text::new(model.clone()).show(ui);
            }
            _ => {
                let names: Vec<&str> = found.iter().map(|(_, model)| model.as_str()).collect();
                if let Some(i) = pick(ui, tl!("Cutter"), "machine", Some(m.chosen.min(names.len() - 1)), &names) {
                    m.chosen = i;
                }
            }
        }
        // C18.18: beside the machine it looks for, not beside Send.
        if !sending && button(ui, tl!("Find Cutters"), true, Some(tl!("Look again for cutters, after plugging one in or switching it on"))) {
            m.found = None;
            m.chosen = 0;
        }
    });
    for text in &m.notes {
        toned(ui, Tone::Warn, text);
    }
    if found.is_empty() {
        note(ui, tl!("Plug the cutter in by USB and switch it on, then Find Cutters. Close Silhouette Studio, which holds the machine."));
    }
    if let Some(device) = device {
        tools_rows(app, ui, &mut m, &device, sending);
    }
    crate::panels::set_pstate(&ctx, "cutting-machines", m);
}

/// The column's foot (C18.18: kept in sight however far the column is scrolled): Send, Continue
/// at a pause between groups (C5.3) and Cancel, and how the cut is going or how it ended.
fn send_rows(app: &mut VectorcraftApp, ui: &mut Ui, status: &Value) {
    let ctx = ui.ctx().clone();
    let mut m: Machines = crate::panels::pstate(&ctx, "cutting-machines");
    let (found, device) = machines(app, &mut m);
    let sending = status["sending"].as_bool() == Some(true);
    let waiting = status["waitingFor"].as_str();
    let job = crate::cutting::job(app, &ctx);
    let made = job.as_deref().and_then(|j| j.as_ref().ok());
    let has_job = made.is_some_and(|made| !made.job.paths.is_empty());
    // C12.5: a Print & Cut job's first chunk ends with the search for the marks, answered once the
    // machine has looked.
    let print_and_cut = made.is_some_and(|made| made.job.registration.is_some());
    if let Some(group) = waiting {
        // The material its own setup came from (C7.4), when it has one.
        let material = made.and_then(|made| made.job.groups.iter().find(|g| g.name == group).and_then(|g| g.material.clone()));
        let then = match material {
            Some(m) => format!("{} {m}, {}", tl!("Load"), tl!("then Continue.")),
            None => tl!("Change the tool or material, then Continue.").to_string(),
        };
        strong(ui, &format!("{} {group}. {then}", tl!("Paused before")));
    } else if sending && print_and_cut && status["chunksSent"].as_u64().unwrap_or(0) <= 1 {
        Progress::indeterminate().label(tl!("Looking for the registration marks…")).show(ui);
        Text::new(tl!("Looking for the registration marks…")).show(ui);
    } else if sending {
        let (sent, all) = (status["chunksSent"].as_u64().unwrap_or(0), status["chunks"].as_u64().unwrap_or(0));
        let share = if all > 0 { sent as f32 / all as f32 } else { 0.0 };
        let text = format!("{} {sent} / {all}", tl!("Sending:"));
        Progress::new(share).label(text.clone()).show(ui);
        note(ui, &text);
    } else if let Some(outcome) = status["outcome"].as_str() {
        let (text, bad) = match outcome {
            "done" => (tl!("Sent.").to_string(), false),
            "cancelled" => (tl!("Cancelled.").to_string(), false),
            other => (other.to_string(), true),
        };
        outcome_note(ui, bad, &text);
        // C4.16: what the machine said after the job, e.g. that part of it lay outside the cut area.
        for w in status["warnings"].as_array().into_iter().flatten().filter_map(Value::as_str) {
            toned(ui, Tone::Bad, w);
        }
    }
    if let Some((bad, text)) = &m.note
        && !text.is_empty()
    {
        outcome_note(ui, *bad, text);
    }
    let can = device.is_some() && has_job && !sending;
    // Why Send can't be pressed, under it.
    let why = if found.is_empty() {
        Some(tl!("No cutter is connected."))
    } else if !has_job {
        Some(tl!("Nothing to cut."))
    } else if sending {
        Some(tl!("A cut is running."))
    } else {
        None
    };
    wrapped(ui, |ui| {
        if primary(ui, tl!("Send"), can) {
            let device = device.clone().unwrap_or_default();
            match from_the_back(app) {
                Some(material) => m.ask_mirror = Some((device, material)),
                None => send(app, &mut m, &device),
            }
        }
        if waiting.is_some() && button(ui, tl!("Continue"), true, None) {
            let _ = app.run("cutting.continue", json!({}));
        }
        if sending && button(ui, tl!("Cancel"), true, Some(tl!("Stops after the piece the machine is cutting"))) {
            let _ = app.run("cutting.cancel", json!({}));
        }
    });
    if let Some(why) = why.filter(|_| !can && !sending) {
        note(ui, why);
    }
    crate::panels::set_pstate(&ctx, "cutting-machines", m);
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::Duration;

    use craft::ui::contract::Role;
    use egui::{Rect, Vec2, vec2};
    use vectorcraft_cutter::simulated::{Behaviour, SIMULATED_ID_PREFIX, Sent, SimulatedMachine};

    use super::*;
    use crate::tests::panel_harness::Panel;

    /// The send in progress is the process's (the cutter registry), so a test that sends would
    /// change what the others' windows show (no Find Cutters, no Send): they take turns.
    fn serial() -> std::sync::MutexGuard<'static, ()> {
        static SERIAL: std::sync::Mutex<()> = std::sync::Mutex::new(());
        SERIAL.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// A screen tall enough for the window's whole column (C14.8: the tool settings made it taller
    /// than most screens, where it scrolls).
    const SCREEN: Vec2 = vec2(1200.0, 1600.0);

    /// The window's host over `app` on a screen of `screen`; the window opens with [`set_open`] or
    /// its command.
    fn window_on(app: VectorcraftApp, screen: Vec2) -> Panel {
        let mut panel = Panel::showing(app, show);
        panel.room(screen);
        panel
    }

    fn window(app: VectorcraftApp) -> Panel {
        window_on(app, SCREEN)
    }

    /// A new app with a document `side` points square.
    fn app_with_document(side: u32) -> VectorcraftApp {
        let mut app = VectorcraftApp::new(vectorcraft_engine::Session::new(), Default::default());
        app.run("file.new", json!({"width": side, "height": side})).unwrap();
        app
    }

    /// [`app_with_document`] with a 50 pt square to cut.
    fn app_with_square(side: u32) -> VectorcraftApp {
        let mut app = app_with_document(side);
        app.run("shape.rectangle", json!({"x": 10, "y": 10, "width": 50, "height": 50})).unwrap();
        app
    }

    /// Two frames of the window (it measures itself on its first); the texts drawn, and where.
    fn window_texts(panel: &mut Panel) -> Vec<(String, Rect)> {
        panel.frame();
        panel.frame();
        panel.texts()
    }

    fn has(texts: &[(String, Rect)], text: &str) -> bool {
        texts.iter().any(|(t, _)| t == text)
    }

    /// Where `text` is first drawn.
    fn at(texts: &[(String, Rect)], text: &str) -> Rect {
        texts.iter().find(|(t, _)| t == text).map(|(_, r)| *r).unwrap_or_else(|| panic!("no {text:?} in {texts:?}"))
    }

    /// The text drawn beside `label`, in its row to its right: a number of the job beside its name.
    fn beside(texts: &[(String, Rect)], label: &str) -> Option<String> {
        let name = at(texts, label);
        let mut row: Vec<&(String, Rect)> =
            texts.iter().filter(|(_, r)| r.left() >= name.right() && r.center().y > name.top() && r.center().y < name.bottom()).collect();
        row.sort_by(|a, b| a.1.left().total_cmp(&b.1.left()));
        row.first().map(|(t, _)| t.clone())
    }

    /// The window's rect: the dialog named by its title.
    fn window_rect(panel: &Panel) -> Option<Rect> {
        panel.shows_role("Send to Cutter", Role::DIALOG).then(|| panel.rect_role("Send to Cutter", Role::DIALOG))
    }

    /// C18.29: the window opens at its size and stays there: it used to grow a little every frame
    /// (its content a few points larger than the room it was given), which looked like an animation.
    #[test]
    fn the_window_keeps_its_size() {
        let _serial = serial();
        let mut app = app_with_document(300);
        app.run("shape.rectangle", json!({"x": 10, "y": 10, "width": 50, "height": 50})).unwrap();
        let mut panel = window_on(app, vec2(1440.0, 900.0));
        set_open(panel.ctx(), true);
        let mut sizes = vec![];
        for _ in 0..12 {
            panel.frame();
            sizes.push(window_rect(&panel).map(|r| r.size()));
        }
        set_open(panel.ctx(), false);
        let settled: Vec<_> = sizes.iter().skip(3).collect();
        assert_eq!(settled.len(), 9);
        assert!(settled.iter().all(|s| s.is_some()), "the window is shown: {sizes:?}");
        assert!(settled.windows(2).all(|w| w[0] == w[1]), "{sizes:?}");
    }

    /// C18.28: zoomed in, the preview says how far and offers Follow; at the whole mat it doesn't.
    #[test]
    fn the_preview_shows_its_zoom() {
        let _serial = serial();
        let mut panel = window(app_with_square(200));
        set_open(panel.ctx(), true);
        let whole = window_texts(&mut panel);
        assert!(has(&whole, "Fit") && has(&whole, "Mat") && !has(&whole, "Follow") && !panel.shows("Follow"), "{whole:?}");
        let view = crate::canvas::cutting_overlay::PreviewView { zoom: 4.0, center: Some(craft_geom::Point::new(30.0, 30.0)) };
        crate::panels::set_pstate(panel.ctx(), "cutting-preview-zoom", Zoom { view, follow: false });
        let zoomed = window_texts(&mut panel);
        let follow = panel.shows("Follow");
        crate::panels::set_pstate(panel.ctx(), "cutting-preview-zoom", Zoom::default());
        set_open(panel.ctx(), false);
        assert!(has(&zoomed, "400 %") && follow, "{zoomed:?}");
    }

    /// C18.34: Fit zooms the preview onto the cut; Mat goes back to the whole mat; with nothing to
    /// cut Fit does nothing.
    #[test]
    fn fit_shows_the_cut_and_mat_the_whole_mat() {
        let _serial = serial();
        let mut panel = window(app_with_document(200));
        set_open(panel.ctx(), true);
        crate::panels::set_pstate(panel.ctx(), "cutting-preview-zoom", Zoom::default());
        let view = |panel: &Panel| crate::panels::pstate::<Zoom>(panel.ctx(), "cutting-preview-zoom").view;
        window_texts(&mut panel);
        // With nothing to cut Fit is off, and a click on it changes nothing.
        assert!(!panel.enabled("Fit"), "nothing to cut");
        let fit = panel.rect("Fit").center();
        panel.click_at(fit);
        assert_eq!(view(&panel), crate::canvas::cutting_overlay::PreviewView::default(), "nothing to cut");
        panel.app().run("shape.rectangle", json!({"x": 10, "y": 10, "width": 50, "height": 50})).unwrap();
        window_texts(&mut panel);
        panel.click("Fit");
        let fitted = view(&panel);
        assert!(fitted.zoom > 1.0 && fitted.center.is_some(), "{fitted:?}");
        let texts = window_texts(&mut panel);
        assert!(has(&texts, "Mat") && panel.shows("Follow"), "zoomed: {texts:?}");
        panel.click("Mat");
        assert_eq!(view(&panel), crate::canvas::cutting_overlay::PreviewView::default(), "the whole mat");
        crate::panels::set_pstate(panel.ctx(), "cutting-preview-zoom", Zoom::default());
        set_open(panel.ctx(), false);
    }

    /// C9.2: the window opens large (the preview most of the app's height, with the column beside
    /// it), not the old fixed 320 × 440 px preview, and its content stays inside the app's window.
    #[test]
    fn the_window_opens_large() {
        let _serial = serial();
        let screen = vec2(1200.0, 900.0);
        let mut panel = window_on(app_with_square(200), screen);
        panel.app().run(COMMAND, json!({})).unwrap();
        window_texts(&mut panel);
        window_texts(&mut panel);
        let r = window_rect(&panel).unwrap();
        // More than twice its column wide: the preview takes the larger part.
        let column = panel.rect("Job").width();
        assert!(r.height() >= screen.y * OPEN_HEIGHT - 50.0 && r.width() > 2.0 * column, "the title bar aside: {r:?}, column {column}");
        let preview = crate::panels::pstate::<Option<Rect>>(panel.ctx(), "cutting-preview-rect").unwrap();
        assert!(
            preview.width() > 320.0 && preview.height() > 320.0 && r.contains_rect(preview),
            "larger than the old fixed preview: {preview:?} in {r:?}"
        );
        assert!(r.bottom() <= screen.y && r.top() >= 0.0 && r.left() >= 0.0 && r.right() <= screen.x, "on screen: {r:?}");
    }

    /// C18.18: a cut's length as a person reads it.
    #[test]
    fn durations_read_as_minutes_and_hours() {
        let _serial = serial();
        assert_eq!(duration(7.4), "7 s");
        assert_eq!(duration(200.0), "3 min 20 s");
        assert_eq!(duration(120.0), "2 min");
        assert_eq!(duration(3900.0), "1 h 5 min");
        assert_eq!(duration(f64::NAN), "—");
        assert_eq!(duration(-1.0), "—");
    }

    /// C18.18: Send stays in sight on a screen too short for the column, which scrolls above it.
    #[test]
    fn send_stays_at_the_foot_of_a_short_window() {
        let _serial = serial();
        let screen = vec2(1000.0, 500.0);
        let mut panel = window_on(app_with_square(200), screen);
        set_open(panel.ctx(), true);
        for _ in 0..3 {
            panel.frame();
        }
        let window = window_rect(&panel).unwrap();
        let sends = panel.painted_runs("Send");
        let &(send, clip, _) = sends.last().expect("Send drawn");
        let y = send.center().y;
        assert!(
            y > window.center().y && y < window.bottom() && y < screen.y && clip.contains(send.center()) && panel.in_view("Send"),
            "in sight: {send:?} in {window:?}, clip {clip:?}"
        );
        // The column above it is taller than its room: History, its last row, is scrolled out of sight.
        assert!(!panel.in_view("History") || panel.rect("History").bottom() <= send.top(), "the column scrolls above Send");
    }

    fn app_with_two_layers() -> VectorcraftApp {
        let mut app = app_with_square(300);
        app.run("layer.new", json!({"name": "Gold"})).unwrap();
        app.run("shape.rectangle", json!({"x": 100, "y": 100, "width": 50, "height": 50})).unwrap();
        app.run("cutting.settings.set", json!({"grouping": "layer"})).unwrap();
        app
    }

    /// The command opens it over a document (not before the app has a frame, not without a
    /// document); closed, it draws nothing.
    #[test]
    fn the_command_opens_the_window() {
        let _serial = serial();
        let mut app = VectorcraftApp::new(vectorcraft_engine::Session::new(), Default::default());
        assert!(app.run(COMMAND, json!({})).is_err(), "no document");
        app.run("file.new", json!({"width": 200, "height": 200})).unwrap();
        app.run("shape.rectangle", json!({"x": 10, "y": 10, "width": 50, "height": 50})).unwrap();
        assert!(app.run(COMMAND, json!({})).is_err(), "no frame yet");
        // The harness's context is the app's window from here on.
        let mut panel = window(app);
        assert!(window_texts(&mut panel).is_empty(), "closed, it draws nothing");
        panel.app().run(COMMAND, json!({})).unwrap();
        let texts = window_texts(&mut panel);
        assert!(has(&texts, "Send to Cutter"), "the title: {texts:?}");
        // C18.18: the numbers in two columns, the playback under the preview.
        assert_eq!(beside(&texts, "Paths").as_deref(), Some("1"), "the job: {texts:?}");
        // C18.31: the material it needs: the 50 pt square, 17.6 mm each way.
        assert_eq!(beside(&texts, "Size").as_deref(), Some("17.6 × 17.6 mm"), "the job: {texts:?}");
        let (play, job, mat) = (panel.rect("Play"), at(&texts, "Job"), panel.rect("Mat"));
        assert!(play.right() < job.left() && play.top() > mat.bottom(), "under the preview, before the column: {play:?} {job:?} {mat:?}");
        // C18.27: Esc closes it.
        panel.key(egui::Key::Escape, egui::Modifiers::NONE);
        assert!(!is_open(panel.ctx()), "Esc closed it");
        assert!(window_texts(&mut panel).is_empty());
    }

    /// The window lists the job's warnings, and says why there is no job.
    #[test]
    fn the_window_shows_the_warnings_and_why_there_is_no_job() {
        let _serial = serial();
        let mut app = VectorcraftApp::new(vectorcraft_engine::Session::new(), Default::default());
        app.run("file.new", json!({"width": 612, "height": 792})).unwrap();
        app.run("shape.rectangle", json!({"x": 200, "y": 300, "width": 100, "height": 100})).unwrap();
        app.run("cutting.settings.set", json!({"printAndCut": true})).unwrap();
        let mut panel = window(app);
        set_open(panel.ctx(), true);
        let texts = window_texts(&mut panel);
        assert!(texts.iter().any(|(t, _)| t.contains("registration marks aren't in the document")), "{texts:?}");
        panel.app().run("cutting.settings.set", json!({"printAndCut": false, "mat": "custom", "offsetMm": [400, 0]})).unwrap();
        let texts = window_texts(&mut panel);
        assert!(!texts.iter().any(|(t, _)| t.starts_with("Paths")), "no job: {texts:?}");
        assert!(has(&texts, "Send"), "{texts:?}");
    }

    /// C18.32: the Placement section: where the artboard puts the cut at first; set against a
    /// corner, the margin too; with Print & Cut, why it can't be moved.
    #[test]
    fn the_window_sets_where_the_cut_goes() {
        let _serial = serial();
        let mut app = app_with_document(300);
        app.run("shape.rectangle", json!({"x": 100, "y": 100, "width": 50, "height": 50})).unwrap();
        let mut panel = window(app);
        set_open(panel.ctx(), true);
        let texts = window_texts(&mut panel);
        assert!(at(&texts, "Placement").top() < at(&texts, "Cutter").top(), "{texts:?}");
        assert!(panel.value("Position").as_deref() == Some("As on Artboard") && !panel.shows("Margin"), "{texts:?}");
        panel.app().run("cutting.settings.set", json!({"jobCorner": "topRight"})).unwrap();
        let texts = window_texts(&mut panel);
        assert!(panel.value("Position").as_deref() == Some("Top Right") && panel.shows("Margin"), "{texts:?}");
        assert!(panel.value("Margin").is_some_and(|v| v.starts_with('5')), "the usual margin: {:?}", panel.value("Margin"));
        panel.app().run("cutting.settings.set", json!({"printAndCut": true})).unwrap();
        let texts = window_texts(&mut panel);
        assert!(has(&texts, "Print & Cut is cut where the registration marks are."), "{texts:?}");
    }

    /// C12.5: a Print & Cut job says so, with how far apart the marks it looks for are.
    #[test]
    fn a_print_and_cut_job_says_so() {
        let _serial = serial();
        let mut app = VectorcraftApp::new(vectorcraft_engine::Session::new(), Default::default());
        let mm = 72.0 / 25.4;
        app.run("file.new", json!({"width": 105.0 * mm, "height": 148.0 * mm})).unwrap();
        app.run("cutting.settings.set", json!({"printAndCut": true, "markInsetMm": 12})).unwrap();
        app.run("cutting.marks.add", json!({})).unwrap();
        app.run("shape.ellipse", json!({"x": 30.0 * mm, "y": 40.0 * mm, "width": 45.0 * mm, "height": 60.0 * mm})).unwrap();
        let mut panel = window(app);
        set_open(panel.ctx(), true);
        let texts = window_texts(&mut panel);
        assert!(has(&texts, "Print & Cut, marks: 81 × 124 mm"), "{texts:?}");
        panel.app().run("cutting.settings.set", json!({"printAndCut": false})).unwrap();
        let texts = window_texts(&mut panel);
        assert!(!texts.iter().any(|(t, _)| t.starts_with("Print & Cut")), "{texts:?}");
    }

    /// C8.1: the test cut's choices show, and say ahead when the test would land on the design.
    #[test]
    fn the_window_offers_a_test_cut() {
        let _serial = serial();
        let mut app = app_with_document(300);
        app.run("shape.rectangle", json!({"x": 0, "y": 0, "width": 100, "height": 100})).unwrap();
        let mut panel = window(app);
        set_open(panel.ctx(), true);
        let texts = window_texts(&mut panel);
        assert!(has(&texts, "Test Cut") && panel.value("Test at").as_deref() == Some("Top Left"), "{texts:?}");
        // C14.8: the tool settings, tuned here, just above the test cut.
        let y = |label: &str| panel.rect(label).top();
        assert!(at(&texts, "Tool Settings").top() < y("Force") && y("Force") < y("Test at") && y("Material") < y("Force"), "{texts:?}");
        // C18.18: Send at the column's foot, after everything that it scrolls.
        // The foot is under the room the column scrolls in: History, the column's last row, is cut off above Send.
        let send = panel.rect_role("Send", Role::BUTTON);
        let scrolled = panel.painted_clips("History");
        assert!(!scrolled.is_empty() && scrolled.iter().all(|clip| clip.bottom() <= send.top()) && panel.in_view("Send"), "{scrolled:?} {send:?}");
        assert!(at(&texts, "Cutter").top() < y("Find Cutters"), "{texts:?}");
        // C14.11: the mirrored cut goes with the material, before the test cut.
        assert!(y("Force") < y("Cut Mirrored") && y("Cut Mirrored") < y("Test at"), "{texts:?}");
        assert!(texts.iter().any(|(t, _)| t.contains("lands on the design")), "{texts:?}");
        crate::panels::set_pstate(panel.ctx(), "cutting-test", TestChoice { corner: 3, ..Default::default() });
        let texts = window_texts(&mut panel);
        assert!(
            panel.value("Test at").as_deref() == Some("Bottom Right") && !texts.iter().any(|(t, _)| t.contains("lands on the design")),
            "{texts:?}"
        );
        assert!(!panel.shows("Setup"), "not cut in groups");
        // C4.6: the origin adjustment, closed at first.
        assert!(has(&texts, "Origin Adjustment") && !panel.shows("Across"), "{texts:?}");
        crate::panels::set_pstate(panel.ctx(), "cutting-origin", true);
        let texts = window_texts(&mut panel);
        assert!(panel.shows("Across") && panel.shows("Down"), "{texts:?}");
        // C4.9: the curve test, closed at first.
        assert!(has(&texts, "Curve Test") && !panel.shows("Cut Curve Test"), "{texts:?}");
        crate::panels::set_pstate(panel.ctx(), "cutting-curves", true);
        let texts = window_texts(&mut panel);
        assert!(panel.shows("Cut Curve Test") && panel.value("Rows").as_deref() == Some("All Three Rows"), "{texts:?}");
        crate::panels::set_pstate(panel.ctx(), "cutting-origin", false);
        panel.app().run("cutting.settings.set", json!({"grouping": "layer"})).unwrap();
        window_texts(&mut panel);
        assert!(panel.shows("Setup"));
    }

    /// C8.6: with several sheets, the window says which is on the mat and moves to the next.
    #[test]
    fn the_window_steps_through_the_sheets() {
        let _serial = serial();
        let mut panel = window(app_with_document(300));
        set_open(panel.ctx(), true);
        assert!(!window_texts(&mut panel).iter().any(|(t, _)| t.starts_with("Sheet ")), "one artboard: no sheets");
        panel.app().run("artboard.new", json!({"name": "Sheet 2"})).unwrap();
        // The sheet buttons hide while a send runs; the machines are the process's, so another
        // test's send may be running.
        let idle = |panel: &Panel| panel.app().session.execute("cutting.status", &json!({})).unwrap()["sending"] != true;
        let texts = window_texts(&mut panel);
        assert!(has(&texts, "Sheet 1 of 2: Artboard 1"), "{texts:?}");
        assert!(!idle(&panel) || panel.shows("Next Sheet"), "{texts:?}");
        panel.app().run("cutting.settings.set", json!({"artboard": 1})).unwrap();
        let texts = window_texts(&mut panel);
        assert!(has(&texts, "Sheet 2 of 2: Sheet 2"), "{texts:?}");
        assert!(!idle(&panel) || panel.shows("Previous Sheet"), "{texts:?}");
    }

    /// C4.8 and C5.3: a simulated cutter is named as one, and a send cut by layer that has paused
    /// before the second says so and offers Continue, then finishes. The only test here that
    /// installs machines.
    #[test]
    fn a_send_pauses_continues_and_finishes() {
        let _serial = serial();
        let quick = SimulatedMachine {
            info: vectorcraft_cutter::DeviceInfo {
                id: format!("{SIMULATED_ID_PREFIX}quick"),
                vendor_id: vectorcraft_cutter_silhouette::VENDOR_ID,
                product_id: 0x1137,
                name: "Simulated cutter".into(),
            },
            behaviour: Behaviour {
                query: vec![0x1B, 0x05],
                ready: b"0".to_vec(),
                moving: b"1".to_vec(),
                busy_per_write: Duration::ZERO,
                busy_per_byte: Duration::ZERO,
                // C4.16: nothing outside the cut area.
                answers: vec![(b"@\x03".to_vec(), b"    0\x03".to_vec())],
                replies: vec![(vec![0x1B, 0x15], b"2,0\x03".to_vec())],
            },
            sent: Sent::default(),
        };
        vectorcraft_cutter::registry::install(Some(Arc::new(quick)));
        let mut app = app_with_two_layers();
        app.run("cutting.group.set", json!({"group": "Gold", "material": "Cardstock"})).unwrap();
        let mut panel = window(app);
        set_open(panel.ctx(), true);
        let texts = window_texts(&mut panel);
        assert!(has(&texts, "Cameo 4 (simulated)"), "{texts:?}");
        // C10.3: what is fitted, asked once the machine is found (the registry is shared with
        // other tests: a send of theirs running makes it say so instead); a tool the job needs
        // that isn't fitted is said without asking again.
        if !texts.iter().any(|(t, _)| t.contains("a send is running")) {
            assert!(has(&texts, "Holder 1: AutoBlade · Holder 2: empty") && panel.shows("Check Tools"), "{texts:?}");
            panel.app().run("cutting.settings.set", json!({"operations": {"cut": {"tool": "kraft3"}}})).unwrap();
            let texts = window_texts(&mut panel);
            assert!(has(&texts, "The cut uses the Kraft 3 mm in holder 2, but holder 2 is empty"), "{texts:?}");
            panel.app().run("cutting.settings.set", json!({"operations": {"cut": {"tool": null}}})).unwrap();
        }
        panel.app().run("cutting.send", json!({})).unwrap();
        let wait_for = |panel: &Panel, key: &str| {
            let mut looked = 0;
            while panel.app().session.execute("cutting.status", &json!({})).unwrap()[key].is_null() {
                looked += 1;
                assert!(looked < 500, "the status never had {key}");
                std::thread::sleep(Duration::from_millis(10));
            }
        };
        wait_for(&panel, "waitingFor");
        let texts = window_texts(&mut panel);
        assert!(texts.iter().any(|(t, _)| t.starts_with("Paused before Gold. Load Cardstock, then Continue.")), "{texts:?}");
        assert!(panel.shows("Continue") && panel.shows("Cancel"), "{texts:?}");
        panel.app().run("cutting.continue", json!({})).unwrap();
        wait_for(&panel, "outcome");
        let texts = window_texts(&mut panel);
        assert!(has(&texts, "Sent."), "{texts:?}");
        // C8.4: the send is in the history, with what it was cut with and how it ended.
        crate::panels::set_pstate(panel.ctx(), "cutting-history", true);
        let texts = window_texts(&mut panel);
        assert!(texts.iter().any(|(t, _)| t.starts_with("no material · cut")), "{texts:?}");
        assert!(panel.shows("Use Settings") && panel.shows("Clear History"), "{texts:?}");
        // C8.8: and can be sent again, from this document.
        assert!(panel.shows("Send Again"), "{texts:?}");
        vectorcraft_cutter::registry::install(None);
    }

    /// C14.12: Send asks whether to cut mirrored only with a material cut from the back, and never
    /// with Print & Cut; Cut Mirrored and As Is set the switch before the send, Cancel sends nothing.
    #[test]
    fn a_material_cut_from_the_back_asks_whether_to_mirror() {
        let _serial = serial();
        let mut app = app_with_document(300);
        app.run("cutting.material.apply", json!({"name": "Vinyl"})).unwrap();
        assert_eq!(from_the_back(&mut app), None, "plain vinyl doesn't ask");
        app.run("cutting.material.apply", json!({"name": "Heat Transfer Vinyl"})).unwrap();
        assert_eq!(from_the_back(&mut app).as_deref(), Some("Heat Transfer Vinyl"));
        app.run("cutting.settings.set", json!({"printAndCut": true})).unwrap();
        assert_eq!(from_the_back(&mut app), None, "Print & Cut is never cut mirrored");
        app.run("cutting.settings.set", json!({"printAndCut": false})).unwrap();

        // The dialog shows while the question is open, with the material's name.
        let machines = |panel: &Panel| crate::panels::pstate::<Machines>(panel.ctx(), "cutting-machines");
        let mut panel = Panel::showing(app, ask_mirror_dialog);
        panel.room(vec2(800.0, 600.0));
        let asking = Machines { ask_mirror: Some(("no-such-device".into(), "Heat Transfer Vinyl".into())), ..Default::default() };
        crate::panels::set_pstate(panel.ctx(), "cutting-machines", asking);
        let texts = window_texts(&mut panel);
        for label in ["Cut mirrored?", "Cut Mirrored", "As Is", "Cancel"] {
            assert!(has(&texts, label), "{label}: {texts:?}");
        }
        assert!(texts.iter().any(|(t, _)| t.starts_with("Heat Transfer Vinyl:")), "{texts:?}");
        assert!(machines(&panel).ask_mirror.is_some(), "still asking");

        // Enter is Cut Mirrored: the switch set, the send tried (to a device that isn't there).
        panel.app().run("cutting.settings.set", json!({"mirror": false})).unwrap();
        panel.key(egui::Key::Enter, egui::Modifiers::NONE);
        let m = machines(&panel);
        assert!(m.ask_mirror.is_none());
        let settings = panel.app().session.execute("cutting.settings.get", &json!({})).unwrap();
        assert_eq!(settings["settings"]["mirror"], json!(true));
        assert!(m.note.as_ref().is_some_and(|(bad, _)| *bad), "the send was tried: {:?}", m.note);
    }
}
