//! Fork: the contour cut (C11.1): a cut line round the selected art, a set distance out
//! (`vectorcraft_cutting::contour`), on the document's Cut Contour layer, as one undo step. The
//! art itself is set to No Cut by default: a sticker is printed, and only the line round it is
//! cut. A placed image is gone round its picture (C11.7): what isn't transparent, or isn't its
//! plain background; the result says what was followed for each, and why when it was the frame.

use serde_json::{Value, json};
use vectorcraft_cutjob::Op;
use vectorcraft_cutting::contour::picture::{DEFAULT_TOLERANCE, Edge, MAX_TOLERANCE};
use vectorcraft_cutting::contour::{
    DEFAULT_OFFSET_MM, Followed, Images, MAX_OFFSET_MM, Options, contour_layer, contour_layer_node, contour_node, contour_of,
};
use vectorcraft_cutting::ops::set_own_op;
use vectorcraft_doc::NodeId;

use super::{CommandSpec, Result, Session, bad, check_numbers, cmd, has_doc};

const CMD: &str = "cutting.contour";

pub fn specs() -> Vec<CommandSpec> {
    vec![cmd!(
        "cutting.contour",
        "Add Cut Contour",
        [],
        None,
        "{ids?, offsetMm?: 0–50 (default 2), holes?: bool (default false: the outside only), noCutArt?: bool (default true: the art itself set to No Cut), images?: \"picture\" | \"frame\" (default picture: a placed image is gone round what isn't transparent in it or, in one with no transparency, what isn't its plain background; frame: round the rectangle it was placed as), tolerance?: 0–50 percent (default 10: how far from the background's colour a pixel may be and still be background), background?: \"#rrggbb\" (the background's colour; default: the colour most of the image's rim has)} a cut line round the art of the objects (ids, else the selected ones), offsetMm out with round corners, the pieces that come within it of each other joined, as a path on the Cut Contour layer (made at the top, set to Cut, when there is none), one undo step → {id: the contour path, layer, pieces: how many closed lines, images: [{id, followed: \"transparency\" | \"background\" | \"frame\", background?: \"#rrggbb\" taken away, why?: why its frame was followed when its picture was asked for}]}",
        has_doc,
        add
    )]
}

/// What of an image a contour goes round, from a command's `images`, `tolerance` and `background`.
pub(super) fn images(p: &Value, cmd: &'static str) -> Result<Images> {
    check_numbers(p, &["tolerance"], cmd)?;
    let tolerance = p.get("tolerance").and_then(Value::as_f64).unwrap_or(DEFAULT_TOLERANCE);
    if !(0.0..=MAX_TOLERANCE).contains(&tolerance) {
        return Err(bad(cmd, format!("tolerance must be 0 to {MAX_TOLERANCE} percent, not {tolerance}")));
    }
    let background = match p.get("background") {
        None | Some(Value::Null) => None,
        Some(v) => Some(v.as_str().and_then(rgb).ok_or_else(|| bad(cmd, "background must be a colour written as \"#rrggbb\""))?),
    };
    match p.get("images").map(Value::as_str) {
        None | Some(Some("picture")) => Ok(Images::Picture { tolerance, background }),
        Some(Some("frame")) => Ok(Images::Frame),
        Some(_) => Err(bad(cmd, "images must be \"picture\" or \"frame\"")),
    }
}

/// `#rrggbb` as its three bytes.
fn rgb(text: &str) -> Option<[u8; 3]> {
    let hex = text.strip_prefix('#').filter(|h| h.len() == 6 && h.is_ascii())?;
    let byte = |i: usize| u8::from_str_radix(hex.get(i..i + 2)?, 16).ok();
    Some([byte(0)?, byte(2)?, byte(4)?])
}

/// What a contour followed of each image, as a command's result lists it.
pub(super) fn followed(images: &[(NodeId, Followed)]) -> Value {
    let hex = |c: [u8; 3]| format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]);
    images
        .iter()
        .map(|(id, f)| match f {
            Followed::Picture(Edge::Transparency) => json!({ "id": id.0, "followed": "transparency" }),
            Followed::Picture(Edge::Background(c)) => json!({ "id": id.0, "followed": "background", "background": hex(*c) }),
            Followed::Frame => json!({ "id": id.0, "followed": "frame" }),
            Followed::FrameInstead(why) => json!({ "id": id.0, "followed": "frame", "why": why }),
        })
        .collect()
}

fn add(s: &mut Session, p: &Value) -> Result<Value> {
    check_numbers(p, &["offsetMm"], CMD)?;
    let images = images(p, CMD)?;
    let offset_mm = p.get("offsetMm").and_then(Value::as_f64).unwrap_or(DEFAULT_OFFSET_MM);
    if !(0.0..=MAX_OFFSET_MM).contains(&offset_mm) {
        return Err(bad(CMD, format!("offsetMm must be 0 to {MAX_OFFSET_MM}, not {offset_mm}")));
    }
    let flag = |key: &str, default: bool| match p.get(key) {
        None => Ok(default),
        Some(v) => v.as_bool().ok_or_else(|| bad(CMD, format!("{key} must be true or false"))),
    };
    let (holes, no_cut_art) = (flag("holes", false)?, flag("noCutArt", true)?);
    let ids = super::objects(s, p, CMD)?;
    if ids.is_empty() {
        return Err(bad(CMD, "select the art to go round, or give ids"));
    }
    let made = contour_of(&s.doc()?.doc, &ids, Options { offset_mm, holes, images }).map_err(|e| bad(CMD, e))?;
    let path = made.path;
    let pieces = path.subpaths.len();
    let mut added = None;
    s.edit("Add Cut Contour", |d, _| {
        let layer = match contour_layer(d) {
            Some(l) => l,
            None => {
                let node = contour_layer_node(d);
                d.insert(None, usize::MAX, node).map_err(|e| bad(CMD, e.to_string()))?
            }
        };
        let node = contour_node(d, path.clone());
        added = Some((d.insert(Some(layer), usize::MAX, node).map_err(|e| bad(CMD, e.to_string()))?, layer));
        if no_cut_art {
            for id in &ids {
                if let Some(n) = d.node_mut(*id) {
                    set_own_op(n, Some(Op::NoCut));
                }
            }
        }
        Ok(())
    })?;
    let (id, layer) = added.ok_or_else(|| bad(CMD, "the contour wasn't added"))?;
    Ok(json!({ "id": id.0, "layer": layer.0, "pieces": pieces, "images": followed(&made.images) }))
}
