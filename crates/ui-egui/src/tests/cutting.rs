//! Fork: View › Cutting View on the canvas and in the menus (C2.5).

use egui::{Pos2, vec2};
use serde_json::json;
use vectorcraft_engine::Session;

use crate::VectorcraftApp;

fn app() -> VectorcraftApp {
    let mut app = VectorcraftApp::new(Session::new(), Default::default());
    app.run("file.new", json!({"width": 400, "height": 300})).unwrap();
    app
}

/// Every shape painted, those moved into a paint slot (a list of shapes: the canvas's picture, under the art)
/// among them.
fn flat(shapes: &[egui::epaint::ClippedShape]) -> Vec<&egui::Shape> {
    fn add<'a>(shape: &'a egui::Shape, all: &mut Vec<&'a egui::Shape>) {
        match shape {
            egui::Shape::Vec(list) => list.iter().for_each(|s| add(s, all)),
            other => all.push(other),
        }
    }
    let mut all = Vec::new();
    shapes.iter().for_each(|c| add(&c.shape, &mut all));
    all
}

/// One headless canvas frame on an 800 × 600 window; the texts it painted.
fn frame_texts(app: &mut VectorcraftApp, ctx: &egui::Context) -> Vec<String> {
    let raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))), ..Default::default() };
    let mut out = ctx.run_ui(raw, |ui| crate::canvas::show(app, ui));
    out.textures_delta.clear();
    flat(&out.shapes)
        .into_iter()
        .filter_map(|shape| match shape {
            egui::Shape::Text(t) => Some(t.galley.text().to_string()),
            _ => None,
        })
        .collect()
}

/// The 12 × 12 in mat: numbered each inch along the top and left, its size in a corner, the
/// origin's unit; a custom mat numbered each 50 mm.
#[test]
fn the_cutting_view_draws_the_mat_as_printed() {
    let mut app = app();
    let ctx = crate::testing::ui_context();
    let texts = frame_texts(&mut app, &ctx);
    assert!(!texts.iter().any(|t| t == "12 × 12 in"), "hidden by default: {texts:?}");
    assert!(crate::menus::checked(&app, "view.cutting", &json!({})) != Some(true));
    app.run("view.cutting", json!({})).unwrap();
    assert_eq!(crate::menus::checked(&app, "view.cutting", &json!({})), Some(true));
    app.run("view.setZoom", json!({"zoom": 100})).unwrap();
    let texts = frame_texts(&mut app, &ctx);
    for inch in 1..=11 {
        assert_eq!(texts.iter().filter(|t| **t == inch.to_string()).count(), 2, "{inch} on both edges: {texts:?}");
    }
    assert!(texts.iter().any(|t| t == "12 × 12 in"), "the size");
    assert!(texts.iter().any(|t| t == "in"), "the origin's unit");
    assert!(!texts.iter().any(|t| t == "Off the mat"), "the artboard fits");
    app.run("cutting.settings.set", json!({"offsetMm": [250, 0]})).unwrap();
    assert!(frame_texts(&mut app, &ctx).iter().any(|t| t == "Off the mat"));
    app.run("cutting.settings.set", json!({"mat": "custom", "customMatMm": [200, 300], "offsetMm": [0, 0]})).unwrap();
    let texts = frame_texts(&mut app, &ctx);
    for mm in [50, 100, 150] {
        assert_eq!(texts.iter().filter(|t| **t == mm.to_string()).count(), 2, "{mm} on both edges: {texts:?}");
    }
    assert!(texts.iter().any(|t| t == "200 × 300 mm") && texts.iter().any(|t| t == "mm"), "{texts:?}");
    app.run("view.cutting", json!({})).unwrap();
    assert!(!frame_texts(&mut app, &ctx).iter().any(|t| t == "200 × 300 mm"));
}

/// Is `p` inside the polygon `points`?
fn inside(points: &[Pos2], p: Pos2) -> bool {
    let mut hit = false;
    for (a, b) in points.iter().zip(points.iter().cycle().skip(1)) {
        if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x) {
            hit = !hit;
        }
    }
    hit
}

/// Does `shape` fill `p` with an opaque colour? The canvas's fills are rectangles, closed paths and
/// untextured meshes.
fn covers(shape: &egui::Shape, p: Pos2) -> bool {
    match shape {
        egui::Shape::Rect(r) => r.fill.a() == 255 && r.rect.contains(p),
        egui::Shape::Path(path) => path.closed && path.fill.a() == 255 && inside(&path.points, p),
        egui::Shape::Mesh(mesh) if mesh.texture_id == egui::TextureId::default() => mesh.indices.as_chunks::<3>().0.iter().any(|t| {
            let v = t.map(|i| mesh.vertices[i as usize]);
            v.iter().all(|v| v.color.a() == 255) && inside(&v.map(|v| v.pos), p)
        }),
        _ => false,
    }
}

/// C18.35: the mat shows beside the artboard. The canvas fills the area round the artboards after
/// the fork's first hook ran, and covered a mat drawn there: nothing opaque may be painted over
/// the mat's plate beside the artboard, and the artboard's paper still lies over it.
#[test]
fn the_mat_shows_round_the_artboard() {
    let mut app = app();
    let ctx = crate::testing::ui_context();
    app.run("view.cutting", json!({})).unwrap();
    app.run("view.setZoom", json!({"zoom": 50})).unwrap();
    let raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))), ..Default::default() };
    let mut out = ctx.run_ui(raw, |ui| crate::canvas::show(&mut app, ui));
    out.textures_delta.clear();
    let shapes = flat(&out.shapes);
    let grey = egui::Color32::from_gray(158);
    let (at, plate) = shapes
        .iter()
        .enumerate()
        .find_map(|(i, s)| match s {
            egui::Shape::Path(p) if p.closed && p.fill == grey => Some((i, p)),
            _ => None,
        })
        .expect("the mat's plate");
    let later = &shapes[at + 1..];
    // The artboard's paper, drawn again over the plate: one point on it, one on the mat to its right.
    let paper = later
        .iter()
        .find_map(|s| match s {
            egui::Shape::Path(p) if p.closed && p.fill == egui::Color32::WHITE => Some(egui::Rect::from_points(&p.points)),
            _ => None,
        })
        .expect("the artboard's paper over the mat");
    let (beside, on) = (paper.right_center() + vec2(20.0, 0.0), paper.center());
    assert!(inside(&plate.points, beside) && inside(&plate.points, on), "both on the mat: {paper:?}");
    assert!(!later.iter().any(|s| covers(s, beside)), "the mat is covered beside the artboard");
}

/// Zoomed out, numbers thin out to stay readable rather than overlap.
#[test]
fn labels_thin_out_when_zoomed_out() {
    let mut app = app();
    let ctx = crate::testing::ui_context();
    app.run("view.cutting", json!({})).unwrap();
    app.run("view.setZoom", json!({"zoom": 10})).unwrap();
    let texts = frame_texts(&mut app, &ctx);
    assert!(!texts.iter().any(|t| t == "1"), "{texts:?}");
}

/// C3.6: the job's toolpaths are numbered in cutting order over the mat; the panel's Show
/// Toolpaths hides them.
#[test]
fn the_cutting_view_numbers_the_toolpaths() {
    let mut app = app();
    let ctx = crate::testing::ui_context();
    for x in [10, 150] {
        app.run("shape.rectangle", json!({"x": x, "y": 10, "width": 50, "height": 50})).unwrap();
    }
    // A metric mat, numbered 50, 100…: the paths' numbers stand out from the mat's.
    app.run("cutting.settings.set", json!({"mat": "custom"})).unwrap();
    app.run("view.cutting", json!({})).unwrap();
    app.run("view.setZoom", json!({"zoom": 100})).unwrap();
    let texts = frame_texts(&mut app, &ctx);
    assert!(texts.iter().any(|t| t == "1") && texts.iter().any(|t| t == "2"), "{texts:?}");
    crate::cutting::set_shows_toolpaths(&ctx, false);
    let texts = frame_texts(&mut app, &ctx);
    assert!(!texts.iter().any(|t| t == "2"), "{texts:?}");
}

/// The job is made again only when the document changes, not each frame or selection change.
#[test]
fn the_job_is_kept_until_the_document_changes() {
    let mut app = app();
    let ctx = crate::testing::ui_context();
    let id = app.run("shape.rectangle", json!({"x": 10, "y": 10, "width": 50, "height": 50})).unwrap()["id"].clone();
    let a = crate::cutting::job(&app, &ctx).unwrap();
    app.run("select.set", json!({"ids": [id]})).unwrap();
    assert!(std::sync::Arc::ptr_eq(&a, &crate::cutting::job(&app, &ctx).unwrap()), "selecting keeps it");
    app.run("cutting.op.set", json!({"op": "score"})).unwrap();
    let b = crate::cutting::job(&app, &ctx).unwrap();
    assert!(!std::sync::Arc::ptr_eq(&a, &b), "an edit makes it again");
    let job = &b.as_ref().as_ref().unwrap().job;
    assert_eq!(job.operations[0].kind, vectorcraft_cutjob::OpKind::Score);
}

/// C3.7: playing moves the blade along the run at SPEEDUP times its estimated pace, then stops
/// at the end.
#[test]
fn playback_moves_the_blade_and_stops_at_the_end() {
    use crate::cutting::{Playback, SPEEDUP, playback, set_playback, tick};
    let mut app = app();
    app.run("shape.rectangle", json!({"x": 10, "y": 10, "width": 50, "height": 50})).unwrap();
    let ctx = crate::testing::ui_context();
    let made = crate::cutting::job(&app, &ctx).unwrap();
    let sim = &made.as_ref().as_ref().unwrap().sim;
    let at = |time: f64| {
        let mut got = Playback::default();
        let mut out = ctx.run_ui(egui::RawInput { time: Some(time), ..Default::default() }, |ui| got = tick(ui.ctx(), sim));
        out.textures_delta.clear();
        got
    };
    at(0.0);
    set_playback(&ctx, Playback { mm: Some(0.0), playing: true, last: 0.0 });
    let p = at(0.01);
    let want = 0.01 * SPEEDUP * sim.total_mm / sim.total_seconds;
    assert!(p.playing && (p.mm.unwrap() - want).abs() < 1e-6, "{p:?}, want {want}");
    // Long after: at the end, stopped.
    let mut t = 0.01;
    while playback(&ctx).playing && t < 10_000.0 {
        t += 0.25;
        at(t);
    }
    let p = playback(&ctx);
    assert!(!p.playing && p.mm == Some(sim.total_mm), "{p:?}");
}

/// C7.3: in Cutting View with the toolpaths shown, a bar at the foot of the canvas plays the
/// blade's run; it says where the shared playback is, and hides with the toolpaths and the view.
#[test]
fn the_playback_bar_shows_over_the_canvas_in_cutting_view() {
    let mut app = app();
    app.run("shape.rectangle", json!({"x": 20, "y": 20, "width": 100, "height": 80})).unwrap();
    let ctx = crate::testing::ui_context();
    let twice = |app: &mut VectorcraftApp| {
        frame_texts(app, &ctx);
        frame_texts(app, &ctx)
    };
    assert!(!twice(&mut app).iter().any(|t| t == "Play"), "not in Cutting View");
    app.run("view.cutting", json!({})).unwrap();
    let texts = twice(&mut app);
    assert!(texts.iter().any(|t| t == "Play") && texts.iter().any(|t| t == "Next"), "{texts:?}");
    crate::cutting::set_playback(&ctx, crate::cutting::Playback { mm: Some(1.0), ..Default::default() });
    let texts = twice(&mut app);
    assert!(texts.iter().any(|t| t.contains("· path 1")) && texts.iter().any(|t| t == "Done"), "the shared playback: {texts:?}");
    crate::cutting::set_shows_toolpaths(&ctx, false);
    assert!(!twice(&mut app).iter().any(|t| t == "Play"), "hidden with the toolpaths");
}

/// One headless canvas frame: the closed red lines painted (the cut border), as their screen
/// bounds.
fn red_rings(app: &mut VectorcraftApp, ctx: &egui::Context) -> Vec<egui::Rect> {
    let raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))), ..Default::default() };
    let mut red = egui::Color32::TRANSPARENT;
    let mut out = ctx.run_ui(raw, |ui| {
        // The colour of what is wrong, as the overlay takes it from the theme.
        let env = craft::ui::runtime::env::Env::of(ui);
        red = craft::ui::style::StyleCx::of_env(ui.ctx(), &env).color(env.tokens.color.status.bad.solid).egui();
        crate::canvas::show(app, ui);
    });
    out.textures_delta.clear();
    flat(&out.shapes)
        .into_iter()
        .filter_map(|shape| match shape {
            egui::Shape::Path(p) if p.points.len() == 5 && p.stroke.color == egui::epaint::ColorMode::Solid(red) => {
                Some(egui::Rect::from_points(&p.points))
            }
            _ => None,
        })
        .collect()
}

/// C14.1: View › Show Cut Border draws what can be cut in red, on by default: the mat's cut area,
/// or between the marks for Print & Cut (inside the artboard); off, it goes.
#[test]
fn the_cut_border_shows_what_can_be_cut() {
    let mut app = VectorcraftApp::new(Session::new(), Default::default());
    app.run("file.new", json!({"width": 612, "height": 792})).unwrap();
    let ctx = crate::testing::ui_context();
    app.ui_ctx = Some(ctx.clone());
    app.run("view.cutting", json!({})).unwrap();
    app.run("view.setZoom", json!({"zoom": 50})).unwrap();
    assert_eq!(crate::menus::checked(&app, crate::cutting::CUT_BORDER_COMMAND, &json!({})), Some(true));
    let mat = red_rings(&mut app, &ctx);
    assert_eq!(mat.len(), 1, "{mat:?}");
    app.run("cutting.settings.set", json!({"printAndCut": true})).unwrap();
    let marks = red_rings(&mut app, &ctx);
    assert_eq!(marks.len(), 1);
    assert!(marks[0].width() < mat[0].width() && marks[0].height() < mat[0].height(), "between the marks: {marks:?} in {mat:?}");
    app.run(crate::cutting::CUT_BORDER_COMMAND, json!({})).unwrap();
    assert!(red_rings(&mut app, &ctx).is_empty(), "switched off");
    assert_eq!(crate::menus::checked(&app, crate::cutting::CUT_BORDER_COMMAND, &json!({})), Some(false));
}

/// C18.33: with the cut moved into a corner, the cutting view says so (its toolpaths stay over the
/// art); not for Print & Cut, which isn't moved.
#[test]
fn the_cutting_view_says_the_cut_goes_into_a_corner() {
    let mut app = app();
    let ctx = crate::testing::ui_context();
    app.run("view.cutting", json!({})).unwrap();
    app.run("view.setZoom", json!({"zoom": 100})).unwrap();
    let note = "Cut into the top right corner: see Send to Cutter";
    assert!(!frame_texts(&mut app, &ctx).iter().any(|t| t.starts_with("Cut into")));
    app.run("cutting.settings.set", json!({"jobCorner": "topRight"})).unwrap();
    let texts = frame_texts(&mut app, &ctx);
    assert!(texts.iter().any(|t| t == note), "{texts:?}");
    app.run("cutting.settings.set", json!({"printAndCut": true})).unwrap();
    assert!(!frame_texts(&mut app, &ctx).iter().any(|t| t.starts_with("Cut into")));
}

/// A mirrored job (heat transfer vinyl) shows its toolpaths over the art on the canvas, not
/// flipped across the artboard: only what is sent is mirrored. So does a job moved into a corner of
/// the mat (C18.33): only what is sent is moved, mirrored or not.
#[test]
fn a_mirrored_or_moved_jobs_toolpaths_lie_on_the_art() {
    let mut app = app();
    app.run("shape.rectangle", json!({"x": 20, "y": 30, "width": 40, "height": 40})).unwrap();
    let first = |app: &mut VectorcraftApp| {
        let made = app.run("cutting.job", json!({})).unwrap();
        let p = made["job"]["paths"][0]["points"]
            .as_array()
            .unwrap()
            .iter()
            .map(|q| (q[0].as_f64().unwrap(), q[1].as_f64().unwrap()))
            .collect::<Vec<_>>();
        let moved = [made["movedMm"][0].as_f64().unwrap(), made["movedMm"][1].as_f64().unwrap()];
        let st = app.session.active().unwrap();
        let pl = vectorcraft_cutting::placement::place(&vectorcraft_cutting::settings(&st.doc), &st.doc).unwrap();
        let to_doc = crate::canvas::cutting_overlay::toolpaths_to_doc(app, &pl, moved);
        (moved, p.into_iter().map(|(x, y)| to_doc * craft_geom::Point::new(x, y)).collect::<Vec<_>>())
    };
    let inside = |q: &craft_geom::Point| q.x > 19.0 && q.x < 61.0 && q.y > 29.0 && q.y < 71.0;
    let (moved, plain) = first(&mut app);
    assert_eq!(moved, [0.0, 0.0]);
    assert!(plain.len() >= 4, "the square's corners: {plain:?}");
    assert!(plain.iter().all(inside), "{plain:?}");
    app.run("cutting.settings.set", json!({"mirror": true})).unwrap();
    let (_, mirrored) = first(&mut app);
    assert_eq!(mirrored.len(), plain.len());
    assert!(mirrored.iter().all(inside), "over the art: {mirrored:?}");
    for mirror in [true, false] {
        app.run("cutting.settings.set", json!({"mirror": mirror, "jobCorner": "bottomRight"})).unwrap();
        let (moved, cornered) = first(&mut app);
        assert!(moved[0] > 100.0 && moved[1] > 100.0, "the job did move: {moved:?}");
        assert_eq!(cornered.len(), plain.len());
        assert!(cornered.iter().all(inside), "over the art, mirrored {mirror}: {cornered:?}");
    }
}
