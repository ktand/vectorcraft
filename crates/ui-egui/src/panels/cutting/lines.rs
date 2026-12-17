//! Fork: the panels that add cut lines to cut the art out (C12.2, one panel each since C14.9): the
//! Contour panel, a contour round the art (C11.1); the Stencil panel, stencil bridges (C11.5); and
//! the Weeding panel, weeding's box and lines (C8.2, C8.3); and the Vinyl Layers panel, a design
//! made into layered vinyl (C18.30). The designs made from the art (sketch
//! fill, rhinestones, puzzles) are in [`super::patterns`].

use craft::color_ui::ui::{ColorPopover, PickedColor};
use craft::theme::{Rgba, Srgba};
use craft::ui::contract::{Bind, ShowContainer as _};
use craft::ui::form::Field;
use egui::Ui;
use serde_json::{Value, json};

use super::{Num, mm_row, set};
use crate::VectorcraftApp;
use crate::panels::section;

/// The Contour panel: the id is the one Cut Lines had, so a saved workspace still opens it.
pub const ID: &str = "cuttingLines";
pub const STENCIL_ID: &str = "cuttingStencil";
pub const WEEDING_ID: &str = "cuttingWeeding";
pub const VINYL_ID: &str = "cuttingVinyl";

/// Weeding (C8.2, C8.3): a box round the design and lines from it in to the design, cut by the
/// job (not added to the art), so vinyl's waste comes away easily.
fn weeding_rows(app: &mut VectorcraftApp, ui: &mut Ui, info: &Value) {
    let s = &info["settings"];
    super::intro(
        ui,
        tl!("For vinyl: extra cuts that make the waste round the design easy to peel away. They are added to the cut, not to your art."),
    );
    let boxed = s["weedBox"].as_bool() == Some(true);
    if super::check_hint(ui, "Weed Box", boxed, "A box cut round the design, Margin mm out.") {
        set(app, json!({ "weedBox": !boxed }));
    }
    if boxed {
        let margin = s["weedMarginMm"].as_f64().unwrap_or(3.0);
        if let Some(v) = mm_row(ui, tl!("Margin"), "weed-margin", margin, 0.0) {
            set(app, json!({ "weedMarginMm": v.clamp(0.0, 50.0) }));
        }
    }
    let lines = s["weedLines"].as_bool() == Some(true);
    if super::check_hint(
        ui,
        "Weed Lines",
        lines,
        "Lines from the box in towards the design, stopping just short of it, so the waste comes off in strips.",
    ) {
        set(app, json!({ "weedLines": !lines }));
    }
    if lines {
        // C18.24: smart lines through the design's gaps (the default), or evenly spaced.
        let smart = s["weedLinesSmart"].as_bool() != Some(false);
        super::indented(ui, true, |ui| {
            if super::check_hint(
                ui,
                "Smart Placement",
                smart,
                "Lines right across the waste through the gaps between the design's pieces, splitting it into strips no larger than Strip Size; off: evenly spaced lines in to the design.",
            ) {
                set(app, json!({ "weedLinesSmart": !smart }));
            }
            // C18.26: also a line through every gap between pieces, such as between letters.
            let between = s["weedLinesBetween"].as_bool() != Some(false);
            if smart
                && super::check_hint(
                    ui,
                    "Between Pieces",
                    between,
                    "Also a line through every gap between the design's pieces, such as between letters, however small the strips already are.",
                )
            {
                set(app, json!({ "weedLinesBetween": !between }));
            }
        });
        let spacing = s["weedLineSpacingMm"].as_f64().unwrap_or(0.0);
        let label = if smart { tl!("Strip Size") } else { tl!("Spacing") };
        if let Some(v) = mm_row(ui, label, "weed-spacing", spacing, 0.0) {
            // C18.24: no strip is narrower than the smallest size; 0 stays 0 (50 mm).
            let least = vectorcraft_cutting::weed::SMALLEST_STRIP_MM;
            let v = if smart && v > 0.0 { v.max(least) } else { v };
            set(app, json!({ "weedLineSpacingMm": v.clamp(0.0, 200.0) }));
        }
        if smart {
            super::note(ui, tl!("Strip Size 10–200 mm, or 0 for 50 mm. Weeding Map… in Send to Cutter shows the strips."));
        } else {
            super::note(ui, tl!("Spacing 0: one line in from the middle of each side."));
        }
    }
}

/// What the Contour section keeps between frames: the distance and holes asked for, and what the
/// last Add Contour said.
#[derive(Clone, Debug)]
struct ContourChoice {
    offset_mm: f64,
    holes: bool,
    /// C11.7: a placed image is gone round its picture, not its frame.
    pictures: bool,
    /// How far from an image's background colour a pixel may be and still be background, percent.
    tolerance: f64,
    /// C11.8: the background's colour is the one given, not the one read from the image's edge.
    own_background: bool,
    /// The background's colour (RGB): the one picked or, until one is, the one the last contour
    /// read from an image.
    background: [u8; 3],
    note: Option<(bool, String)>,
}

impl Default for ContourChoice {
    fn default() -> Self {
        ContourChoice {
            offset_mm: vectorcraft_cutting::contour::DEFAULT_OFFSET_MM,
            holes: false,
            pictures: true,
            tolerance: vectorcraft_cutting::contour::picture::DEFAULT_TOLERANCE,
            own_background: false,
            background: [u8::MAX; 3],
            note: None,
        }
    }
}

/// What a contour step said: `done`, and in the warning tone the images it went round the frame of
/// though their picture was asked for, with why (C11.7).
fn said(r: &Value, done: String) -> (bool, String) {
    let framed: Vec<&str> = r["images"].as_array().into_iter().flatten().filter_map(|i| i["why"].as_str()).collect();
    match framed.first() {
        Some(why) => (true, format!("{done}. {} {} {why}", framed.len(), tl!("images cut round their frame:"))),
        None => (false, done),
    }
}

/// The background colour a contour step read from the first image it took one away from.
fn read_background(r: &Value) -> Option<[u8; 3]> {
    let hex = r["images"].as_array()?.iter().find_map(|i| i["background"].as_str())?;
    let [r, g, b, _] = Rgba::from_hex(hex)?.0;
    Some([r, g, b])
}

/// A cut line round the selected art (C11.1): how far out, whether holes are kept, and Add
/// Contour (`cutting.contour`, one undo step; the art set to No Cut).
fn contour_rows(app: &mut VectorcraftApp, ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    let mut c: ContourChoice = crate::panels::pstate(&ctx, "cutting-contour");
    super::intro(ui, tl!("A cut line round the selected art, for stickers and printed shapes."));
    if let Some(v) = mm_row(ui, tl!("Offset"), "contour-offset", c.offset_mm, 0.0) {
        c.offset_mm = v.clamp(0.0, vectorcraft_cutting::contour::MAX_OFFSET_MM);
    }
    if super::check_hint(ui, "Keep Holes", c.holes, "Also cut round the holes inside the art. Off: only the outside is cut.") {
        c.holes = !c.holes;
    }
    let hint = "A placed image is cut round its picture: what isn't transparent in it, or what isn't its plain background. Off: round its frame.";
    if super::check_hint(ui, "Follow Pictures", c.pictures, hint) {
        c.pictures = !c.pictures;
    }
    if c.pictures {
        let most = vectorcraft_cutting::contour::picture::MAX_TOLERANCE;
        if let Some(v) = super::number_row(ui, tl!("Background Tolerance"), "contour-tolerance", c.tolerance, &Num::whole(0.0..=most).unit("%")) {
            c.tolerance = v.clamp(0.0, most);
        }
    }
    if c.pictures {
        let hint = "Take away this colour, not the one most of the image's edge has: for a picture that covers most of its edge.";
        if super::check_hint(ui, "Set Background Color", c.own_background, hint) {
            c.own_background = !c.own_background;
        }
        if c.own_background {
            let [r, g, b] = c.background;
            let shown = PickedColor::rgb(Srgba::rgb(f32::from(r) / 255.0, f32::from(g) / 255.0, f32::from(b) / 255.0));
            let mut picked = None;
            Field::new(tl!("Background").to_string()).show(ui, |ui, _| {
                picked = ColorPopover::new(tl!("Background"), Bind::given(shown)).show(ui).events.value().map(|p| p.color);
            });
            if let Some(p) = picked {
                c.background = p.to_rgb_array().map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
            }
        }
    }
    let images = if c.pictures { "picture" } else { "frame" };
    let [r, g, b] = c.background;
    let background = c.own_background.then(|| Rgba::rgb(r, g, b).to_hex());
    let selected = app.session.active().is_some_and(|st| !st.selection.is_empty());
    if super::button(ui, tl!("Add Contour"), selected, Some(tl!("A cut line round the selected art; the art itself is set to No Cut."))) {
        let asked = json!({ "offsetMm": c.offset_mm, "holes": c.holes, "images": images, "tolerance": c.tolerance, "background": background });
        c.note = Some(match app.run("cutting.contour", asked) {
            Ok(r) => {
                // The colour read from an image is where a colour of one's own starts.
                if let Some(read) = read_background(&r).filter(|_| !c.own_background) {
                    c.background = read;
                }
                said(&r, format!("{} {}", r["pieces"], tl!("contour lines on the Cut Contour layer")))
            }
            Err(e) => (true, e),
        });
    }
    super::select_hint(ui, selected, "Select the art first.");
    // C18.18: the sticker sheet under a heading of its own, saying what it does.
    section(tl!("Sticker Sheet")).show(ui, |ui, _| {
        super::note(
            ui,
            tl!(
                "In one step: Print & Cut on, a kiss cut round each selected design at the Offset above, a print bleed, and a stronger cut round the whole sheet."
            ),
        );
        // C18.5: the contour, a print bleed, Print & Cut and a cut round the sheet, in one step.
        let hint = tl!(
            "Print & Cut on, a kiss cut round each selected design at the Offset, a print bleed, and a stronger cut round the whole sheet, cut last."
        );
        if super::button(ui, tl!("Make Sticker Sheet"), selected, Some(hint)) {
            let asked =
                json!({ "offsetMm": c.offset_mm.min(20.0), "sheetCut": true, "images": images, "tolerance": c.tolerance, "background": background });
            c.note = Some(match app.run("cutting.stickers", asked) {
                Ok(r) => said(&r, format!("{} {}", r["pieces"], tl!("stickers, and a cut round the sheet"))),
                Err(e) => (true, e),
            });
        }
        super::outcome(ui, c.note.as_ref());
    });
    crate::panels::set_pstate(&ctx, "cutting-contour", c);
}

/// What the Stencil section keeps between frames: the bridges' width and direction, and what the
/// last Add Bridges said.
#[derive(Clone, Debug)]
struct BridgeChoice {
    width_mm: f64,
    horizontal: bool,
    note: Option<(bool, String)>,
}

impl Default for BridgeChoice {
    fn default() -> Self {
        BridgeChoice { width_mm: vectorcraft_cutting::bridges::DEFAULT_WIDTH_MM, horizontal: false, note: None }
    }
}

/// Stencil bridges for the selected art (C11.5): how wide, which way, and Add Bridges
/// (`cutting.bridges`, one undo step; the art set to No Cut and hidden under the stencil).
fn bridge_rows(app: &mut VectorcraftApp, ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    let mut c: BridgeChoice = crate::panels::pstate(&ctx, "cutting-bridges");
    super::intro(ui, tl!("Narrow bridges that keep the middles of letters (the inside of an O) joined to a stencil sheet."));
    let range = vectorcraft_cutting::bridges::WIDTH_MM;
    if let Some(v) = mm_row(ui, tl!("Bridge Width"), "bridge-width", c.width_mm, *range.start()) {
        c.width_mm = v.clamp(*range.start(), *range.end());
    }
    let labels = ["Vertical", "Horizontal"];
    if let Some(i) = super::choice(ui, tl!("Direction"), "bridge-direction", Some(usize::from(c.horizontal)), &labels) {
        c.horizontal = i == 1;
    }
    let selected = app.session.active().is_some_and(|st| !st.selection.is_empty());
    let hint = tl!(
        "Joins each hole's middle (the inside of an O) to the art round it, so a stencil keeps it. The stencil is added over the art, which is hidden and set to No Cut."
    );
    if super::button(ui, tl!("Add Bridges"), selected, Some(hint)) {
        let direction = if c.horizontal { "horizontal" } else { "vertical" };
        c.note = Some(match app.run("cutting.bridges", json!({ "widthMm": c.width_mm, "direction": direction })) {
            Ok(r) if r["unbridged"].as_u64().unwrap_or(0) > 0 => {
                (true, format!("{} {} · {} {}", r["bridges"], tl!("bridges"), r["unbridged"], tl!("holes missed: try the other direction")))
            }
            Ok(r) => (false, format!("{} {}", r["bridges"], tl!("bridges"))),
            Err(e) => (true, e),
        });
    }
    super::select_hint(ui, selected, "Select the art first.");
    super::outcome(ui, c.note.as_ref());
    crate::panels::set_pstate(&ctx, "cutting-bridges", c);
}

/// What the Vinyl Layers panel keeps between frames: the base and overlap asked for, and what the
/// last Make Vinyl Layers said.
#[derive(Clone, Debug, Default)]
struct VinylChoice {
    /// `None`: automatic; `Some("none")`: no base; else a colour's name.
    base: Option<String>,
    overlap_mm: f64,
    note: Option<(bool, String)>,
}

/// Layered vinyl (C18.30): the base colour (automatic, none or one of the selection's colours),
/// the overlap, and Make Vinyl Layers (`cutting.vinylLayers`, one undo step).
fn vinyl_rows(app: &mut VectorcraftApp, ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    let mut c: VinylChoice = crate::panels::pstate(&ctx, "cutting-vinyl");
    super::intro(
        ui,
        tl!(
            "Makes the selected design into layered vinyl: one shape for each colour, what shows of it, each on a layer of its own, stacked on a base that is the whole design's outline."
        ),
    );
    let ids: Vec<vectorcraft_doc::NodeId> = app.session.active().map(|st| st.selection.objects.to_vec()).unwrap_or_default();
    let colours = app.session.active().map(|st| vectorcraft_cutting::layered::colours(&st.doc, &ids)).unwrap_or_default();
    let mut labels: Vec<String> = vec![tl!("Automatic").to_string(), tl!("No Base").to_string()];
    labels.extend(colours.iter().cloned());
    let shown = match c.base.as_deref() {
        None => 0,
        Some("none") => 1,
        Some(name) => colours.iter().position(|n| n == name).map_or(0, |i| i + 2),
    };
    let refs: Vec<&str> = labels.iter().map(String::as_str).collect();
    let mut picked = None;
    Field::new(tl!("Base")).show(ui, |ui, _| picked = super::pick(ui, tl!("Base"), "vinyl-base", Some(shown), &refs));
    if let Some(i) = picked {
        c.base = match i {
            0 => None,
            1 => Some("none".into()),
            _ => colours.get(i - 2).cloned(),
        };
    }
    let (lo, hi) = vectorcraft_cutting::layered::OVERLAP_MM;
    if let Some(v) = mm_row(ui, tl!("Overlap"), "vinyl-overlap", c.overlap_mm, lo) {
        c.overlap_mm = v.clamp(lo, hi);
    }
    super::note(ui, tl!("How far each colour runs under the colours above it. With a base, 0 is usually right."));
    let selected = !ids.is_empty();
    let hint = tl!("Replaces the selected art with one filled shape for each colour, each on a layer of its own; the job is then cut by layer.");
    if super::button(ui, tl!("Make Vinyl Layers"), selected, Some(hint)) {
        let base = c.base.clone().unwrap_or_else(|| "auto".into());
        c.note = Some(match app.run("cutting.vinylLayers", json!({ "base": base, "overlapMm": c.overlap_mm })) {
            Ok(r) => {
                let names: Vec<String> =
                    r["layers"].as_array().into_iter().flatten().filter_map(|l| l["name"].as_str().map(str::to_string)).collect();
                (false, format!("{} {}: {}", names.len(), tl!("layers, bottom first"), names.join(", ")))
            }
            Err(e) => (true, e),
        });
        c.base = None;
    }
    super::select_hint(ui, selected, "Select the design first.");
    super::outcome(ui, c.note.as_ref());
    crate::panels::set_pstate(&ctx, "cutting-vinyl", c);
}

/// The Vinyl Layers panel.
pub fn show_vinyl(app: &mut VectorcraftApp, ui: &mut Ui) {
    if super::has_document(app, ui) {
        vinyl_rows(app, ui);
    }
}

/// The Contour panel.
pub fn show(app: &mut VectorcraftApp, ui: &mut Ui) {
    if super::has_document(app, ui) {
        contour_rows(app, ui);
    }
}

/// The Stencil panel.
pub fn show_stencil(app: &mut VectorcraftApp, ui: &mut Ui) {
    if super::has_document(app, ui) {
        bridge_rows(app, ui);
    }
}

/// The Weeding panel.
pub fn show_weeding(app: &mut VectorcraftApp, ui: &mut Ui) {
    if !super::has_document(app, ui) {
        return;
    }
    let Ok(info) = app.session.execute("cutting.settings.get", &json!({})) else { return };
    weeding_rows(app, ui, &info);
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

    /// C8.2, C8.3: the weeding switches, their numbers shown once they are on.
    #[test]
    fn the_panel_switches_weeding_on() {
        let which = Rc::new(Cell::new(show_weeding as Show));
        let mut p = panel(app(Some((200, 200))), &which);
        assert!(has(&p, "Weed Box") && has(&p, "Weed Lines"), "{:?}", p.texts());
        assert!(!has(&p, "Margin") && !has(&p, "Spacing"), "off: no numbers");
        run(&mut p, "cutting.settings.set", json!({"weedBox": true, "weedLines": true, "weedMarginMm": 5}));
        // C18.24: smart placement at first, its strip size; off, the even spacing.
        assert!(has(&p, "Margin") && has(&p, "Strip Size") && has(&p, "Smart Placement") && has(&p, "Between Pieces"), "{:?}", p.texts());
        run(&mut p, "cutting.settings.set", json!({"weedLinesSmart": false}));
        assert!(has(&p, "Spacing") && !has(&p, "Strip Size") && !has(&p, "Between Pieces"), "{:?}", p.texts());
        assert!(p.app().run("cutting.settings.set", json!({"weedMarginMm": 80})).is_err(), "out of range");
    }

    /// C18.30: the Vinyl Layers panel lists the selection's colours as bases; Make Vinyl Layers
    /// replaces the art with a layer for each colour.
    #[test]
    fn the_panel_makes_vinyl_layers() {
        let which = Rc::new(Cell::new(show_vinyl as Show));
        let mut p = panel(app(Some((300, 300))), &which);
        assert!(has(&p, "Make Vinyl Layers") && has(&p, "Select the design first."), "{:?}", p.texts());
        run(&mut p, "shape.ellipse", json!({"x": 10, "y": 10, "width": 100, "height": 80}));
        run(&mut p, "stroke.set", json!({"weight": 6}));
        assert!(has(&p, "Automatic"), "{:?}", p.texts());
        let made = run(&mut p, "cutting.vinylLayers", json!({}));
        assert!(!made["layers"].as_array().unwrap().is_empty(), "{made}");
        assert!(p.app().session.active().unwrap().doc.layers.iter().any(|l| l.name.as_deref().is_some_and(|n| n.ends_with("(base)"))));
    }

    /// C11.1: the Contour section; Add Contour works on the selection.
    #[test]
    fn the_panel_adds_a_contour() {
        let which = Rc::new(Cell::new(show as Show));
        let mut p = panel(app(Some((300, 300))), &which);
        assert!(has(&p, "Add Contour") && has(&p, "Keep Holes"), "{:?}", p.texts());
        // C11.7: images are gone round their picture unless it is turned off.
        assert!(has(&p, "Follow Pictures") && has(&p, "Background Tolerance"), "{:?}", p.texts());
        run(&mut p, "shape.rectangle", json!({"x": 10, "y": 10, "width": 50, "height": 50}));
        run(&mut p, "cutting.contour", json!({"offsetMm": 2}));
        assert!(p.app().session.active().unwrap().doc.layers.iter().any(|l| l.name.as_deref() == Some("Cut Contour")));
    }

    /// C11.8: a background colour of one's own is the one taken away. The image is ink but for a
    /// white strip down its left: with white set (the field's first colour), the contour goes
    /// round the ink; read from the image's edge, the ink is the background, and it goes round
    /// the strip.
    #[test]
    fn a_set_background_colour_is_the_one_taken_away() {
        let which = Rc::new(Cell::new(show as Show));
        let mut p = panel(app(Some((600, 600))), &which);
        let strip = image::RgbaImage::from_fn(100, 100, |x, _| image::Rgba(if x < 20 { [255, 255, 255, 255] } else { [20, 40, 160, 255] }));
        let mut png = Vec::new();
        image::DynamicImage::ImageRgba8(strip).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
        let data = vectorcraft_format::base64_encode(&png);
        run(&mut p, "file.place", json!({"name": "strip.png", "dataBase64": data, "at": [300, 300], "link": false}));
        let widths = |p: &Panel| -> Vec<f64> {
            let app = p.app();
            let doc = &app.session.active().unwrap().doc;
            let layer = doc.layers.iter().find(|l| l.name.as_deref() == Some("Cut Contour")).unwrap();
            layer.children().unwrap().iter().map(|n| n.geometric_bounds().unwrap().width()).collect()
        };
        assert!(!has(&p, "Background"), "no colour field until one is asked for: {:?}", p.texts());
        p.click("Set Background Color");
        assert!(has(&p, "Background"), "{:?}", p.texts());
        p.click("Add Contour");
        p.click("Set Background Color");
        p.click("Add Contour");
        let w = widths(&p);
        assert_eq!(w.len(), 2, "{w:?}");
        assert!(w[0] > 2.0 * w[1], "round the ink, wider than round the strip: {w:?}");
    }

    /// C11.5: the Stencil section; Add Bridges works on the selection.
    #[test]
    fn the_panel_adds_bridges() {
        let which = Rc::new(Cell::new(show_stencil as Show));
        let mut p = panel(app(Some((300, 300))), &which);
        assert!(has(&p, "Add Bridges") && has(&p, "Vertical"), "{:?}", p.texts());
        run(&mut p, "shape.rectangle", json!({"x": 10, "y": 10, "width": 50, "height": 50}));
        let r = run(&mut p, "cutting.bridges", json!({}));
        assert_eq!(r["bridges"], json!(0), "a square has no hole");
    }
}
