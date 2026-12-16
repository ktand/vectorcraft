//! The cutting workspace's core (fork: `docs/cutting/ARCHITECTURE.md`): what a document says
//! about cutting, read from and written to the slots VectorCraft already keeps (§4), so the
//! document model and the native format are unchanged, and the cut job made from it.
//!
//! - [`ops`]: each object's operation, a foreign attribute (`cut:op`), inherited from its
//!   ancestors and otherwise the document's default.
//! - [`settings`] and [`set_settings`]: the document's [`CuttingSettings`], under
//!   `Document::unknown["cutting"]`.
//! - [`placement`]: where the settings' artboard lies on the mat, document points to mat mm.
//! - [`job_corner`]: the job moved against a corner of the mat, a margin in (C18.32).
//! - [`select`]: which objects a job cuts, and with which operation.
//! - [`geometry`]: the outlines each of them cuts along, as drawn.
//! - [`clip`]: those outlines cut to the clipping masks around them.
//! - [`weld`]: the shapes set to Cut Outline united, cut along the outline of the union.
//! - [`prepare`]: those outlines on the mat, in millimetres, flattened.
//! - [`group`]: which group each object is cut in, when the job is cut in groups.
//! - [`order`]: the order they are cut in.
//! - [`corners`]: sharp corners run past and back, for the operations that ask for it.
//! - [`marks`]: Print & Cut's registration marks, a locked layer of the document, and where they
//!   lie on the mat for the job.
//! - [`preview`]: a job as an SVG at the mat's size.
//! - [`build_job`]: all of it, a document to a validated [`CutJob`]. The document isn't changed:
//!   the job is made from it each time.
#![forbid(unsafe_code)]
#![doc(test(attr(forbid(unsafe_code))))]

pub mod align;
pub mod bleed;
pub mod bridges;
pub mod calibrate;
pub mod calibration;
pub mod checks;
pub mod clip;
pub mod contour;
pub mod corners;
pub mod edge;
pub mod geometry;
pub mod group;
pub mod hatch;
pub mod job_corner;
pub mod jobsheet;
pub mod knockout;
pub mod layered;
pub mod live;
pub mod marks;
pub mod nest;
pub mod ops;
pub mod order;
pub mod perforate;
pub mod placement;
pub mod popup;
pub mod prepare;
pub mod preview;
pub mod printed;
pub mod puzzle;
pub mod quote;
pub mod select;
pub mod setups;
pub mod stones;
pub mod template;
pub mod test_cut;
pub mod tile;
pub mod weed;
pub mod weedmap;
pub mod weld;

use vectorcraft_cutjob::{CutJob, CuttingSettings, DOCUMENT_KEY, JOB_VERSION, JobError, JobMat, OpKind, Operation, Toolpath};
use vectorcraft_doc::Document;

use crate::prepare::PrepError;

/// The document's cutting settings (the defaults when it has none, read leniently when damaged).
pub fn settings(d: &Document) -> CuttingSettings {
    CuttingSettings::from_value(d.unknown.get(DOCUMENT_KEY))
}

/// Keeps `s` as the document's cutting settings.
pub fn set_settings(d: &mut Document, s: &CuttingSettings) {
    d.unknown.insert(DOCUMENT_KEY.to_string(), s.to_value());
}

/// Why a document can't be made into a job.
#[derive(Clone, Debug, PartialEq)]
pub enum BuildError {
    /// The cutting settings name an artboard the document doesn't have.
    NoArtboard(u32),
    Prepare(PrepError),
    Invalid(JobError),
    /// Print & Cut can't be laid out (why).
    PrintAndCut(String),
    /// The test cut can't be made (why).
    TestCut(String),
}

impl std::fmt::Display for BuildError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BuildError::NoArtboard(i) => write!(f, "the cutting settings name artboard {i}, which the document doesn't have"),
            BuildError::Prepare(e) => e.fmt(f),
            BuildError::Invalid(e) => write!(f, "the job isn't valid: {e}"),
            BuildError::PrintAndCut(e) => e.fmt(f),
            BuildError::TestCut(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for BuildError {}

/// `setup`, with `document`'s tool when it names none.
fn with_tool(setup: &vectorcraft_cutjob::ToolSettings, document: &vectorcraft_cutjob::ToolSettings) -> vectorcraft_cutjob::ToolSettings {
    let tool = setup.tool.clone().or_else(|| document.tool.clone());
    vectorcraft_cutjob::ToolSettings { tool, ..setup.clone() }
}

/// The warning for a document measured in pixels (ARCHITECTURE R1): its pixels are cut at 72 per
/// inch, and art drawn at 96 px/in (most SVGs with no units) cuts a third larger than meant.
pub const PIXELS_WARNING: &str = "the document is measured in pixels, cut at 72 per inch: art drawn at 96 px/in cuts a third larger than meant";

/// Fork (C4.15): how far a perforation's cut length may be from a machine's own share of its
/// pitch for the machine to cut it (the dashes are then made to the machine's share), mm.
const MACHINE_DASH_MM: f64 = 0.15;
/// The pitches a machine is given to dash by itself, mm.
const MACHINE_PITCH_MM: (f64, f64) = (0.5, 100.0);

/// Fork (C4.15): `pattern` as the cut and gap of a machine's own line type, where one dash and gap
/// repeat and the cut is within [`MACHINE_DASH_MM`] of one of its shares of the pitch.
fn machine_dash(pattern: &[(f64, f64)]) -> Option<[f64; 2]> {
    let &(cut, gap) = pattern.first()?;
    let pitch = cut + gap;
    if pattern.iter().any(|&q| q != (cut, gap)) || gap <= 0.0 || !(MACHINE_PITCH_MM.0..=MACHINE_PITCH_MM.1).contains(&pitch) {
        return None;
    }
    let share = vectorcraft_cutjob::MACHINE_DASH_SHARES.into_iter().find(|s| (cut - s * pitch).abs() <= MACHINE_DASH_MM)?;
    Some([share * pitch, (1.0 - share) * pitch])
}

/// `polylines` with those of the objects set to Perforate (C14.4) cut in dashes: the object's
/// stroke's dash pattern when it has one (points, as mm on the mat), else the settings' lengths.
/// With `machine` (C4.15), a pattern the machine can dash by itself is kept whole, marked with
/// its dash, and cut into dashes once it is ordered.
fn perforated(d: &Document, s: &CuttingSettings, items: &[select::Item], polylines: Vec<prepare::Polyline>, machine: bool) -> Vec<prepare::Polyline> {
    let mut patterns = std::collections::HashMap::new();
    for item in items.iter().filter(|i| i.perforate) {
        let own = d.node(item.id).and_then(|n| n.appearance.stroke().and_then(|k| k.dash.clone())).filter(|dash| dash.is_dashed());
        let mm: Vec<f64> = match own {
            Some(dash) => dash.pattern.iter().map(|v| v * placement::MM_PER_PT).collect(),
            None => vec![s.perforate_cut_mm, s.perforate_gap_mm],
        };
        if let Some(p) = perforate::pairs(&mm) {
            patterns.insert(item.id.0, p);
        }
    }
    if patterns.is_empty() {
        return polylines;
    }
    let mut out = Vec::with_capacity(polylines.len());
    for p in polylines {
        let pattern = patterns.get(&p.source.node);
        if let Some(dash) = pattern.filter(|_| machine).and_then(|q| machine_dash(q)) {
            out.push(prepare::Polyline { dash: Some(dash), ..p });
            continue;
        }
        match pattern {
            Some(pattern) => {
                for points in perforate::dashes(&p.points, p.closed, pattern) {
                    out.push(prepare::Polyline { op: p.op, source: p.source, closed: false, points, curve: None, dash: None });
                }
            }
            None => out.push(p),
        }
    }
    out
}

/// Why a Print & Cut job set to mirror isn't (C14.7).
pub const MIRROR_PRINT_WARNING: &str = "Print & Cut isn't cut mirrored: print the art mirrored instead";

/// The cut job `d` makes with its cutting settings: what [`select`] picks, cut along its
/// [`geometry`], laid on the mat by [`prepare`] and put in [`order`], validated. The same document
/// and settings always make the same job.
pub fn build_job(d: &Document) -> Result<CutJob, BuildError> {
    build_job_placed(d).map(|(job, _)| job)
}

/// [`build_job`], and how far (mm, across and down the mat) the job was moved from where the
/// artboard puts it to lie against a corner (C18.32; `[0, 0]` when it wasn't), so the canvas can
/// draw its toolpaths back over the art.
pub fn build_job_placed(d: &Document) -> Result<(CutJob, [f64; 2]), BuildError> {
    let s = settings(d);
    let placement = placement::place(&s, d).ok_or(BuildError::NoArtboard(s.artboard))?;
    let items = select::select(d, &s);
    let (outlines, mut warnings) = geometry::outlines(d, &items);
    let (outlines, welding) = weld::weld(outlines);
    warnings.extend(welding);
    let (outlines, knocked) = knockout::knockout(d, &s, &items, outlines);
    warnings.extend(knocked);
    // Mirrored (C14.7): laid on the mat flipped across the artboard's middle, before it is fitted
    // to the cut area; Print & Cut reads the marks as printed, so it never is.
    let cut_on = if s.mirror && !s.print_and_cut { placement.mirrored() } else { placement.clone() };
    if s.mirror && s.print_and_cut {
        warnings.push(vectorcraft_cutjob::JobWarning { source: None, message: MIRROR_PRINT_WARNING.into() });
    }
    // C18.32: against a corner of the mat, by what is cut of the groups that aren't switched off.
    // Those groups are left out here: moved with the rest they could land off the mat, and they
    // aren't cut anyway.
    let (cut_on, outlines) = if s.job_corner == vectorcraft_cutjob::JobCorner::Artboard {
        (cut_on, outlines)
    } else {
        let off: std::collections::HashSet<u64> = if s.grouping == vectorcraft_cutjob::Grouping::None {
            Default::default()
        } else {
            items.iter().filter(|i| s.group_options(&group::group_of(d, i.id, s.grouping)).off).map(|i| i.id.0).collect()
        };
        let outlines: Vec<_> = outlines.into_iter().filter(|o| !off.contains(&o.source.node)).collect();
        let (moved, said) = job_corner::moved(&s, &cut_on, &outlines);
        warnings.extend(said);
        (moved, outlines)
    };
    let moved_mm = [cut_on.artboard_mm.x0 - placement.artboard_mm.x0, cut_on.artboard_mm.y0 - placement.artboard_mm.y0];
    let (polylines, more) = prepare::prepare(&outlines, &cut_on, s.tolerance_mm, s.clip_to_mat).map_err(BuildError::Prepare)?;
    warnings.extend(more);
    let polylines = perforated(d, &s, &items, polylines, s.send_curves);
    // C18.2: what usually spoils a cut, said before it is sent.
    warnings.extend(checks::checks(&polylines));
    if d.units == vectorcraft_doc::Unit::Pixels && !polylines.is_empty() {
        warnings.push(vectorcraft_cutjob::JobWarning { source: None, message: PIXELS_WARNING.into() });
    }
    let registration = if s.print_and_cut {
        let (r, near) = marks::registration(&s, d, &placement, &polylines).map_err(BuildError::PrintAndCut)?;
        warnings.extend(near);
        Some(r)
    } else {
        None
    };
    let area = placement.mat.cut_area_mm;
    // C18.10: the cross each group is cut with, the same place in all of them.
    let cross = if s.align_marks && s.grouping != vectorcraft_cutjob::Grouping::None {
        let found = align::cross(&polylines, area);
        if found.is_none() && !polylines.is_empty() {
            warnings
                .push(vectorcraft_cutjob::JobWarning { source: None, message: "no room on the mat for the alignment mark: it was left out".into() });
        }
        found.unwrap_or_default()
    } else {
        vec![]
    };
    // Each group in the order its first object comes, ordered by itself, the blade going on from
    // where the group before left it (one group without grouping).
    let mut names: Vec<String> = vec![];
    let mut group_of_node = std::collections::HashMap::new();
    for item in &items {
        let name = group::group_of(d, item.id, s.grouping);
        let index = names.iter().position(|n| *n == name).unwrap_or_else(|| {
            names.push(name);
            names.len() - 1
        });
        group_of_node.insert(item.id.0, index);
    }
    let mut buckets: Vec<Vec<prepare::Polyline>> = vec![vec![]; names.len().max(1)];
    for p in polylines {
        let g = group_of_node.get(&p.source.node).copied().unwrap_or(0);
        if let Some(b) = buckets.get_mut(g) {
            b.push(p);
        }
    }
    // Each group's own setup (C7.4), if it has one; else the document's.
    let setups: Vec<Option<vectorcraft_cutjob::GroupSetup>> = names.iter().map(|n| setups::setup_of(d, &s, n)).collect();
    // C18.7: a small detail is cut as an operation of its own, slower.
    let detail = |p: &prepare::Polyline| {
        s.detail_slow && {
            let (lo, hi) = p.points.iter().fold(([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]), |(lo, hi), q| {
                ([lo[0].min(q[0]), lo[1].min(q[1])], [hi[0].max(q[0]), hi[1].max(q[1])])
            });
            hi[0] - lo[0] <= s.detail_size_mm && hi[1] - lo[1] <= s.detail_size_mm
        }
    };
    // The paths in order, each with the group whose setup it is cut with (none: the document's)
    // and whether it is a small detail; the lines a machine may dash by itself (C4.15).
    let mut ordered: Vec<(prepare::Polyline, Option<usize>, bool)> = vec![];
    let mut dashes: Vec<vectorcraft_cutjob::MachineDash> = vec![];
    let mut groups = vec![];
    let mut at = [area.x0, area.y0];
    for (g, bucket) in buckets.into_iter().enumerate() {
        // A group switched off isn't cut (C14.3).
        let options = names.get(g).map(|n| s.group_options(n)).unwrap_or_default();
        if bucket.is_empty() || (s.grouping != vectorcraft_cutjob::Grouping::None && options.off) {
            continue;
        }
        let setup = setups.get(g).and_then(Option::as_ref);
        if s.grouping != vectorcraft_cutjob::Grouping::None {
            let (name, material) = (names.get(g).cloned().unwrap_or_default(), setup.and_then(|x| x.material.clone()));
            groups.push(vectorcraft_cutjob::JobGroup { name, start: ordered.len(), material, pause: options.pause });
        }
        let mut these = order::order(bucket, s.ordering, at);
        // Weeding after the group's own paths, within what may be cut (C8.2, C8.3).
        let may_cut = registration.map_or(area, |r| {
            let m = r.area();
            vectorcraft_cutjob::RectMm { x0: m.x0.max(area.x0), y0: m.y0.max(area.y0), x1: m.x1.min(area.x1), y1: m.y1.min(area.y1) }
        });
        let (weeding, said) = weed::weeding(&these, may_cut, &s);
        these.extend(weeding);
        these.extend(cross.iter().cloned());
        warnings.extend(said);
        if let Some(last) = these.last().and_then(|p| if p.closed { p.points.first() } else { p.points.last() }) {
            at = *last;
        }
        let slot = setup.map(|_| g);
        for p in these {
            let small = detail(&p);
            // C4.15: a line kept whole for the machine is cut into its dashes here, once its start
            // and direction are chosen, all of them with the line's operation.
            let Some([cut, gap]) = p.dash else {
                ordered.push((p, slot, small));
                continue;
            };
            let pieces = perforate::dashes(&p.points, p.closed, &[(cut, gap)]);
            dashes.push(vectorcraft_cutjob::MachineDash {
                start: ordered.len(),
                count: pieces.len(),
                closed: p.closed,
                points: p.points.clone(),
                curve: p.curve.as_ref().map(|c| c.native.clone()),
                pitch_mm: cut + gap,
                share: cut / (cut + gap),
            });
            for points in pieces {
                ordered.push((prepare::Polyline { op: p.op, source: p.source, closed: false, points, curve: None, dash: None }, slot, small));
            }
        }
    }
    // One operation for each kind, setup and pace the job uses, scored first.
    let mut keys: Vec<(OpKind, Option<usize>, bool)> = ordered.iter().map(|(p, slot, small)| (p.op, *slot, *small)).collect();
    keys.sort();
    keys.dedup();
    let operations: Vec<Operation> = keys
        .iter()
        .map(|&(kind, slot, small)| {
            let own = slot.and_then(|g| setups.get(g)).and_then(Option::as_ref);
            let tool = match (kind, own) {
                // A group's setup is cut with the document's tool unless it names one (C10.2).
                (OpKind::Cut, Some(x)) => with_tool(&x.cut, &s.operations.cut),
                (OpKind::Score, Some(x)) => with_tool(&x.score, &s.operations.score),
                (OpKind::Cut, None) => s.operations.cut.clone(),
                (OpKind::Score, None) => s.operations.score.clone(),
            };
            let tool = if small { vectorcraft_cutjob::ToolSettings { speed_mm_s: tool.speed_mm_s.min(s.detail_speed_mm_s), ..tool } } else { tool };
            Operation { kind, tool }
        })
        .collect();
    // C4.14: each path's curve, for a machine that cuts curves, when the settings send them.
    let curves: Vec<Option<vectorcraft_cutjob::Native>> =
        if s.send_curves { ordered.iter().map(|(p, _, _)| p.curve.as_ref().map(|c| c.native.clone())).collect() } else { vec![] };
    let paths = ordered
        .into_iter()
        .map(|(p, slot, small)| Toolpath {
            op: keys.iter().position(|k| *k == (p.op, slot, small)).unwrap_or(0),
            source: p.source,
            closed: p.closed,
            points: p.points,
        })
        .collect();
    let mut job = CutJob {
        version: JOB_VERSION,
        mat: JobMat { id: placement.mat.id.to_string(), size_mm: placement.mat.size_mm, cut_area_mm: area },
        operations,
        paths,
        warnings,
        track_enhancing: s.track_enhancing,
        groups,
        registration,
        curves,
        dashes,
    };
    // A path the corner overcut adds to is cut as its points: the curve doesn't have the runs.
    let before: Vec<usize> = job.paths.iter().map(|p| p.points.len()).collect();
    corners::overcut_corners(&mut job);
    for (i, p) in job.paths.iter().enumerate() {
        if before.get(i) != Some(&p.points.len())
            && let Some(c) = job.curves.get_mut(i)
        {
            *c = None;
        }
    }
    if job.curves.iter().all(Option::is_none) {
        job.curves.clear();
    }
    // Nor a dashed line one of whose dashes it added to.
    job.dashes.retain(|m| (m.start..m.start + m.count).all(|i| before.get(i) == job.paths.get(i).map(|p| p.points.len()).as_ref()));
    job.validate().map_err(BuildError::Invalid)?;
    Ok((job, moved_mm))
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use vectorcraft_cutjob::Orientation;

    use super::*;

    #[test]
    fn settings_live_in_the_documents_foreign_data() {
        let mut d = Document::new(100.0, 100.0);
        assert_eq!(settings(&d), CuttingSettings::default());
        let s = CuttingSettings { orientation: Orientation::Landscape, ..CuttingSettings::default() };
        set_settings(&mut d, &s);
        assert_eq!(settings(&d), s);
        assert_eq!(d.unknown[DOCUMENT_KEY]["orientation"], json!("landscape"));
        d.unknown.insert(DOCUMENT_KEY.into(), json!("damaged"));
        assert_eq!(settings(&d), CuttingSettings::default());
    }

    /// C18.7: a small square is cut as an operation of its own at the detail speed; a large one at
    /// the full speed; off, one operation.
    #[test]
    fn small_details_are_cut_slower() {
        use craft_geom::{Rect, shapes};
        use vectorcraft_doc::{Appearance, Node};
        let mut d = Document::new(500.0, 500.0);
        let layer = d.layers[0].id;
        for r in [Rect::new(10.0, 10.0, 200.0, 200.0), Rect::new(250.0, 10.0, 265.0, 25.0)] {
            let sq = Node::path(d.alloc_id(), shapes::rectangle(r), Appearance::default());
            d.insert(Some(layer), usize::MAX, sq).unwrap();
        }
        assert_eq!(build_job(&d).unwrap().operations.len(), 1);
        let s = CuttingSettings { detail_slow: true, detail_speed_mm_s: 25.0, detail_size_mm: 10.0, ..CuttingSettings::default() };
        set_settings(&mut d, &s);
        let job = build_job(&d).unwrap();
        let speeds: Vec<f64> = job.operations.iter().map(|o| o.tool.speed_mm_s).collect();
        assert_eq!(speeds, vec![100.0, 25.0], "{speeds:?}");
        // The small square (15 pt, about 5.3 mm) is the slow operation's.
        let small = job.paths.iter().find(|p| p.op == 1).unwrap();
        let xs: Vec<f64> = small.points.iter().map(|q| q[0]).collect();
        assert!(xs.iter().copied().fold(f64::MIN, f64::max) - xs.iter().copied().fold(f64::MAX, f64::min) < 10.0);
    }

    /// C18.10: with alignment marks, each group ends with the same cross.
    #[test]
    fn every_group_has_the_cross() {
        use craft_geom::{Rect, shapes};
        use vectorcraft_doc::{Appearance, LayerColor, Node};
        let mut d = Document::new(500.0, 500.0);
        let bottom = d.layers[0].id;
        let top = Node::layer(d.alloc_id(), "Second", LayerColor::Preset(1));
        let top = d.insert(None, usize::MAX, top).unwrap();
        for (layer, x) in [(bottom, 100.0), (top, 150.0)] {
            let sq = Node::path(d.alloc_id(), shapes::rectangle(Rect::new(x, 100.0, x + 50.0, 150.0)), Appearance::default());
            d.insert(Some(layer), usize::MAX, sq).unwrap();
        }
        let s = CuttingSettings { grouping: vectorcraft_cutjob::Grouping::Layer, align_marks: true, ..CuttingSettings::default() };
        set_settings(&mut d, &s);
        let job = build_job(&d).unwrap();
        let crosses: Vec<_> = job.paths.iter().filter(|p| p.source == align::SOURCE).map(|p| p.points.clone()).collect();
        assert_eq!(crosses.len(), 4, "two arms in each of two groups");
        assert_eq!(crosses[0], crosses[2]);
        assert_eq!(crosses[1], crosses[3]);
    }

    #[test]
    fn an_empty_document_makes_an_empty_job() {
        let job = build_job(&Document::new(100.0, 100.0)).unwrap();
        assert!(job.paths.is_empty() && job.operations.is_empty() && job.warnings.is_empty());
    }

    /// Grouped by layer: a group a layer, bottom first, each one's paths together.
    #[test]
    fn grouped_by_layer_the_layers_go_one_after_the_other() {
        use craft_geom::{Rect, shapes};
        use vectorcraft_doc::{Appearance, LayerColor, Node};
        let mut d = Document::new(500.0, 500.0);
        let bottom = d.layers[0].id;
        let top = Node::layer(d.alloc_id(), "Second", LayerColor::Preset(1));
        let top = d.insert(None, usize::MAX, top).unwrap();
        for (layer, x) in [(bottom, 10.0), (top, 20.0), (bottom, 300.0)] {
            let sq = Node::path(d.alloc_id(), shapes::rectangle(Rect::new(x, 10.0, x + 20.0, 30.0)), Appearance::default());
            d.insert(Some(layer), usize::MAX, sq).unwrap();
        }
        set_settings(&mut d, &CuttingSettings { grouping: vectorcraft_cutjob::Grouping::Layer, ..CuttingSettings::default() });
        let job = build_job(&d).unwrap();
        let names: Vec<(&str, usize)> = job.groups.iter().map(|g| (g.name.as_str(), g.start)).collect();
        let first = d.layers[0].name.clone().unwrap_or_default();
        assert_eq!(names, [(first.as_str(), 0), ("Second", 2)]);
        assert_eq!(job.paths.len(), 3);
        // Without grouping: one group, the squares in travel order.
        set_settings(&mut d, &CuttingSettings::default());
        assert!(build_job(&d).unwrap().groups.is_empty());
    }

    /// C7.4: a group with a setup of its own is cut with it, the others with the document's; the
    /// job names the material to load before it. By layer from the layer, by colour from the
    /// settings.
    #[test]
    fn each_group_is_cut_with_its_own_setup() {
        use craft_geom::{Rect, shapes};
        use vectorcraft_color::{Color, Paint};
        use vectorcraft_cutjob::{GroupSetup, Grouping, builtin_materials};
        use vectorcraft_doc::{Appearance, LayerColor, Node};
        let mut d = Document::new(500.0, 500.0);
        let bottom = d.layers[0].id;
        let gold = Node::layer(d.alloc_id(), "Gold", LayerColor::Preset(1));
        let gold = d.insert(None, usize::MAX, gold).unwrap();
        let red = Appearance::basic(Paint::None, Paint::solid(Color::rgb(1.0, 0.0, 0.0)), 1.0);
        for (layer, x) in [(bottom, 10.0), (gold, 100.0), (gold, 200.0)] {
            let sq = Node::path(d.alloc_id(), shapes::rectangle(Rect::new(x, 10.0, x + 20.0, 30.0)), red.clone());
            d.insert(Some(layer), usize::MAX, sq).unwrap();
        }
        let card = builtin_materials().into_iter().find(|m| m.name == "Cardstock").unwrap();
        setups::set_layer_setup(d.node_mut(gold).unwrap(), Some(&GroupSetup::of_material(&card)));
        let by_layer = CuttingSettings { grouping: Grouping::Layer, ..CuttingSettings::default() };
        set_settings(&mut d, &by_layer);
        let job = build_job(&d).unwrap();
        assert_eq!(job.operations.len(), 2, "the document's cut and Gold's: {:?}", job.operations);
        let tool = |i: usize| &job.operations[job.paths[i].op].tool;
        assert!(tool(0).same_setup(&by_layer.operations.cut), "the first layer: the document's");
        assert!(tool(1).same_setup(&card.cut) && tool(2).same_setup(&card.cut), "Gold's own");
        let materials: Vec<Option<&str>> = job.groups.iter().map(|g| g.material.as_deref()).collect();
        assert_eq!(materials, [None, Some("Cardstock")]);
        // Cut by colour, the layer's setup isn't used; the colour's is.
        let mut by_colour = CuttingSettings { grouping: Grouping::Color, ..CuttingSettings::default() };
        set_settings(&mut d, &by_colour);
        let job = build_job(&d).unwrap();
        assert_eq!(job.operations.len(), 1, "one colour, the document's setup");
        by_colour.color_setups.insert("#ff0000".into(), GroupSetup::of_material(&card));
        set_settings(&mut d, &by_colour);
        let job = build_job(&d).unwrap();
        assert!(job.operations.len() == 1 && job.operations[0].tool.same_setup(&card.cut));
        assert_eq!(job.groups[0].material.as_deref(), Some("Cardstock"));
    }

    /// C8.2, C8.3: weeding comes after each group's own paths, the box last, made by the job
    /// (node 0), with that group's cut.
    #[test]
    fn weeding_follows_each_group() {
        use craft_geom::{Rect, shapes};
        use vectorcraft_doc::{Appearance, LayerColor, Node};
        let mut d = Document::new(500.0, 500.0);
        let bottom = d.layers[0].id;
        let top = Node::layer(d.alloc_id(), "Second", LayerColor::Preset(1));
        let top = d.insert(None, usize::MAX, top).unwrap();
        for (layer, x) in [(bottom, 50.0), (top, 300.0)] {
            let sq = Node::path(d.alloc_id(), shapes::rectangle(Rect::new(x, 50.0, x + 60.0, 110.0)), Appearance::default());
            d.insert(Some(layer), usize::MAX, sq).unwrap();
        }
        let s = CuttingSettings {
            grouping: vectorcraft_cutjob::Grouping::Layer,
            weed_box: true,
            weed_lines: true,
            weed_lines_smart: false,
            ..CuttingSettings::default()
        };
        set_settings(&mut d, &s);
        let job = build_job(&d).unwrap();
        // Each group: its square, four weed lines, its box.
        assert_eq!(job.paths.len(), 2 * 6, "{:?}", job.paths.iter().map(|p| p.source.node).collect::<Vec<_>>());
        assert_eq!(job.groups[1].start, 6);
        for g in [0, 6] {
            assert_ne!(job.paths[g].source.node, 0, "the design first");
            assert!(job.paths[g + 1..g + 6].iter().all(|p| p.source == weed::SOURCE));
            assert!(job.paths[g + 5].closed, "the box last");
        }
        set_settings(&mut d, &CuttingSettings { weed_box: false, weed_lines: false, ..s });
        assert_eq!(build_job(&d).unwrap().paths.len(), 2, "off: the design alone");
    }

    #[test]
    fn a_missing_artboard_is_an_error() {
        let mut d = Document::new(100.0, 100.0);
        set_settings(&mut d, &CuttingSettings { artboard: 3, ..CuttingSettings::default() });
        assert_eq!(build_job(&d), Err(BuildError::NoArtboard(3)));
    }
}
