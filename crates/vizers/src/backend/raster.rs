use tiny_skia::{
    FillRule, FilterQuality, IntSize, LineCap, LineJoin, Mask, Paint, PathBuilder, Pixmap,
    PixmapPaint, StrokeDash, Transform,
};

use crate::color::Color;
use crate::error::{Error, Result};
use crate::geom::{Path, Rect, Step};
use crate::scene::{Picture, Scene};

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

fn mask(clip: Rect, scale: f32, width: u32, height: u32) -> Option<Mask> {
    let mut mask = Mask::new(width, height)?;
    let path = convert(&Path::rect(clip))?;
    mask.fill_path(
        &path,
        FillRule::Winding,
        true,
        Transform::from_scale(scale, scale),
    );
    Some(mask)
}

fn draw_picture(pixels: &mut Pixmap, picture: &Picture, scale: f32) {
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
        None,
    );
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
    let mut last: Option<(Rect, Option<Mask>)> = None;
    for shape in &scene.shapes {
        if let Some(picture) = &shape.picture {
            draw_picture(&mut pixels, picture, scale);
            continue;
        }
        let Some(path) = convert(&shape.path) else {
            continue;
        };
        if let Some(clip) = shape.clip
            && last.as_ref().is_none_or(|(rect, _)| *rect != clip)
        {
            last = Some((clip, mask(clip, scale, width, height)));
        }
        let mask = shape
            .clip
            .and(last.as_ref())
            .and_then(|(_, mask)| mask.as_ref());
        let stroke = shape.stroke.as_ref().map(|s| {
            let stroke = tiny_skia::Stroke {
                width: s.width as f32,
                line_cap: if s.round {
                    LineCap::Round
                } else {
                    LineCap::Butt
                },
                line_join: if s.round || !s.dash.is_empty() {
                    LineJoin::Round
                } else {
                    LineJoin::Miter
                },
                dash: StrokeDash::new(s.dash.iter().map(|d| *d as f32).collect(), 0.0),
                ..tiny_skia::Stroke::default()
            };
            (stroke, paint(s.color))
        });
        let fill = shape.fill.filter(|c| c.a > 0).map(paint);
        for at in &shape.at {
            let place =
                Transform::from_translate(at.x as f32, at.y as f32).post_scale(scale, scale);
            if let Some(fill) = &fill {
                pixels.fill_path(&path, fill, FillRule::Winding, place, mask);
            }
            if let Some((stroke, paint)) = &stroke {
                pixels.stroke_path(&path, paint, stroke, place, mask);
            }
        }
    }
    Ok(Image {
        width,
        height,
        pixels: pixels.take_demultiplied(),
    })
}

/// One image, or several with the seconds that each is shown, as an animated PNG.
pub(crate) fn write_png(images: &[Image], dpi: f64, seconds: Option<f64>) -> Result<Vec<u8>> {
    let wrong = |e: png::EncodingError| Error::value(format!("the PNG can't be written: {e}"));
    let first = images
        .first()
        .ok_or_else(|| Error::value("there are no frames"))?;
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, first.width, first.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let per_meter = (dpi / 0.0254).round() as u32;
    encoder.set_pixel_dims(Some(png::PixelDimensions {
        xppu: per_meter,
        yppu: per_meter,
        unit: png::Unit::Meter,
    }));
    if let Some(seconds) = seconds {
        encoder
            .set_animated(images.len() as u32, 0)
            .map_err(wrong)?;
        encoder
            .set_frame_delay((seconds * 1000.0).round().clamp(1.0, 65535.0) as u16, 1000)
            .map_err(wrong)?;
        encoder.set_blend_op(png::BlendOp::Source).map_err(wrong)?;
    }
    let mut writer = encoder.write_header().map_err(wrong)?;
    for image in images {
        writer.write_image_data(&image.pixels).map_err(wrong)?;
    }
    writer.finish().map_err(wrong)?;
    Ok(out)
}
