//! Fork: the outline of the picture in a placed image (C11.7), for a contour that follows the
//! picture and not the image's frame: a sticker cut round a logo, not round the rectangle it came
//! in.
//!
//! What is picture and what is not is read from the pixels:
//!
//! - an image with transparency: its pixels that are at least half opaque;
//! - an image without: its plain background is taken away. The background's colour is the one
//!   most of the image's rim has (or the one given), and the background is what can be reached
//!   from the rim through pixels within the tolerance of that colour. A white highlight inside the
//!   picture is not background: it can't be reached from the rim.
//!
//! The pixels kept are outlined with fitted curves ([`vectorcraft_trace::opaque_outline`]) and
//! mapped to the document. An image whose background can't be told (a photo to its edges) has no
//! such outline: the caller goes round its frame, and says so.

use std::collections::BTreeMap;

use craft_geom::{Affine, PathData};
use vectorcraft_doc::{Document, ImageObject};
use vectorcraft_trace::{OUTLINE_MAX_PIXELS, Raster, opaque_outline};

use crate::placement::MM_PER_PT;

/// How far a pixel's colour may be from the background's and still be background, percent of the
/// whole range of a channel, by default: enough for the noise a JPEG leaves in a plain colour.
pub const DEFAULT_TOLERANCE: f64 = 10.0;
/// The most the tolerance can be, percent.
pub const MAX_TOLERANCE: f64 = 50.0;
/// A piece of picture smaller than this both ways is left out, mm: a speck of noise in the
/// background would else get a cut line of its own.
pub const SPECK_MM: f64 = 1.0;
/// The share of the rim that must be background for the image to have one.
const RIM_SHARE: usize = 4;

/// What told the picture from what is round it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    /// The image's transparency.
    Transparency,
    /// A plain background of this colour (RGB), taken away.
    Background([u8; 3]),
}

/// A pixel that is not picture: transparent, or within `reach` of the background on every channel.
fn is_background(p: &[u8], bg: [u8; 3], reach: i32) -> bool {
    match p {
        [r, g, b, a] => *a < 128 || [(*r, bg[0]), (*g, bg[1]), (*b, bg[2])].iter().all(|(c, k)| (i32::from(*c) - i32::from(*k)).abs() <= reach),
        _ => false,
    }
}

/// The indices of the pixels on the rim of a `w × h` image (a corner may come twice).
fn rim(w: usize, h: usize) -> impl Iterator<Item = usize> {
    let rows = (0..w).flat_map(move |x| [x, (h - 1) * w + x]);
    let cols = (0..h).flat_map(move |y| [y * w, y * w + w - 1]);
    rows.chain(cols)
}

/// The colour most of the rim has: the mean of the fullest of the 32-steps-a-channel bins the
/// rim's opaque pixels fall in.
fn rim_colour(rgba: &[u8], w: usize, h: usize) -> Option<[u8; 3]> {
    let mut bins: BTreeMap<[u8; 3], (u64, [u64; 3])> = BTreeMap::new();
    for i in rim(w, h) {
        if let Some(&[r, g, b, a]) = rgba.get(i * 4..i * 4 + 4)
            && a >= 128
        {
            let bin = bins.entry([r >> 3, g >> 3, b >> 3]).or_default();
            bin.0 += 1;
            for (sum, c) in bin.1.iter_mut().zip([r, g, b]) {
                *sum += u64::from(c);
            }
        }
    }
    let (n, sums) = bins.into_values().max_by_key(|(n, _)| *n)?;
    Some(sums.map(|s| u8::try_from(s / n.max(1)).unwrap_or(u8::MAX)))
}

/// The picture of an opaque image as a mask (255 picture, 0 background), with the background's
/// colour, or why the image has no plain background.
fn without_background(img: &Raster, background: Option<[u8; 3]>, tolerance: f64) -> Result<(Vec<u8>, [u8; 3]), String> {
    let (w, h) = (img.width as usize, img.height as usize);
    let reach = (tolerance.clamp(0.0, MAX_TOLERANCE) * 2.55).round() as i32;
    let bg = match background {
        Some(c) => c,
        None => rim_colour(&img.rgba, w, h).ok_or("its edge has no colour")?,
    };
    let pixel = |i: usize| img.rgba.get(i * 4..i * 4 + 4).is_some_and(|p| is_background(p, bg, reach));
    let mut reached = vec![false; w * h];
    let mut todo: Vec<usize> = vec![];
    let mut seeds = 0;
    for i in rim(w, h) {
        if pixel(i) && !reached[i] {
            reached[i] = true;
            todo.push(i);
            seeds += 1;
        }
    }
    // The rim is 2(w + h) − 4 pixels.
    let around = (2 * (w + h)).saturating_sub(4).max(1);
    if seeds == 0 || (background.is_none() && seeds * RIM_SHARE < around) {
        return Err(if background.is_some() { "the background colour isn't at its edge" } else { "it has no plain background" }.into());
    }
    let mut count = seeds;
    while let Some(i) = todo.pop() {
        let (x, y) = (i % w, i / w);
        let next = [(x > 0).then(|| i - 1), (x + 1 < w).then(|| i + 1), (y > 0).then(|| i - w), (y + 1 < h).then(|| i + w)];
        for j in next.into_iter().flatten() {
            if !reached[j] && pixel(j) {
                reached[j] = true;
                todo.push(j);
                count += 1;
            }
        }
    }
    if count == w * h {
        return Err("it is all background".into());
    }
    Ok((reached.into_iter().map(|r| if r { 0 } else { 255 }).collect(), bg))
}

/// The outline of the picture in the image `im` of `d`, in document points, and what told the
/// picture from the rest; or why there is none, to say when the frame is cut instead. With a
/// `background` colour that colour is taken away from the rim in, in an image with transparency
/// too; without one, an image with transparency is read by its transparency alone. `tolerance` is
/// in percent (0–[`MAX_TOLERANCE`]).
pub fn outline(d: &Document, im: &ImageObject, background: Option<[u8; 3]>, tolerance: f64) -> Result<(PathData, Edge), String> {
    let blob = im.pixels.as_deref().or_else(|| d.images.get(&im.key)).ok_or("its pixels are missing")?;
    let img = Raster::decode_to_fit(&blob.bytes).map_err(|e| e.to_string())?;
    let img = if u64::from(img.width) * u64::from(img.height) > OUTLINE_MAX_PIXELS { Raster::fitted(&img, OUTLINE_MAX_PIXELS) } else { img };
    let transparent = img.rgba.as_chunks::<4>().0.iter().any(|p| p[3] < 128);
    let (mask, edge) = if transparent && background.is_none() {
        (img.rgba.as_chunks::<4>().0.iter().map(|p| p[3]).collect(), Edge::Transparency)
    } else {
        let (mut mask, bg) = without_background(&img, background, tolerance)?;
        // A transparent pixel the rim doesn't reach (a window in the picture) is no picture either.
        for (m, p) in mask.iter_mut().zip(img.rgba.as_chunks::<4>().0) {
            if p[3] < 128 {
                *m = 0;
            }
        }
        (mask, Edge::Background(bg))
    };
    let traced = opaque_outline(img.width, img.height, mask).map_err(|e| e.to_string())?.ok_or("it is all picture")?;
    let to_doc =
        im.xf * Affine::scale_non_uniform(f64::from(im.width) / f64::from(img.width.max(1)), f64::from(im.height) / f64::from(img.height.max(1)));
    let placed = traced.transformed(to_doc);
    let speck = SPECK_MM / MM_PER_PT;
    let kept: Vec<_> = placed
        .subpaths
        .into_iter()
        .filter(|s| PathData::single(s.clone()).bounds().is_some_and(|b| b.width() >= speck || b.height() >= speck))
        .collect();
    if kept.is_empty() {
        return Err("it has no picture to go round".into());
    }
    Ok((PathData::new(kept), edge))
}

#[cfg(test)]
mod tests {
    use craft_geom::{Point, Shape};
    use vectorcraft_doc::{ImageBlob, Node, NodeId, NodeKind};

    use super::*;
    use crate::contour::{Followed, Images, Options, contour_of};

    const WHITE: [u8; 4] = [255, 255, 255, 255];
    const INK: [u8; 4] = [20, 40, 160, 255];
    const CLEAR: [u8; 4] = [0, 0, 0, 0];

    /// A document with the `side × side` image `pixel` draws, placed at (100, 100), 2 pt a pixel.
    fn placed(side: u32, pixel: impl Fn(u32, u32) -> [u8; 4]) -> (Document, NodeId) {
        let mut d = Document::new(600.0, 600.0);
        let layer = d.layers[0].id;
        let png = Raster::from_fn(side, side, pixel).encode_png();
        d.images.insert(
            "pic".into(),
            ImageBlob { mime: "image/png".into(), bytes: std::sync::Arc::new(png), proxy: None, file_font: Default::default() },
        );
        let xf = Affine::translate((100.0, 100.0)) * Affine::scale(2.0);
        let obj = ImageObject { key: "pic".into(), width: side, height: side, xf, link: None, placement: Default::default(), pixels: None };
        let pic = Node::new(d.alloc_id(), NodeKind::Image(Box::new(obj)));
        let id = d.insert(Some(layer), usize::MAX, pic).unwrap();
        (d, id)
    }

    /// Whether pixel (x, y) is in the disc of radius 30 in the middle of a 100-pixel image.
    fn in_disc(x: u32, y: u32) -> bool {
        let (dx, dy) = (f64::from(x) - 49.5, f64::from(y) - 49.5);
        dx.hypot(dy) < 30.0
    }

    /// The document point at the middle of pixel (x, y).
    fn at(x: u32, y: u32) -> Point {
        Point::new(100.0 + 2.0 * (f64::from(x) + 0.5), 100.0 + 2.0 * (f64::from(y) + 0.5))
    }

    fn tight(images: Images) -> Options {
        Options { offset_mm: 0.5, holes: true, images }
    }

    #[test]
    fn a_transparent_image_is_cut_round_what_shows() {
        let (d, id) = placed(100, |x, y| if in_disc(x, y) { INK } else { CLEAR });
        let c = contour_of(&d, &[id], tight(Images::default())).unwrap();
        assert_eq!(c.images, vec![(id, Followed::Picture(Edge::Transparency))]);
        let line = c.path.to_bezpath();
        assert!(line.winding(at(50, 50)) != 0, "the disc is inside");
        assert!(line.winding(at(3, 3)) == 0 && line.winding(at(50, 8)) == 0, "the clear pixels round it are not");
    }

    #[test]
    fn a_plain_background_is_taken_away_and_white_inside_the_picture_is_kept() {
        // A disc on white with a white dot in its middle: the dot can't be reached from the rim.
        let dot = |x: u32, y: u32| x.abs_diff(50) < 5 && y.abs_diff(50) < 5;
        let (d, id) = placed(100, |x, y| if in_disc(x, y) && !dot(x, y) { INK } else { WHITE });
        let c = contour_of(&d, &[id], tight(Images::default())).unwrap();
        assert!(matches!(c.images[..], [(_, Followed::Picture(Edge::Background([r, g, b])))] if r.min(g).min(b) > 240), "{:?}", c.images);
        let line = c.path.to_bezpath();
        assert!(line.winding(at(50, 20 + 5)) != 0 && line.winding(at(3, 3)) == 0, "round the disc, not the frame");
        assert_eq!(c.path.subpaths.len(), 1, "the white dot is no hole");
        // Asked for the frame: the frame.
        let framed = contour_of(&d, &[id], tight(Images::Frame)).unwrap();
        assert_eq!(framed.images, vec![(id, Followed::Frame)]);
        assert!(framed.path.to_bezpath().winding(at(3, 3)) != 0);
    }

    #[test]
    fn a_picture_to_its_edges_is_cut_round_its_frame_and_says_so() {
        // Every rim pixel another colour: no background to take away.
        let (d, id) = placed(64, |x, y| [(x * 4) as u8, (y * 4) as u8, ((x + y) * 2) as u8, 255]);
        let c = contour_of(&d, &[id], tight(Images::default())).unwrap();
        assert!(matches!(c.images[..], [(_, Followed::FrameInstead(_))]), "{:?}", c.images);
        assert!(c.path.to_bezpath().winding(at(1, 1)) != 0, "the frame's corner is inside");
    }

    #[test]
    fn a_speck_in_the_background_gets_no_line_of_its_own() {
        // One stray pixel (2 pt: under a millimetre) far from the disc.
        let (d, id) = placed(100, |x, y| if in_disc(x, y) || (x, y) == (5, 5) { INK } else { WHITE });
        let c = contour_of(&d, &[id], tight(Images::default())).unwrap();
        assert_eq!(c.path.subpaths.len(), 1, "the disc alone");
        assert!(c.path.to_bezpath().winding(at(5, 5)) == 0);
    }

    #[test]
    fn a_given_background_is_the_one_taken_away() {
        // White only down the left side, the rest ink: read from the rim, ink is the background.
        let (d, id) = placed(100, |x, _| if x < 20 { WHITE } else { INK });
        let guessed = contour_of(&d, &[id], tight(Images::default())).unwrap().path.to_bezpath();
        assert!(guessed.winding(at(60, 50)) == 0 && guessed.winding(at(8, 50)) != 0, "the ink taken for background");
        let told = Images::Picture { tolerance: DEFAULT_TOLERANCE, background: Some([255, 255, 255]) };
        let c = contour_of(&d, &[id], tight(told)).unwrap().path.to_bezpath();
        assert!(c.winding(at(60, 50)) != 0 && c.winding(at(8, 50)) == 0, "white taken away, the ink kept");
        // A colour the image hasn't at its edge: the frame, and why.
        let absent = Images::Picture { tolerance: 1.0, background: Some([0, 255, 0]) };
        let c = contour_of(&d, &[id], tight(absent)).unwrap();
        assert!(matches!(c.images[..], [(_, Followed::FrameInstead(_))]), "{:?}", c.images);
        assert!(contour_of(&d, &[id], tight(Images::Picture { tolerance: 80.0, background: None })).is_err(), "out of range");
    }
}
