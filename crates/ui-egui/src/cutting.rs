//! Fork: what the Cutting panel and the canvas share (`docs/cutting/ARCHITECTURE.md`). The cut
//! job (and the blade's run through it) is made from the active document again only when the
//! document changes (a new document value: an edit, an undo, a settings change), not each frame
//! and not when the selection does. It is kept in the egui context's memory, with the document
//! it was made from, as is the playback of the run (C3.7).

// C18.23: material calibration.
mod calibrate;
pub(crate) mod send_window;

use std::sync::Arc;

use craft::behavior::dock::{Column, DockEdge, Group, Node, Workspace};
use craft::ui::buttons::Button;
use craft::ui::contract::{Bind, Props as _, Show as _, ShowContainer as _};
use craft::ui::display::{Shade, Text};
use craft::ui::layout_components::Row;
use craft::ui::value_drag::Slider;
use vectorcraft_cutjob::{CutJob, JobStats, Simulation};
use vectorcraft_doc::Document;

use crate::VectorcraftApp;

/// C1.5: the repository the fork's build takes its updates from (`UPDATE_APP.repo`). Its only
/// release is the `windows-latest` pre-release, which the updater skips, so the fork build
/// offers no update rather than upstream's, which would replace it with an app without cutting.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) const UPDATE_REPO: &str = "ktand/vectorcraft";

/// The cutting workspace's View menu items that the app runs itself and that can be steps of an
/// action, as upstream's show and hide items are (`menus::entries::plays_in_app`).
pub(crate) const UI_STEP_COMMANDS: [&str; 3] = ["view.cutting", TOOLPATHS_COMMAND, CUT_BORDER_COMMAND];

/// Cutting commands with no menu item that a key press can't run with no params: each reads the
/// file its panel's button asks for. The Keyboard Shortcuts editor leaves them out, as it does
/// upstream's library loaders (`shortcut_editor::needs_a_value`).
pub(crate) const NEEDS_A_PARAM: [&str; 2] = ["cutting.material.import", "cutting.papercraft"];

/// A document's cut job, its stats and the blade's run through it.
pub(crate) struct Made {
    pub job: CutJob,
    pub stats: JobStats,
    pub sim: Simulation,
    /// How far the job was moved to lie against a corner of the mat (C18.32), mm; the canvas
    /// takes it back off to draw the toolpaths over the art (C18.33).
    pub moved_mm: [f64; 2],
}

/// The job, or why the document makes none.
pub(crate) type JobResult = Result<Made, String>;

#[derive(Clone)]
struct Cached {
    uid: u64,
    /// Held, so the comparison below can't be fooled by a new document at a freed one's address.
    doc: Arc<Document>,
    job: Arc<JobResult>,
}

/// The Cutting workspace's panels (C7.2): the dock's main column keeps Properties · Layers ·
/// Libraries (Layers in front: a cut by layer is set up there) and gains the cutting panels below
/// it, taken out of the icon column: Cut Settings, in the height Layers leaves. Each feature's
/// panel (C14.9) is an icon of its own in a column of icons beside it, opened with a click, as
/// the cutting apps keep theirs, in [`crate::panels::cutting::PANELS`]' order: the mat, what
/// shapes the cut (contour to puzzle), then what lays it on the mat (tiles to Print & Cut).
pub(crate) fn workspace(tools_steps: u16) -> Workspace<String> {
    let base = crate::panel_docking::builtin_workspace(&["layers"], tools_steps);
    let mut layout = base.layout().clone();
    let ours = crate::panels::cutting::PANELS;
    let Some(columns) = layout.root.as_mut().and_then(end_dock) else { return base };
    for column in columns.iter_mut() {
        for group in &mut column.groups {
            group.panels.retain(|p| !ours.contains(&p.as_str()));
            group.active = group.active.min(group.panels.len().saturating_sub(1));
        }
        column.groups.retain(|g| !g.panels.is_empty());
    }
    columns.retain(|c| !c.groups.is_empty());
    let Some((settings, features)) = ours.split_first() else { return base };
    let Some(main) = columns.first_mut() else { return base };
    if let Some(tabs) = main.groups.first_mut() {
        tabs.height = Some(LAYERS_HEIGHT);
    }
    main.groups.push(Group::new(vec![(*settings).to_string()], 0));
    let icons = Column::new(features.iter().map(|p| Group::new(vec![(*p).to_string()], 0)).collect()).with_iconic(true);
    columns.insert(1, icons);
    Workspace::new(layout)
}

/// The columns of the dock at the window's end edge, where the panels are.
fn end_dock(node: &mut Node<String>) -> Option<&mut Vec<Column<String>>> {
    match node {
        Node::Dock { side: DockEdge::End, columns, .. } => Some(columns),
        Node::Split { first, second, .. } => end_dock(second).or_else(|| end_dock(first)),
        _ => None,
    }
}

/// The height Layers starts at in the Cutting workspace, points: about five rows.
const LAYERS_HEIGHT: f32 = 240.0;

fn key() -> egui::Id {
    egui::Id::unique("cutting-job")
}

/// The active document's cut job (`None`: no document).
pub(crate) fn job(app: &VectorcraftApp, ctx: &egui::Context) -> Option<Arc<JobResult>> {
    let st = app.session.active()?;
    if let Some(c) = ctx.data(|d| d.get_temp::<Cached>(key()))
        && c.uid == st.uid
        && Arc::ptr_eq(&c.doc, &st.doc)
    {
        return Some(c.job);
    }
    let job = Arc::new(
        vectorcraft_cutting::build_job_placed(&st.doc)
            .map(|(job, moved_mm)| {
                let stats = job.stats();
                let sim = Simulation::new(&job);
                Made { job, stats, sim, moved_mm }
            })
            .map_err(|e| e.to_string()),
    );
    ctx.data_mut(|d| d.insert_temp(key(), Cached { uid: st.uid, doc: st.doc.clone(), job: job.clone() }));
    Some(job)
}

fn toolpaths_key() -> egui::Id {
    egui::Id::unique("cutting-hide-toolpaths")
}

/// Whether the cutting view draws the job's toolpaths over the mat (the Cutting panel's switch).
pub(crate) fn shows_toolpaths(ctx: &egui::Context) -> bool {
    !ctx.data(|d| d.get_temp::<bool>(toolpaths_key())).unwrap_or(false)
}

pub(crate) fn set_shows_toolpaths(ctx: &egui::Context, on: bool) {
    ctx.data_mut(|d| d.insert_temp(toolpaths_key(), !on));
}

/// View › Show Toolpaths (C9.1; was a switch in the Cutting Mat panel).
pub(crate) const TOOLPATHS_COMMAND: &str = "view.cutting.toolpaths";

/// [`TOOLPATHS_COMMAND`]: shows or hides the toolpaths.
pub(crate) fn toggle_toolpaths(app: &mut VectorcraftApp) -> Result<serde_json::Value, String> {
    let ctx = app.ui_ctx.clone().ok_or("the app hasn't drawn a frame yet")?;
    set_shows_toolpaths(&ctx, !shows_toolpaths(&ctx));
    Ok(serde_json::Value::Null)
}

fn cut_border_key() -> egui::Id {
    egui::Id::unique("cutting-hide-cut-border")
}

/// Whether Cutting View draws the cut border (C14.1): on until it is switched off.
pub(crate) fn shows_cut_border(ctx: &egui::Context) -> bool {
    !ctx.data(|d| d.get_temp::<bool>(cut_border_key())).unwrap_or(false)
}

pub(crate) fn set_shows_cut_border(ctx: &egui::Context, on: bool) {
    ctx.data_mut(|d| d.insert_temp(cut_border_key(), !on));
}

/// View › Show Cut Border (C14.1).
pub(crate) const CUT_BORDER_COMMAND: &str = "view.cutting.cutBorder";

/// [`CUT_BORDER_COMMAND`]: shows or hides the cut border.
pub(crate) fn toggle_cut_border(app: &mut VectorcraftApp) -> Result<serde_json::Value, String> {
    let ctx = app.ui_ctx.clone().ok_or("the app hasn't drawn a frame yet")?;
    set_shows_cut_border(&ctx, !shows_cut_border(&ctx));
    Ok(serde_json::Value::Null)
}

/// Playback runs this many times faster than the machine is estimated to.
pub(crate) const SPEEDUP: f64 = 10.0;

/// The playback of the blade's run (the Cutting panel's controls; the canvas draws it).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Playback {
    /// How far along the run, mm; `None`: not played back (the whole job shows).
    pub mm: Option<f64>,
    pub playing: bool,
    /// The frame time it was last moved on at (s).
    pub last: f64,
}

fn playback_key() -> egui::Id {
    egui::Id::unique("cutting-playback")
}

pub(crate) fn playback(ctx: &egui::Context) -> Playback {
    ctx.data(|d| d.get_temp::<Playback>(playback_key())).unwrap_or_default()
}

pub(crate) fn set_playback(ctx: &egui::Context, p: Playback) {
    ctx.data_mut(|d| d.insert_temp(playback_key(), p));
}

/// Moves a playing playback on by the time since the last frame, [`SPEEDUP`] times the
/// machine's estimated pace; it stops at the end. Asks for the next frame while it plays.
pub(crate) fn tick(ctx: &egui::Context, sim: &Simulation) -> Playback {
    let mut p = playback(ctx);
    let now = ctx.input(|i| i.time);
    if p.playing {
        let pace = if sim.total_seconds > 0.0 { sim.total_mm / sim.total_seconds } else { 0.0 };
        let dt = (now - p.last).clamp(0.0, 0.25);
        let mm = (p.mm.unwrap_or(0.0) + dt * pace * SPEEDUP).min(sim.total_mm);
        p.mm = Some(mm);
        if mm >= sim.total_mm {
            p.playing = false;
        }
        ctx.request_repaint();
    }
    p.last = now;
    set_playback(ctx, p);
    p
}

/// Play the blade's run, step from path to path, or scrub along it (C3.7): the Send window's
/// controls under its preview, and (`compact`, one row) the bar over the canvas in Cutting View
/// (C7.3), only its buttons there until the run is played or stepped (C9.1: it sits over the
/// art). Both move the one playback the canvas and the preview draw.
pub(crate) fn playback_controls(ui: &mut egui::Ui, sim: &Simulation, compact: bool) {
    let ctx = ui.ctx().clone();
    let mut p = playback(&ctx);
    let total = sim.total_mm;
    let at = p.mm.unwrap_or(total);
    let starts = sim.path_starts_mm();
    let pressed = |ui: &mut egui::Ui, label: &str| Button::new(label.to_string()).show(ui).clicked();
    let buttons = |ui: &mut egui::Ui, p: &mut Playback| {
        let play = if p.playing { tl!("Pause") } else { tl!("Play") };
        if pressed(ui, play) {
            // Playing from the end starts again.
            let from = if at >= total { 0.0 } else { at };
            *p = Playback { mm: Some(from), playing: !p.playing, last: ctx.input(|i| i.time) };
        }
        if pressed(ui, tl!("Previous")) {
            let prev = starts.iter().rev().find(|s| **s < at - 1e-6).copied().unwrap_or(0.0);
            *p = Playback { mm: Some(prev), playing: false, ..*p };
        }
        if pressed(ui, tl!("Next")) {
            let next = starts.iter().find(|s| **s > at + 1e-6).copied().unwrap_or(total);
            *p = Playback { mm: Some(next), playing: false, ..*p };
        }
        if p.mm.is_some() && pressed(ui, tl!("Done")) {
            *p = Playback::default();
        }
    };
    let slider = |ui: &mut egui::Ui, p: &mut Playback| {
        let v = p.mm.unwrap_or(total);
        let slid =
            Slider::new(Bind::given(v), 0.0..=total.max(f64::MIN_POSITIVE)).label(tl!("Position in the cut")).id_salt("cutting-playback").show(ui);
        if let Some(to) = slid.events.value().copied().filter(|to| (to - v).abs() > 1e-9) {
            *p = Playback { mm: Some(to), playing: false, ..*p };
        }
    };
    if compact {
        Row::new().show(ui, |ui, _| {
            buttons(ui, &mut p);
            if p.mm.is_some() {
                slider(ui, &mut p);
                playback_label(ui, sim, &p);
            }
        });
    } else {
        Row::new().wrap(true).show(ui, |ui, _| buttons(ui, &mut p));
        slider(ui, &mut p);
        playback_label(ui, sim, &p);
    }
    set_playback(&ctx, p);
}

/// How far the playback is: seconds of the machine's, and the path the blade is on.
fn playback_label(ui: &mut egui::Ui, sim: &Simulation, p: &Playback) {
    let blade = sim.at_mm(p.mm.unwrap_or(sim.total_mm));
    let path = blade.path.map_or(String::new(), |i| format!(" · {} {}", tl!("path"), i + 1));
    Text::new(format!("{:.0} / {:.0} s{path} (×{SPEEDUP})", blade.done_seconds, sim.total_seconds)).shade(Shade::Muted).show(ui);
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod update_tests {
    /// C1.5: a merge from upstream that brings back its repository fails here.
    #[test]
    fn the_fork_updates_only_from_the_fork() {
        assert_eq!(crate::UPDATE_APP.repo, "ktand/vectorcraft");
        assert!(crate::UPDATE_APP.releases_url().starts_with("https://github.com/ktand/vectorcraft/"));
    }
}
