use tiny_skia::{
    FillRule, FilterQuality, IntSize, LineCap, LineJoin, Mask, Paint, PathBuilder, Pixmap,
    PixmapPaint, StrokeDash, Transform,
};

use crate::color::Color;
use crate::error::{Error, Result};
use crate::geom::{Path, Point, Step};
use crate::scene::{Cap, Clip, Join, Picture, Scene};
use crate::transform::Affine;

/// Pixels, row by row: red, green, blue and alpha, not multiplied with each other.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

/// More pixels than any slide has, and fewer than would take all memory.
const MOST_PIXELS: f64 = 4e8;

fn convert(path: &Path) -> Option<tiny_skia::Path> {
    let mut out = PathBuilder::new();
    for step in &path.0 {
        match *step {
            Step::Move(a) => out.move_to(a.x as f32, a.y as f32),
            Step::Line(a) => out.line_to(a.x as f32, a.y as f32),
            Step::Quad(a, b) => out.quad_to(a.x as f32, a.y as f32, b.x as f32, b.y as f32),
            Step::Cubic(a, b, c) => {
                out.cubic_to(
                    a.x as f32, a.y as f32, b.x as f32, b.y as f32, c.x as f32, c.y as f32,
                );
            }
            Step::Close => out.close(),
        }
    }
    out.finish()
}

fn paint(c: Color) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.set_color_rgba8(c.r, c.g, c.b, c.a);
    paint
}

fn mask(clip: &Clip, scale: f32, width: u32, height: u32) -> Option<Mask> {
    let mut mask = Mask::new(width, height)?;
    let place = Transform::from_scale(scale, scale);
    for (i, path) in clip.paths().iter().enumerate() {
        // Nothing is inside of a line that is none.
        let path = convert(path)?;
        if i == 0 {
            mask.fill_path(&path, FillRule::Winding, true, place);
        } else {
            mask.intersect_path(&path, FillRule::Winding, true, place);
        }
    }
    Some(mask)
}

fn draw_picture(pixels: &mut Pixmap, picture: &Picture, scale: f32, mask: Option<&Mask>) {
    let image = &picture.image;
    let Some(size) = IntSize::from_wh(image.width, image.height) else {
        return;
    };
    let blend = |p: &[u8; 4]| tiny_skia::ColorU8::from_rgba(p[0], p[1], p[2], p[3]).premultiply();
    let data = image.pixels.as_chunks::<4>().0.iter().flat_map(|p| {
        let c = blend(p);
        [c.red(), c.green(), c.blue(), c.alpha()]
    });
    let Some(source) = Pixmap::from_vec(data.collect(), size) else {
        return;
    };
    let place = picture.turned.map(|_| {
        let Affine([a, b, c, d, e, f]) = picture.place().scale(scale.into(), scale.into());
        let (w, h) = (f64::from(image.width), f64::from(image.height));
        let [a, b, c, d, e, f] = [a / w, b / w, c / h, d / h, e, f].map(|v| v as f32);
        Transform::from_row(a, b, c, d, e, f)
    });
    // Whole pixels at the edges, so that they are sharp.
    let a = picture.area;
    let edge = |v: f64| (v as f32 * scale).round();
    let (x, y, right, bottom) = (edge(a.x), edge(a.y), edge(a.right()), edge(a.bottom()));
    let (w, h) = (
        (right - x) / image.width as f32,
        (bottom - y) / image.height as f32,
    );
    let quality = if picture.smooth {
        FilterQuality::Bilinear
    } else {
        FilterQuality::Nearest
    };
    if let Some(place) = place {
        // As an area, whose edges are smooth.
        let shader = tiny_skia::Pattern::new(
            source.as_ref(),
            tiny_skia::SpreadMode::Pad,
            quality,
            1.0,
            Transform::identity(),
        );
        let paint = Paint {
            shader,
            ..Paint::default()
        };
        let (w, h) = (image.width as f32, image.height as f32);
        if let Some(all) = tiny_skia::Rect::from_xywh(0.0, 0.0, w, h) {
            let all = PathBuilder::from_rect(all);
            pixels.fill_path(&all, &paint, FillRule::Winding, place, mask);
        }
        return;
    }
    let paint = PixmapPaint {
        quality,
        ..PixmapPaint::default()
    };
    pixels.draw_pixmap(
        0,
        0,
        source.as_ref(),
        &paint,
        Transform::from_row(w, 0.0, 0.0, h, x, y),
        mask,
    );
}

/// From how many copies on a marker is drawn once and stamped.
const MANY: usize = 300;
/// In how many places within a pixel a stamp is cut, in each direction. An eighth of a pixel can't be seen.
const PHASES: usize = 8;

/// Draws one thing at many places: once for each place within a pixel, and then as pixels.
fn stamp(
    pixels: &mut Pixmap,
    at: &[Point],
    scale: f32,
    reach: f32,
    draw: impl Fn(&mut Pixmap, f32, f32),
) {
    let middle = reach.ceil() + 1.0;
    let side = 2 * middle as u32 + 1;
    let mut stamps: Vec<Option<Pixmap>> = vec![None; PHASES * PHASES];
    for p in at {
        let split = |v: f64| {
            let steps = (v * f64::from(scale) * PHASES as f64).round() as i64;
            (
                steps.div_euclid(PHASES as i64) as i32,
                steps.rem_euclid(PHASES as i64) as usize,
            )
        };
        let ((x, px), (y, py)) = (split(p.x), split(p.y));
        let slot = &mut stamps[py * PHASES + px];
        if slot.is_none() {
            let Some(mut cut) = Pixmap::new(side, side) else {
                return;
            };
            draw(
                &mut cut,
                middle + px as f32 / PHASES as f32,
                middle + py as f32 / PHASES as f32,
            );
            *slot = Some(cut);
        }
        if let Some(cut) = slot {
            let corner = middle as i32;
            pixels.draw_pixmap(
                x - corner,
                y - corner,
                cut.as_ref(),
                &PixmapPaint::default(),
                Transform::identity(),
                None,
            );
        }
    }
}

pub fn draw(scene: &Scene, dpi: f64) -> Result<Image> {
    let scale = dpi / 72.0;
    let (w, h) = (
        (scene.width * scale).round(),
        (scene.height * scale).round(),
    );
    if !(w >= 1.0 && h >= 1.0 && w * h <= MOST_PIXELS) {
        return Err(Error::value(format!("a figure can't be {w} by {h} pixels")));
    }
    let (width, height, scale) = (w as u32, h as u32, scale as f32);
    let mut pixels =
        Pixmap::new(width, height).ok_or_else(|| Error::value("the figure is too large"))?;
    if let Some(c) = scene.background {
        pixels.fill(tiny_skia::Color::from_rgba8(c.r, c.g, c.b, c.a));
    }
    let mut last: Option<(&Clip, Option<Mask>)> = None;
    for shape in &scene.shapes {
        if let Some(clip) = &shape.clip
            && last.as_ref().is_none_or(|(rect, _)| *rect != clip)
        {
            last = Some((clip, mask(clip, scale, width, height)));
        }
        let mask = shape
            .clip
            .as_ref()
            .and(last.as_ref())
            .and_then(|(_, mask)| mask.as_ref());
        if let Some(picture) = &shape.picture {
            draw_picture(&mut pixels, picture, scale, mask);
            continue;
        }
        let Some(path) = convert(&shape.path) else {
            continue;
        };
        let stroke = shape.stroke.as_ref().map(|s| {
            let stroke = tiny_skia::Stroke {
                // A line in the colour of its area closes the gap to the next one, and does so only if it fills a pixel.
                width: if shape.fill == Some(s.color) {
                    (s.width as f32).max(1.0 / scale)
                } else {
                    s.width as f32
                },
                line_cap: match s.cap() {
                    Cap::Butt => LineCap::Butt,
                    Cap::Round => LineCap::Round,
                    Cap::Projecting => LineCap::Square,
                },
                line_join: match s.join() {
                    Join::Miter => LineJoin::Miter,
                    Join::Round => LineJoin::Round,
                    Join::Bevel => LineJoin::Bevel,
                },
                miter_limit: s.sharpest() as f32,
                dash: StrokeDash::new(s.dash.iter().map(|d| *d as f32).collect(), 0.0),
                ..tiny_skia::Stroke::default()
            };
            (stroke, paint(s.color))
        });
        let fill = shape.fill.filter(|c| c.a > 0).map(paint);
        let draw = |to: &mut Pixmap, place: Transform, mask: Option<&Mask>| {
            if let Some(fill) = &fill {
                to.fill_path(&path, fill, FillRule::Winding, place, mask);
            }
            if let Some((stroke, paint)) = &stroke {
                to.stroke_path(&path, paint, stroke, place, mask);
            }
        };
        let place = Transform::from_scale(scale, scale);
        if shape.at.len() > MANY && shape.clip.is_none() {
            let reach = path.bounds();
            let half = shape.stroke.as_ref().map_or(0.0, |s| s.width as f32) + 1.0;
            let most = [reach.left(), reach.top(), reach.right(), reach.bottom()]
                .iter()
                .fold(0.0, |m: f32, v| m.max(v.abs()));
            stamp(
                &mut pixels,
                &shape.at,
                scale,
                (most + half) * scale,
                |to, x, y| draw(to, place.post_translate(x, y), None),
            );
            continue;
        }
        for at in &shape.at {
            draw(
                &mut pixels,
                Transform::from_translate(at.x as f32, at.y as f32).post_concat(place),
                mask,
            );
        }
    }
    Ok(Image {
        width,
        height,
        pixels: pixels.take_demultiplied(),
    })
}

/// The size of a pixel, from which programs know how large the picture is meant to be.
pub(super) fn pixel_size(dpi: f64) -> png::PixelDimensions {
    let per_meter = (dpi / 0.0254).round() as u32;
    png::PixelDimensions {
        xppu: per_meter,
        yppu: per_meter,
        unit: png::Unit::Meter,
    }
}

pub(super) fn write_png(image: &Image, dpi: f64) -> Result<Vec<u8>> {
    write_png_about(image, dpi, &[])
}

/// With what it says of itself.
pub(super) fn write_png_about(
    image: &Image,
    dpi: f64,
    info: &[(String, String)],
) -> Result<Vec<u8>> {
    let wrong = |e: png::EncodingError| Error::value(format!("the PNG can't be written: {e}"));
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, image.width, image.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_pixel_dims(Some(pixel_size(dpi)));
    for (key, words) in info {
        encoder
            .add_itxt_chunk(key.clone(), words.clone())
            .map_err(wrong)?;
    }
    let mut writer = encoder.write_header().map_err(wrong)?;
    writer.write_image_data(&image.pixels).map_err(wrong)?;
    writer.finish().map_err(wrong)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::{Shape, Stroke};

    #[test]
    fn stamped_markers_look_like_drawn_ones() {
        let at: Vec<Point> = (0..400)
            .map(|i| Point::new(10.0 + f64::from(i * 37 % 173), 10.0 + f64::from(i) * 0.43))
            .collect();
        let page = |shapes| Scene {
            width: 200.0,
            height: 200.0,
            shapes,
            ..Scene::default()
        };
        let look = Shape {
            stroke: Some(Stroke::solid(Color::hex(0xffffff), 1.0)),
            ..Shape::filled(Path::circle(4.0), Color::hex(0x2a78d6).fade(0.7))
        };
        let stamped = page(vec![Shape {
            at: at.clone(),
            ..look.clone()
        }])
        .to_image(144.0)
        .unwrap();
        let drawn = page(
            at.chunks(MANY / 2)
                .map(|at| Shape {
                    at: at.to_vec(),
                    ..look.clone()
                })
                .collect(),
        )
        .to_image(144.0)
        .unwrap();
        let off = |(a, b): (&[u8; 4], &[u8; 4])| (i32::from(a[3]) - i32::from(b[3])).abs();
        let all: Vec<i32> = stamped
            .pixels
            .as_chunks()
            .0
            .iter()
            .zip(drawn.pixels.as_chunks().0)
            .map(off)
            .collect();
        assert!(*all.iter().max().unwrap() < 40, "{:?}", all.iter().max());
        assert!(f64::from(all.iter().sum::<i32>()) / (all.len() as f64) < 0.5);
    }
}
