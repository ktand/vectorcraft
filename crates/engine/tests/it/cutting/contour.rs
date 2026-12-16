//! C11.1: a cut line round the selected art, on the Cut Contour layer, the art set to No Cut, one
//! undo step.

use serde_json::json;
use vectorcraft_engine::Session;

#[test]
fn a_contour_goes_round_the_art() {
    let mut s = Session::new();
    s.execute("file.new", &json!({"width": 400, "height": 400})).unwrap();
    assert!(s.execute("cutting.contour", &json!({})).unwrap_err().to_string().contains("select the art"));
    let rect = s.execute("shape.rectangle", &json!({"x": 100, "y": 100, "width": 100, "height": 60})).unwrap()["id"].clone();
    assert!(s.execute("cutting.contour", &json!({"offsetMm": 80})).is_err(), "out of range");
    assert!(s.execute("cutting.contour", &json!({"holes": "yes"})).is_err());
    let before = s.execute("cutting.job", &json!({})).unwrap()["job"]["paths"].as_array().unwrap().len();
    assert_eq!(before, 1, "the rectangle");
    let r = s.execute("cutting.contour", &json!({"offsetMm": 3})).unwrap();
    assert_eq!(r["pieces"], json!(1), "{r}");
    // The art is No Cut now: the job cuts the contour alone, a little larger than the art.
    let job = s.execute("cutting.job", &json!({})).unwrap();
    let paths = job["job"]["paths"].as_array().unwrap().clone();
    assert_eq!(paths.len(), 1, "{job}");
    assert_eq!(paths[0]["source"]["node"], r["id"], "the contour is what is cut");
    let op = s.execute("cutting.op.get", &json!({"ids": [rect]})).unwrap();
    assert_eq!(op["objects"][0]["op"], json!("none"), "{op}");
    // Again: the same layer.
    s.execute("select.none", &json!({})).unwrap();
    let again = s.execute("cutting.contour", &json!({"ids": [rect], "noCutArt": false})).unwrap();
    assert_eq!(again["layer"], r["layer"]);
    // One undo step each: back to the rectangle alone, cut.
    s.execute("edit.undo", &json!({})).unwrap();
    s.execute("edit.undo", &json!({})).unwrap();
    let job = s.execute("cutting.job", &json!({})).unwrap();
    assert_eq!(job["job"]["paths"].as_array().unwrap().len(), 1);
    assert_eq!(job["job"]["paths"][0]["source"]["node"], rect);
}

/// C18.5: a sticker sheet in one step: Print & Cut on, the contour, the bleed, the sheet cut on its
/// own layer cut last with its stronger setup; one undo step.
#[test]
fn a_sticker_sheet_in_one_step() {
    let mut s = Session::new();
    s.execute("file.new", &json!({"width": 500, "height": 600})).unwrap();
    let a = s.execute("shape.ellipse", &json!({"x": 150, "y": 150, "width": 80, "height": 80})).unwrap()["id"].clone();
    let b = s.execute("shape.rectangle", &json!({"x": 280, "y": 150, "width": 60, "height": 90})).unwrap()["id"].clone();
    assert!(s.execute("cutting.stickers", &json!({"ids": [], "offsetMm": 1})).is_err());
    assert!(s.execute("cutting.stickers", &json!({"ids": [a, b], "offsetMm": 30})).is_err());
    let r = s.execute("cutting.stickers", &json!({"ids": [a, b], "sheetCut": true})).unwrap();
    assert_eq!(r["pieces"], json!(2));
    assert!(r["sheetCut"].is_u64());
    let settings = s.execute("cutting.settings.get", &json!({})).unwrap()["settings"].clone();
    assert_eq!((settings["printAndCut"].clone(), settings["grouping"].clone()), (json!(true), json!("layer")));
    let job = s.execute("cutting.job", &json!({})).unwrap()["job"].clone();
    let groups = job["groups"].as_array().unwrap();
    assert_eq!(groups.last().unwrap()["name"], json!("Sheet Cut"), "cut last: {groups:?}");
    let forces: Vec<f64> = job["operations"].as_array().unwrap().iter().map(|o| o["force"].as_f64().unwrap()).collect();
    assert!(forces.windows(2).any(|w| w[1] > w[0]), "the sheet cut stronger: {forces:?}");
    s.execute("edit.undo", &json!({})).unwrap();
    let settings = s.execute("cutting.settings.get", &json!({})).unwrap()["settings"].clone();
    assert_eq!(settings["printAndCut"], json!(false), "one undo step");
}

/// C11.7: a placed image is gone round its picture (here a disc on white, the white taken away),
/// and round its frame when asked; the result says which.
#[test]
fn a_contour_follows_the_picture_in_an_image() {
    let mut s = Session::new();
    s.execute("file.new", &json!({"width": 600, "height": 600})).unwrap();
    let disc = vectorcraft_trace::Raster::from_fn(120, 120, |x, y| {
        let far = (f64::from(x) - 59.5).hypot(f64::from(y) - 59.5);
        if far < 35.0 { [200, 30, 30, 255] } else { [255, 255, 255, 255] }
    });
    let data = vectorcraft_format::base64_encode(&disc.encode_png());
    let image = s.execute("file.place", &json!({"name": "disc.png", "dataBase64": data, "at": [300, 300], "link": false})).unwrap()["ids"][0].clone();
    let width = |s: &Session, id: &serde_json::Value| {
        let b = s.active().unwrap().doc.node(vectorcraft_doc::NodeId(id.as_u64().unwrap())).unwrap().geometric_bounds().unwrap();
        b.width()
    };
    assert!(s.execute("cutting.contour", &json!({"ids": [image], "images": "outline"})).is_err());
    assert!(s.execute("cutting.contour", &json!({"ids": [image], "background": "white"})).is_err());
    assert!(s.execute("cutting.contour", &json!({"ids": [image], "tolerance": 90})).is_err());
    let picture = s.execute("cutting.contour", &json!({"ids": [image], "offsetMm": 1, "noCutArt": false})).unwrap();
    assert_eq!(picture["images"][0]["followed"], json!("background"), "{picture}");
    assert_eq!(picture["images"][0]["background"], json!("#ffffff"), "{picture}");
    let frame = s.execute("cutting.contour", &json!({"ids": [image], "offsetMm": 1, "noCutArt": false, "images": "frame"})).unwrap();
    assert_eq!(frame["images"][0]["followed"], json!("frame"), "{frame}");
    assert!(frame["images"][0].get("why").is_none(), "asked for: {frame}");
    let (round_picture, round_frame, placed) = (width(&s, &picture["id"]), width(&s, &frame["id"]), width(&s, &image));
    assert!(round_picture < placed && placed < round_frame, "{round_picture} < {placed} < {round_frame}");
    // The sticker sheet's kiss cut follows the picture too.
    let sheet = s.execute("cutting.stickers", &json!({"ids": [image], "offsetMm": 1})).unwrap();
    assert_eq!(sheet["images"][0]["followed"], json!("background"), "{sheet}");
    assert!(width(&s, &sheet["contour"]) < placed);
}
