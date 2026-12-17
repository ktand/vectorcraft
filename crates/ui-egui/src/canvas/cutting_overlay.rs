//! Fork: View › Cutting View (`docs/cutting/ARCHITECTURE.md`): the cutting mat where the
//! document's cutting settings lay the artboard on it.
//!
//! [`mat_plate`] draws the mat as the physical object, behind the artboards and the art (C2.7): a
//! grey plate with rounded corners reaching past the grid by the mat's margin, the grid printed
//! on it (inches on an imperial mat, numbered each inch; 10 mm on others, numbered each 50 mm),
//! ruler ticks down the right edge, the feed arrow at the top (the edge the machine takes first)
//! and the mat's size in a corner. No maker's logo: the mat is drawn, not copied. Lines and
//! numbers closer than a few pixels are left out.
//!
//! [`cutting_overlay`] draws over the art what the art mustn't hide: the cut area where it is
//! smaller than the mat, the origin, the artboard in a warning colour when the cut area doesn't
//! hold it, and the cut job's toolpaths in cutting order ([`toolpaths`]; the Cutting panel's Show
//! Toolpaths) with its playback, from the job `crate::cutting` keeps for the document.

use vectorcraft_cutjob::RectMm;
use vectorcraft_cutting::placement::{self, MM_PER_PT, Placement};

use craft::behavior::CanvasView;
use craft::behavior::overlay::{Align, Side};
use craft::ui::bars::{Bar, BarKind};
use craft::ui::canvas::CanvasSpace;
use craft::ui::contract::overlay::{Anchor, Dismiss, Outside, Overlay, Place};
use craft::ui::contract::{Bind, ShowContainer as _};
use craft::ui::popover::Popover;
use craft::ui::runtime::env::Env;
use craft::ui::style::{StyleCx, SurfaceKind};
use craft_geom::Point;
use egui::{Color32, Pos2, Shape, Stroke, Ui, vec2};

use crate::VectorcraftApp;

/// The theme's colours the overlay draws in.
#[derive(Clone, Copy)]
struct Colors {
    /// The cut area and the origin.
    accent: Color32,
    /// What is wrong: the cut border, an artboard off the mat.
    warn: Color32,
    /// The blade's travel and the hatching.
    dim: Color32,
    /// A cut's toolpath.
    cut: Color32,
    /// A score's toolpath (dashed too).
    score: Color32,
    /// What the playback has cut, and the blade.
    done: Color32,
}

impl Colors {
    fn of(ui: &Ui) -> Self {
        let env = Env::of(ui);
        let cx = StyleCx::of_env(ui.ctx(), &env);
        let c = &env.tokens.color;
        Colors {
            accent: cx.color(c.overlay.line).egui(),
            warn: cx.color(c.status.bad.solid).egui(),
            dim: cx.color(c.text.muted).egui(),
            cut: cx.color(c.overlay.line).egui(),
            score: cx.color(c.overlay.guide).egui(),
            done: cx.color(c.overlay.guide_selected).egui(),
        }
    }
}

/// Runs `draw` under the art: in the canvas's picture, where there is one.
fn under_art(ui: &mut Ui, space: &CanvasSpace, draw: impl FnOnce(&mut Ui)) {
    match space.picture_slot() {
        Some(slot) => super::paint_into(ui, slot, draw),
        None => draw(ui),
    }
}

/// What Cutting View draws under the art (the canvas's hook after the artboards): the mat, the
/// artboards' paper over it, and on the paper the areas Print & Cut keeps clear, hatched, and the
/// cut border (C14.1: under the art, as the maker's software draws them, so the marks and any art
/// there show whole).
///
/// C18.35: the mat is drawn after the artboards, not before. The canvas's pasteboard fills the
/// area round the artboards into the same picture slot, and a mat drawn before it was covered. The
/// paper is drawn again over the mat so the mat stays behind the artboards.
pub(super) fn on_paper(app: &VectorcraftApp, ui: &mut Ui, space: &CanvasSpace) {
    if !app.ui.view.cutting {
        return;
    }
    let Some(pl) = placed(app) else { return };
    let t = Colors::of(ui);
    let xf = &space.view;
    under_art(ui, space, |ui| {
        mat_plate(app, ui.painter(), xf);
        papers(app, ui.painter(), xf);
        paper_marks(app, ui.painter(), xf, &pl, &t);
    });
}

/// The paper of each artboard, over the mat. Not with the transparency grid on the artboards: the
/// mat shows through them there.
fn papers(app: &VectorcraftApp, painter: &egui::Painter, xf: &CanvasView) {
    let Some(st) = app.session.active() else { return };
    if !super::artboards::shows_artboards(app) || super::artboards::shows_transparency_grid(st) {
        return;
    }
    let paper = super::artboards::paper_color(&st.doc.setup);
    for ab in &st.doc.artboards {
        let r = ab.rect;
        let quad = [(r.x0, r.y0), (r.x1, r.y0), (r.x1, r.y1), (r.x0, r.y1)].map(|(x, y)| xf.to_screen(Point::new(x, y)));
        painter.add(Shape::convex_polygon(quad.to_vec(), super::artboards::artboard_paper(ab, paper), Stroke::NONE));
    }
}

/// [`on_paper`]'s drawing.
fn paper_marks(app: &VectorcraftApp, painter: &egui::Painter, xf: &CanvasView, pl: &Placement, t: &Colors) {
    let to_doc = pl.mat_to_doc();
    let screen = |x: f64, y: f64| xf.to_screen(to_doc * Point::new(x, y));
    let ring = |r: RectMm| {
        let q = [screen(r.x0, r.y0), screen(r.x1, r.y0), screen(r.x1, r.y1), screen(r.x0, r.y1)];
        q.iter().chain(q.first()).copied().collect::<Vec<Pos2>>()
    };
    no_go(app, painter, pl, &screen, t);
    // Under the art too, so the marks drawn along it show over it.
    cut_border(app, painter, pl, &ring, t);
}

/// What Cutting View draws over the art (the canvas's hook): the job's overlay and the
/// playback bar.
pub(super) fn over(app: &VectorcraftApp, ui: &mut Ui, space: &CanvasSpace) {
    if app.ui.view.cutting {
        let t = Colors::of(ui);
        cutting_overlay(app, ui.painter(), &space.view, &t);
        playback_bar(app, ui, space);
    }
}

/// Grid lines closer than this on screen are left out, px.
const MIN_GAP_PX: f64 = 6.0;
/// Numbers need this much room between them, px.
const LABEL_GAP_PX: f64 = 28.0;
/// Ticks closer than this are left out, px.
const MIN_TICK_GAP_PX: f64 = 4.0;
/// How far the origin's unit sits off the corner, px.
const LABEL_OUT_PX: f32 = 4.0;
/// Most lines one grid direction draws (a 3 m mat at 5 mm ticks is 600).
const MAX_LINES: usize = 800;
/// The plate's corner radius, mm.
const CORNER_MM: f64 = 5.0;
/// The mat as the physical object is grey in every brightness: its plastic, its edge, and what
/// is printed on it.
const PLATE: Color32 = Color32::from_gray(158);
const PLATE_EDGE: Color32 = Color32::from_gray(112);
const PRINT: Color32 = Color32::from_gray(58);

/// The mm positions `step` apart strictly inside `0..len`.
fn ticks(len: f64, step: f64) -> impl Iterator<Item = f64> {
    // Less a hair: 304.8 / 25.4 is a little over 12 in floating point, and the edge isn't inside.
    let n = if len.is_finite() && step > 0.0 { ((len / step - 1e-9).ceil() as usize).saturating_sub(1).min(MAX_LINES) } else { 0 };
    (1..=n).map(move |i| i as f64 * step)
}

/// Where the active document lies on its mat.
fn placed(app: &VectorcraftApp) -> Option<Placement> {
    let st = app.session.active()?;
    placement::place(&vectorcraft_cutting::settings(&st.doc), &st.doc)
}

/// Where the canvas draws the job's toolpaths: mat mm back to the document over the art they cut.
/// A mirrored job (C14.7: Print & Cut never is) goes back through the mirrored placement it was
/// laid on the mat with, so its lines lie on the art rather than flipped across the artboard; a job
/// moved `moved_mm` into a corner of the mat (C18.32) is moved back first (C18.33). The Send
/// window's preview shows both as the material lies.
pub(crate) fn toolpaths_to_doc(app: &VectorcraftApp, pl: &Placement, moved_mm: [f64; 2]) -> craft_geom::Affine {
    let mirrored = app.session.active().is_some_and(|st| {
        let s = vectorcraft_cutting::settings(&st.doc);
        s.mirror && !s.print_and_cut
    });
    let to_doc = if mirrored { pl.mirrored().mat_to_doc() } else { pl.mat_to_doc() };
    let [dx, dy] = moved_mm;
    if dx.is_finite() && dy.is_finite() { to_doc * craft_geom::Affine::translate((-dx, -dy)) } else { to_doc }
}

/// The canvas's note of the corner a job is moved into; none where the artboard decides.
fn corner_note(c: vectorcraft_cutjob::JobCorner) -> Option<&'static str> {
    use vectorcraft_cutjob::JobCorner;
    match c {
        JobCorner::Artboard => None,
        JobCorner::TopLeft => Some("Cut into the top left corner: see Send to Cutter"),
        JobCorner::TopRight => Some("Cut into the top right corner: see Send to Cutter"),
        JobCorner::BottomLeft => Some("Cut into the bottom left corner: see Send to Cutter"),
        JobCorner::BottomRight => Some("Cut into the bottom right corner: see Send to Cutter"),
    }
}

/// `n` mm in the mat's own unit, as printed on it.
fn printed(n: f64, inch: bool) -> String {
    let v = if inch { n / 25.4 } else { n };
    format!("{}", (v * 100.0).round() / 100.0)
}

/// The mat as the physical object, behind the art (C2.7).
fn mat_plate(app: &VectorcraftApp, p: &egui::Painter, xf: &CanvasView) {
    let Some(pl) = placed(app) else { return };
    let to_doc = pl.mat_to_doc();
    let screen = |x: f64, y: f64| xf.to_screen(to_doc * Point::new(x, y));
    let [w, h] = pl.mat.size_mm;
    let [ml, mt, mr, mb] = pl.mat.plate_margin_mm;
    let inch = pl.mat.inch_grid;
    let px_per_mm = xf.zoom / MM_PER_PT;

    // The plate: a rounded rectangle, convex on screen however the mat and the view are turned.
    let (x0, y0, x1, y1) = (-ml, -mt, w + mr, h + mb);
    let r = CORNER_MM.min((x1 - x0) / 2.0).min((y1 - y0) / 2.0).max(0.0);
    let mut plate = Vec::with_capacity(28);
    for (cx, cy, from) in [(x1 - r, y0 + r, -90.0f64), (x1 - r, y1 - r, 0.0), (x0 + r, y1 - r, 90.0), (x0 + r, y0 + r, 180.0)] {
        for k in 0..=6 {
            let a = (from + 15.0 * f64::from(k)).to_radians();
            plate.push(screen(cx + r * a.cos(), cy + r * a.sin()));
        }
    }
    p.add(Shape::convex_polygon(plate, PLATE, Stroke::new(1.0, PLATE_EDGE)));

    // The grid, its border, and its numbers along the top and left, inside.
    let unit = if inch { 25.4 } else { 10.0 };
    let line = Stroke::new(1.0, PRINT);
    if unit * px_per_mm >= MIN_GAP_PX {
        for x in ticks(w, unit) {
            p.line_segment([screen(x, 0.0), screen(x, h)], line);
        }
        for y in ticks(h, unit) {
            p.line_segment([screen(0.0, y), screen(w, y)], line);
        }
    }
    let border = [screen(0.0, 0.0), screen(w, 0.0), screen(w, h), screen(0.0, h), screen(0.0, 0.0)];
    p.add(Shape::line(border.to_vec(), Stroke::new(1.0, PRINT)));
    let font = egui::FontId::proportional(9.0);
    let mut every = if inch { 25.4 } else { 50.0 };
    while every * px_per_mm < LABEL_GAP_PX && every < 10_000.0 {
        every *= 2.0;
    }
    if every * px_per_mm >= LABEL_GAP_PX {
        let cut = pl.mat.cut_area_mm;
        for x in ticks(w, every) {
            p.text(screen(x, 0.0) + vec2(-2.0, 2.0), egui::Align2::RIGHT_TOP, printed(x - cut.x0, inch), font.clone(), PRINT);
        }
        for y in ticks(h, every) {
            p.text(screen(0.0, y) + vec2(2.0, -2.0), egui::Align2::LEFT_BOTTOM, printed(y - cut.y0, inch), font.clone(), PRINT);
        }
    }

    // Ruler ticks down the right edge: quarters of an inch, or every 5 mm, longer at each unit.
    let tick = if inch { 25.4 / 4.0 } else { 5.0 };
    if tick * px_per_mm >= MIN_TICK_GAP_PX {
        let per_unit = if inch { 4 } else { 2 };
        for (i, y) in ticks(h, tick).enumerate() {
            let n = i + 1;
            let len = if n % per_unit == 0 {
                4.0
            } else if inch && n % 2 == 0 {
                2.5
            } else {
                1.5
            };
            p.line_segment([screen(w, y), screen(w - len, y)], Stroke::new(0.75, PRINT));
        }
    }

    // The feed arrow, in the top margin's middle, pointing at the machine.
    if mt * px_per_mm >= 8.0 {
        let (cx, top, base) = (w / 2.0, -mt * 0.85, -mt * 0.45);
        let half = mt * 0.35;
        p.add(Shape::convex_polygon(vec![screen(cx, top), screen(cx + half, base), screen(cx - half, base)], PRINT, Stroke::NONE));
        let (stem, stem_end) = (half * 0.45, -mt * 0.15);
        let shaft = vec![screen(cx - stem, base), screen(cx + stem, base), screen(cx + stem, stem_end), screen(cx - stem, stem_end)];
        p.add(Shape::convex_polygon(shaft, PRINT, Stroke::NONE));
    }

    // Its size, in the bottom margin's right-hand corner (where a maker prints its name).
    if mb * px_per_mm >= 10.0 {
        let size = if inch {
            format!("{} × {} in", printed(w, true), printed(h, true))
        } else {
            format!("{} × {} mm", printed(w, false), printed(h, false))
        };
        p.text(screen(w, h + mb / 2.0) + vec2(-2.0, 0.0), egui::Align2::RIGHT_CENTER, size, egui::FontId::proportional(10.0), PRINT);
    }
}

/// What the art mustn't hide: drawn over it.
fn cutting_overlay(app: &VectorcraftApp, p: &egui::Painter, xf: &CanvasView, t: &Colors) {
    let Some(pl) = placed(app) else { return };
    let to_doc = pl.mat_to_doc();
    let screen = |x: f64, y: f64| xf.to_screen(to_doc * Point::new(x, y));
    let ring = |r: RectMm| {
        let q = [screen(r.x0, r.y0), screen(r.x1, r.y0), screen(r.x1, r.y1), screen(r.x0, r.y1)];
        q.iter().chain(q.first()).copied().collect::<Vec<Pos2>>()
    };
    let [w, h] = pl.mat.size_mm;
    let px_per_mm = xf.zoom / MM_PER_PT;
    let cut = pl.mat.cut_area_mm;
    // The cut area, dashed, when the cut border (which shows it) is off.
    if cut != (RectMm { x0: 0.0, y0: 0.0, x1: w, y1: h }) && !crate::cutting::shows_cut_border(p.ctx()) {
        p.extend(Shape::dashed_line(&ring(cut), Stroke::new(1.0, t.accent), 5.0, 3.0));
    }
    if crate::cutting::shows_toolpaths(p.ctx())
        && let Some(job) = crate::cutting::job(app, p.ctx())
        && let Ok(made) = &*job
    {
        // Over the art they cut: a mirrored job (C14.7) is mapped back through the mirrored
        // placement, so the canvas shows the toolpaths where the art is, not flipped. The Send
        // window's preview shows them as the material lies.
        let art_to_doc = toolpaths_to_doc(app, &pl, made.moved_mm);
        let on_art = |x: f64, y: f64| xf.to_screen(art_to_doc * Point::new(x, y));
        toolpaths(p, &made.job, &on_art, t);
        if let Some(mm) = crate::cutting::tick(p.ctx(), &made.sim).mm {
            playback(p, &made.sim, mm, &on_art, t);
        }
    }
    // The origin: a corner mark, and the unit the mat is numbered in off the corner's diagonal.
    let font = egui::FontId::proportional(10.0);
    let o = screen(cut.x0, cut.y0);
    let arm = 12.0 / px_per_mm;
    let marks = [screen(cut.x0 + arm, cut.y0), o, screen(cut.x0, cut.y0 + arm)];
    p.add(Shape::line(marks.to_vec(), Stroke::new(2.0, t.accent)));
    let d = (o - screen(cut.x0 + 1.0, cut.y0 + 1.0)).normalized();
    let unit = if pl.mat.inch_grid { "in" } else { "mm" };
    p.text(o + d * LABEL_OUT_PX, egui::Align2::RIGHT_BOTTOM, unit, font.clone(), t.accent);

    // C18.33: the toolpaths are drawn over the art, so say where the cut really goes.
    if let Some(corner) = app.session.active().map(|st| vectorcraft_cutting::settings(&st.doc)).filter(|s| !s.print_and_cut).map(|s| s.job_corner)
        && let Some(name) = corner_note(corner)
    {
        let a = pl.artboard_mm;
        let at = screen(a.x0, a.y1);
        p.text(at + vec2(4.0, -4.0), egui::Align2::LEFT_BOTTOM, crate::i18n::t(name), font.clone(), t.accent);
    }
    if !pl.fits() {
        let a = ring(pl.artboard_mm);
        p.add(Shape::line(a.clone(), Stroke::new(2.0, t.warn)));
        if let Some(top) = a.first() {
            p.text(*top + vec2(4.0, 4.0), egui::Align2::LEFT_TOP, crate::i18n::t("Off the mat"), font, t.warn);
        }
    }
}

/// The size [`preview`] fills at most `width` wide and `max_height` high: the plate's proportions.
pub(crate) fn preview_size(app: &VectorcraftApp, width: f32, max_height: f32) -> egui::Vec2 {
    let Some(pl) = placed(app) else { return egui::vec2(width, width) };
    let [w, h] = pl.mat.size_mm;
    let [ml, mt, mr, mb] = pl.mat.plate_margin_mm;
    let (full_w, full_h) = (w + ml + mr, h + mt + mb);
    let aspect = if full_w > 0.0 && full_h.is_finite() { (full_h / full_w) as f32 } else { 1.0 };
    // Not clamp: in a short window max_height can be below width * 0.25, and clamp panics then.
    let height = (width * aspect).max(width * 0.25).min(max_height).max(1.0);
    egui::vec2((height / aspect).min(width), height)
}

/// The playback bar (C7.3): in Cutting View with the toolpaths shown, the blade's run played,
/// stepped and scrubbed from a bar at the foot of the canvas, so the cutting order can be checked
/// while editing. It moves the same playback as the Send window's.
fn playback_bar(app: &VectorcraftApp, ui: &mut Ui, space: &CanvasSpace) {
    let ctx = ui.ctx().clone();
    if !crate::cutting::shows_toolpaths(&ctx) {
        return;
    }
    let Some(job) = crate::cutting::job(app, &ctx) else { return };
    let Ok(made) = &*job else { return };
    if made.job.paths.is_empty() {
        return;
    }
    let area = super::bar_area(app, ui, space.view.rect);
    // A canvas this small has no room for the bar.
    if !area.is_positive() {
        return;
    }
    // Hung above a point in the middle of the canvas's foot, the theme's gap off it.
    let gap = Env::of(ui).tokens.space.gap.section;
    let foot = egui::Rect::from_min_size(egui::pos2(area.center().x, area.bottom() - gap), egui::Vec2::ZERO);
    let _ = Popover::new(tl!("Cut Playback"), Bind::given(true))
        .content_surface()
        .overlay(|_| Overlay::floating().modeless().bounds(area).place(Place::anchored(Anchor::Rect(foot), Side::Above, Align::Center)))
        .dismiss(Dismiss::new().outside(Outside::Keep))
        .escape(false)
        .show(ui, |ui, _| {
            let _ = Bar::new(tl!("Cut Playback"), BarKind::Tool)
                .surface(SurfaceKind::Floating)
                .show(ui, |ui, _| crate::cutting::playback_controls(ui, &made.sim, true));
        });
}

/// C18.28: how the Send window's preview is zoomed: by how much over the whole mat (1, or less:
/// the whole mat), round which point of the document (none: the mat's middle).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct PreviewView {
    pub zoom: f64,
    pub center: Option<Point>,
}

/// The most the preview zooms in over the whole mat.
pub(crate) const PREVIEW_MAX_ZOOM: f64 = 40.0;

/// How the preview in `rect` maps the document to the screen with `view`; none without a mat.
pub(crate) fn preview_xf(app: &VectorcraftApp, rect: egui::Rect, view: &PreviewView) -> Option<CanvasView> {
    let pl = placed(app)?;
    let to_doc = pl.mat_to_doc();
    let [w, h] = pl.mat.size_mm;
    let [ml, mt, mr, mb] = pl.mat.plate_margin_mm;
    let (full_w, full_h) = (w + ml + mr, h + mt + mb);
    if !(full_w > 0.0 && full_h > 0.0) {
        return None;
    }
    let px_per_mm = (f64::from(rect.width()) / full_w).min(f64::from(rect.height()) / full_h);
    let zoom = if view.zoom.is_finite() { view.zoom.clamp(1.0, PREVIEW_MAX_ZOOM) } else { 1.0 };
    let [a, b, ..] = to_doc.as_coeffs();
    let middle = to_doc * Point::new((w + mr - ml) / 2.0, (h + mb - mt) / 2.0);
    let center = view.center.filter(|c| zoom > 1.0 && c.x.is_finite() && c.y.is_finite()).unwrap_or(middle);
    // Turned so the mat's x axis lies back along the screen's.
    let xf = CanvasView::new(rect, center, px_per_mm * MM_PER_PT * zoom).rotation((-b.atan2(a)).to_degrees());
    (xf.zoom.is_finite() && xf.zoom > 0.0).then_some(xf)
}

/// How much room, px, a fitted cut leaves on each side of the preview: clear of the corner's
/// buttons (22 px tall, 6 px down).
const FIT_PAD: f64 = 32.0;

/// C18.34: the view that fits `b` (mat mm, the job's bounds) into the preview in `rect`, with
/// [`FIT_PAD`] round it, at 1 to [`PREVIEW_MAX_ZOOM`] times the whole mat; none without a mat or
/// for bounds that aren't finite. A cut as large as the mat fits at 1: the whole mat. The preview
/// draws the mat upright, so the bounds' sides lie along the screen's.
pub(crate) fn preview_fit(app: &VectorcraftApp, rect: egui::Rect, b: RectMm) -> Option<PreviewView> {
    let pl = placed(app)?;
    if ![b.x0, b.y0, b.x1, b.y1].iter().all(|v| v.is_finite()) || b.x1 < b.x0 || b.y1 < b.y0 {
        return None;
    }
    // At zoom 1, px a mm (as `preview_xf`).
    let [w, h] = pl.mat.size_mm;
    let [ml, mt, mr, mb] = pl.mat.plate_margin_mm;
    let (full_w, full_h) = (w + ml + mr, h + mt + mb);
    if !(full_w > 0.0 && full_h > 0.0) {
        return None;
    }
    let (rw, rh) = (f64::from(rect.width()), f64::from(rect.height()));
    let px_per_mm = (rw / full_w).min(rh / full_h);
    // Each side the cut has limits the zoom; a line (no width or no height) only along it, a dot
    // not at all.
    let room = |avail: f64, mm: f64| if mm > 1e-9 { (avail - 2.0 * FIT_PAD).max(1.0) / (mm * px_per_mm) } else { PREVIEW_MAX_ZOOM };
    let zoom = room(rw, b.width()).min(room(rh, b.height()));
    if !zoom.is_finite() || zoom <= 1.0 {
        return Some(PreviewView::default());
    }
    let center = pl.mat_to_doc() * Point::new((b.x0 + b.x1) / 2.0, (b.y0 + b.y1) / 2.0);
    Some(PreviewView { zoom: zoom.min(PREVIEW_MAX_ZOOM), center: Some(center) })
}

/// Where the blade is in the document while the run plays or is stepped; none when it isn't.
pub(crate) fn blade_at(app: &VectorcraftApp, ctx: &egui::Context) -> Option<Point> {
    let pl = placed(app)?;
    let job = crate::cutting::job(app, ctx)?;
    let made = (*job).as_ref().ok()?;
    let mm = crate::cutting::playback(ctx).mm?;
    let at = made.sim.at_mm(mm).position;
    Some(pl.mat_to_doc() * Point::new(at[0], at[1]))
}

/// The mat as the machine takes it, fitted into `rect` (the Send window, C7.1) and zoomed by
/// `view` (C18.28): the plate, the cut area and origin, and the job's toolpaths with their
/// playback, whatever Show Toolpaths and the view say. The mat is drawn upright, its feed edge at
/// the top, however the artboard lies on it.
pub(crate) fn preview_zoomed(app: &VectorcraftApp, ui: &Ui, rect: egui::Rect, view: &PreviewView) {
    let Some(pl) = placed(app) else { return };
    let to_doc = pl.mat_to_doc();
    let [w, h] = pl.mat.size_mm;
    let Some(xf) = preview_xf(app, rect, view) else { return };
    let p = ui.painter().with_clip_rect(rect);
    mat_plate(app, &p, &xf);
    let screen = |x: f64, y: f64| xf.to_screen(to_doc * Point::new(x, y));
    let t = Colors::of(ui);
    let cut = pl.mat.cut_area_mm;
    if cut != (RectMm { x0: 0.0, y0: 0.0, x1: w, y1: h }) {
        let q = [screen(cut.x0, cut.y0), screen(cut.x1, cut.y0), screen(cut.x1, cut.y1), screen(cut.x0, cut.y1)];
        let ring: Vec<Pos2> = q.iter().chain(q.first()).copied().collect();
        p.extend(Shape::dashed_line(&ring, Stroke::new(1.0, t.accent), 5.0, 3.0));
    }
    if let Some(job) = crate::cutting::job(app, p.ctx())
        && let Ok(made) = &*job
    {
        if let Some(r) = &made.job.registration {
            print_and_cut_sheet(&p, pl.artboard_mm, r, &screen, &t);
        }
        // C18.31: the material the cut needs, dashed round it (its size is in the job's numbers).
        if let Some(b) = made.stats.bounds_mm {
            let q = [screen(b.x0, b.y0), screen(b.x1, b.y0), screen(b.x1, b.y1), screen(b.x0, b.y1)];
            let ring: Vec<Pos2> = q.iter().chain(q.first()).copied().collect();
            // Dark, as the mat's own markings: the plate is grey in either theme.
            p.extend(Shape::dashed_line(&ring, Stroke::new(1.0, Color32::from_gray(45)), 3.0, 3.0));
        }
        toolpaths(&p, &made.job, &screen, &t);
        if let Some(mm) = crate::cutting::tick(p.ctx(), &made.sim).mm {
            playback(&p, &made.sim, mm, &screen, &t);
        }
    }
}

/// C12.5: a Print & Cut job's printed sheet on the Send window's mat: the paper (the artboard),
/// the three registration marks where they are printed (the square at the top left, the L corners
/// at the top right and bottom left, their arms pointing in), and, dashed, the area between them,
/// the only part that may be cut. Drawn only: nothing of it is sent.
fn print_and_cut_sheet(p: &egui::Painter, paper: RectMm, r: &vectorcraft_cutjob::JobRegistration, screen: &dyn Fn(f64, f64) -> Pos2, t: &Colors) {
    let quad = |x0: f64, y0: f64, x1: f64, y1: f64| vec![screen(x0, y0), screen(x1, y0), screen(x1, y1), screen(x0, y1)];
    let sheet = quad(paper.x0, paper.y0, paper.x1, paper.y1);
    // As printed: black marks on white paper, whatever the theme.
    p.add(Shape::convex_polygon(sheet, Color32::from_rgba_unmultiplied(255, 255, 255, 210), Stroke::new(1.0, t.dim)));
    let ink = Color32::BLACK;
    let fill = |pts: Vec<Pos2>| p.add(Shape::convex_polygon(pts, ink, Stroke::NONE));
    let [x, y] = r.origin_mm;
    let [w, h] = r.size_mm;
    let (len, line) = (r.length_mm, r.line_mm);
    let side = vectorcraft_cutjob::marks::SQUARE_MM;
    fill(quad(x, y, x + side, y + side));
    // The top-right corner: arms left and down from its outer corner.
    fill(quad(x + w - len, y, x + w, y + line));
    fill(quad(x + w - line, y, x + w, y + len));
    // The bottom-left corner: arms right and up.
    fill(quad(x, y + h - line, x + len, y + h));
    fill(quad(x, y + h - len, x + line, y + h));
    let area = quad(x, y, x + w, y + h);
    let ring: Vec<Pos2> = area.iter().chain(area.first()).copied().collect();
    p.extend(Shape::dashed_line(&ring, Stroke::new(1.0, Color32::from_gray(110)), 4.0, 3.0));
}

/// Most toolpath points one frame draws: past them the rest of a large job isn't drawn.
const MAX_DRAWN_POINTS: usize = 400_000;
/// Jobs of more paths than this aren't numbered.
const MAX_NUMBERS: usize = 500;
/// A path's number is left out when it would sit this close (px) to the one before.
const NUMBER_GAP_PX: f32 = 14.0;

/// The job's toolpaths in cutting order (C3.6): cuts solid and scores dashed, each in its colour,
/// the blade's travel between them faint and dashed, an arrow at each path's start along the way
/// it is cut, and its number in the order.
/// View › Show Cut Border (C14.1): what can be cut, as a thin red line: between the registration
/// marks for Print & Cut, else the mat's cut area.
fn cut_border(app: &VectorcraftApp, p: &egui::Painter, pl: &Placement, ring: &dyn Fn(RectMm) -> Vec<Pos2>, t: &Colors) {
    if !crate::cutting::shows_cut_border(p.ctx()) {
        return;
    }
    let mut r = pl.mat.cut_area_mm;
    if let Some(st) = app.session.active() {
        let s = vectorcraft_cutting::settings(&st.doc);
        if s.print_and_cut
            && let Some(m) = vectorcraft_cutting::marks::layout(&s, &st.doc)
        {
            let (a, at) = (m.area(), pl.artboard_mm);
            r = RectMm { x0: at.x0 + a.x0, y0: at.y0 + a.y0, x1: at.x0 + a.x1, y1: at.y0 + a.y1 };
        }
    }
    p.add(Shape::line(ring(r), Stroke::new(1.0, t.warn)));
}

/// Print & Cut (C12.1): the areas round the registration marks where nothing may be printed or
/// cut, cross-hatched over the art.
fn no_go(app: &VectorcraftApp, p: &egui::Painter, pl: &Placement, screen: &dyn Fn(f64, f64) -> Pos2, t: &Colors) {
    let Some(st) = app.session.active() else { return };
    let s = vectorcraft_cutting::settings(&st.doc);
    if !s.print_and_cut {
        return;
    }
    let Some(m) = vectorcraft_cutting::marks::layout(&s, &st.doc) else { return };
    let at = pl.artboard_mm;
    let stroke = Stroke::new(1.0, t.dim.gamma_multiply(0.6));
    for z in m.no_go() {
        let r = RectMm { x0: at.x0 + z.x0, y0: at.y0 + z.y0, x1: at.x0 + z.x1, y1: at.y0 + z.y1 };
        for [a, b] in hatch(r, HATCH_MM) {
            p.line_segment([screen(a[0], a[1]), screen(b[0], b[1])], stroke);
        }
    }
}

/// The spacing of the hatching, mm.
const HATCH_MM: f64 = 4.0;
/// Most hatching lines drawn in one area.
const MAX_HATCH: usize = 2_000;

/// Lines crossing `r` both ways at 45°, `step` apart on a grid fixed to the mat (so areas that
/// overlap are hatched alike).
fn hatch(r: RectMm, step: f64) -> Vec<[[f64; 2]; 2]> {
    let mut out = vec![];
    if !(r.x1 > r.x0 && r.y1 > r.y0 && step > 0.0) {
        return out;
    }
    // Down to the right: x = y + c; up to the right: x = c − y.
    let first = ((r.x0 - r.y1) / step).ceil() as i64;
    let last = ((r.x1 - r.y0) / step).floor() as i64;
    for k in first..=last.min(first.saturating_add(MAX_HATCH as i64)) {
        let c = k as f64 * step;
        let (ya, yb) = (r.y0.max(r.x0 - c), r.y1.min(r.x1 - c));
        if ya < yb {
            out.push([[ya + c, ya], [yb + c, yb]]);
        }
    }
    let first = ((r.x0 + r.y0) / step).ceil() as i64;
    let last = ((r.x1 + r.y1) / step).floor() as i64;
    for k in first..=last.min(first.saturating_add(MAX_HATCH as i64)) {
        let c = k as f64 * step;
        let (ya, yb) = (r.y0.max(c - r.x1), r.y1.min(c - r.x0));
        if ya < yb {
            out.push([[c - ya, ya], [c - yb, yb]]);
        }
    }
    out
}

fn toolpaths(p: &egui::Painter, job: &vectorcraft_cutjob::CutJob, screen: &dyn Fn(f64, f64) -> Pos2, t: &Colors) {
    use vectorcraft_cutjob::OpKind;
    let travel = Stroke::new(0.75, t.dim.gamma_multiply(0.6));
    let font = egui::FontId::proportional(9.0);
    let area = job.mat.cut_area_mm;
    let mut at = screen(area.x0, area.y0);
    let numbered = job.paths.len() <= MAX_NUMBERS;
    let mut last_number: Option<Pos2> = None;
    let mut drawn = 0usize;
    for (i, path) in job.paths.iter().enumerate() {
        if drawn > MAX_DRAWN_POINTS {
            break;
        }
        let pts: Vec<Pos2> = path.points.iter().map(|q| screen(q[0], q[1])).collect();
        let Some(&start) = pts.first() else { continue };
        drawn += pts.len();
        p.extend(Shape::dashed_line(&[at, start], travel, 3.0, 3.0));
        let score = job.operations.get(path.op).is_some_and(|o| o.kind == OpKind::Score);
        let color = if score { t.score } else { t.cut };
        let mut line = pts.clone();
        if path.closed {
            line.push(start);
        }
        if score {
            p.extend(Shape::dashed_line(&line, Stroke::new(1.5, color), 5.0, 3.0));
        } else {
            p.add(Shape::line(line, Stroke::new(1.5, color)));
        }
        if let Some(&next) = pts.get(1)
            && (next - start).length() > 1.0
        {
            let u = (next - start).normalized();
            let side = vec2(-u.y, u.x) * 3.0;
            p.add(Shape::convex_polygon(vec![start + u * 9.0, start + u * 2.0 + side, start + u * 2.0 - side], color, Stroke::NONE));
        }
        if numbered && last_number.is_none_or(|l| l.distance(start) >= NUMBER_GAP_PX) {
            p.text(start + vec2(4.0, -4.0), egui::Align2::LEFT_BOTTOM, (i + 1).to_string(), font.clone(), color);
            last_number = Some(start);
        }
        at = if path.closed { start } else { pts.last().copied().unwrap_or(start) };
    }
}

/// The run played back to `mm` (C3.7): what the blade has cut so far drawn strong over the
/// toolpaths, and the blade where it is, filled while down.
fn playback(p: &egui::Painter, sim: &vectorcraft_cutjob::Simulation, mm: f64, screen: &dyn Fn(f64, f64) -> Pos2, t: &Colors) {
    let done = Stroke::new(3.0, t.done);
    let mut left = mm;
    for m in &sim.moves {
        if left <= 0.0 {
            break;
        }
        let k = if m.mm > left { left / m.mm } else { 1.0 };
        left -= m.mm;
        if m.down {
            let to = [m.from[0] + k * (m.to[0] - m.from[0]), m.from[1] + k * (m.to[1] - m.from[1])];
            p.line_segment([screen(m.from[0], m.from[1]), screen(to[0], to[1])], done);
        }
    }
    let blade = sim.at_mm(mm);
    let at = screen(blade.position[0], blade.position[1]);
    if blade.down {
        p.circle_filled(at, 5.0, t.done);
    } else {
        p.circle_stroke(at, 5.0, Stroke::new(2.0, t.done));
    }
}

#[cfg(test)]
mod tests {
    use super::{RectMm, hatch, ticks};
    use craft_geom::Point;

    /// C18.28: the preview zoomed: twice the scale at 2, round the point asked for; at 1 or less
    /// (or not finite) the whole mat round its middle, whatever centre is given.
    #[test]
    fn the_preview_zooms_round_its_centre() {
        use super::{PREVIEW_MAX_ZOOM, PreviewView, preview_xf};
        let mut app = crate::VectorcraftApp::new(vectorcraft_engine::Session::new(), Default::default());
        app.run("file.new", serde_json::json!({"width": 200, "height": 200})).unwrap();
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 400.0));
        let fit = preview_xf(&app, rect, &PreviewView::default()).unwrap();
        let at = Point::new(30.0, 40.0);
        let two = preview_xf(&app, rect, &PreviewView { zoom: 2.0, center: Some(at) }).unwrap();
        assert!((two.zoom - 2.0 * fit.zoom).abs() < 1e-9 && two.center == at);
        assert!((two.to_screen(at) - rect.center()).length() < 1e-3, "the centre in the middle");
        for zoom in [1.0, 0.5, f64::NAN] {
            let v = preview_xf(&app, rect, &PreviewView { zoom, center: Some(at) }).unwrap();
            assert!(v.center == fit.center && (v.zoom - fit.zoom).abs() < 1e-9, "{zoom}");
        }
        let most = preview_xf(&app, rect, &PreviewView { zoom: 1e6, center: Some(at) }).unwrap();
        assert!((most.zoom - PREVIEW_MAX_ZOOM * fit.zoom).abs() < 1e-6, "capped");
    }

    /// C18.34: Fit puts the cut in the middle of the preview, as large as fits with room round it;
    /// a cut too large for that is the whole mat, a dot the most zoom, and bad bounds no view.
    #[test]
    fn fit_fills_the_preview_with_the_cut() {
        use super::{FIT_PAD, PREVIEW_MAX_ZOOM, PreviewView, preview_fit, preview_xf};
        let mut app = crate::VectorcraftApp::new(vectorcraft_engine::Session::new(), Default::default());
        app.run("file.new", serde_json::json!({"width": 200, "height": 200})).unwrap();
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 500.0));
        let b = RectMm { x0: 20.0, y0: 30.0, x1: 60.0, y1: 50.0 };
        let view = preview_fit(&app, rect, b).unwrap();
        assert!(view.zoom > 1.0 && view.zoom <= PREVIEW_MAX_ZOOM, "{view:?}");
        let xf = preview_xf(&app, rect, &view).unwrap();
        let to_doc = super::placed(&app).unwrap().mat_to_doc();
        let corners: Vec<egui::Pos2> =
            [[b.x0, b.y0], [b.x1, b.y0], [b.x1, b.y1], [b.x0, b.y1]].iter().map(|[x, y]| xf.to_screen(to_doc * Point::new(*x, *y))).collect();
        let (lo, hi) = (rect.shrink(FIT_PAD as f32 - 0.5), rect.shrink(FIT_PAD as f32 + 0.5));
        assert!(corners.iter().all(|c| lo.contains(*c)), "inside the room: {corners:?}");
        let (xs, ys): (Vec<f32>, Vec<f32>) = corners.iter().map(|c| (c.x, c.y)).unzip();
        let span = |v: &[f32]| v.iter().copied().fold(f32::MIN, f32::max) - v.iter().copied().fold(f32::MAX, f32::min);
        assert!((span(&xs) - hi.width()).abs() < 1.5 || (span(&ys) - hi.height()).abs() < 1.5, "as large as fits: {corners:?}");
        let mid = egui::pos2(xs.iter().sum::<f32>() / 4.0, ys.iter().sum::<f32>() / 4.0);
        assert!((mid - rect.center()).length() < 1e-2, "in the middle: {mid:?}");
        let mat = super::placed(&app).unwrap().mat.size_mm;
        assert_eq!(preview_fit(&app, rect, RectMm { x0: 0.0, y0: 0.0, x1: mat[0], y1: mat[1] }), Some(PreviewView::default()));
        assert_eq!(preview_fit(&app, rect, RectMm { x0: 5.0, y0: 5.0, x1: 5.0, y1: 5.0 }).map(|v| v.zoom), Some(PREVIEW_MAX_ZOOM));
        assert_eq!(preview_fit(&app, rect, RectMm { x0: f64::NAN, y0: 0.0, x1: 1.0, y1: 1.0 }), None);
        assert_eq!(preview_fit(&app, rect, RectMm { x0: 5.0, y0: 0.0, x1: 1.0, y1: 1.0 }), None);
    }

    /// The hatching stays inside its area, both ways, on a grid fixed to the mat.
    #[test]
    fn hatching_stays_inside() {
        let r = RectMm { x0: 10.0, y0: 20.0, x1: 50.0, y1: 35.0 };
        let lines = hatch(r, 4.0);
        assert!(lines.len() > 10);
        let inside = |p: [f64; 2]| p[0] >= r.x0 - 1e-9 && p[0] <= r.x1 + 1e-9 && p[1] >= r.y0 - 1e-9 && p[1] <= r.y1 + 1e-9;
        assert!(lines.iter().all(|[a, b]| inside(*a) && inside(*b)), "{lines:?}");
        assert!(lines.iter().any(|[a, b]| b[1] > a[1] && b[0] > a[0]) && lines.iter().any(|[a, b]| b[1] > a[1] && b[0] < a[0]), "both ways");
        assert!(hatch(RectMm { x0: 0.0, y0: 0.0, x1: f64::INFINITY, y1: 1.0 }, 4.0).len() <= 2 * (super::MAX_HATCH + 1));
        assert!(hatch(RectMm { x0: 5.0, y0: 0.0, x1: 1.0, y1: 1.0 }, 4.0).is_empty());
    }

    #[test]
    fn ticks_fall_strictly_inside() {
        assert_eq!(ticks(304.8, 50.0).collect::<Vec<_>>(), [50.0, 100.0, 150.0, 200.0, 250.0, 300.0]);
        assert_eq!(ticks(100.0, 50.0).collect::<Vec<_>>(), [50.0]);
        assert_eq!(ticks(304.8, 25.4).count(), 11, "12 in: 1 to 11, not the edge");
        assert_eq!(ticks(f64::NAN, 10.0).count(), 0);
        assert_eq!(ticks(1e12, 10.0).count(), super::MAX_LINES);
    }
}
