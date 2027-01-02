//! PostScript, for journals that still ask for it. It knows no transparency, so colours are mixed with the paper first, and its
//! words are outlines.

use std::fmt::Write as _;
use std::io::Write as _;

use flate2::Compression;
use flate2::write::ZlibEncoder;

use crate::color::Color;
use crate::geom::{Path, Point, Step};
use crate::scene::{Clip, Picture, Scene, Shape, Stroke};

/// At most three decimals, and none that say nothing.
struct N(f64);

impl std::fmt::Display for N {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let text = format!("{:.3}", self.0);
        let text = text.trim_end_matches('0').trim_end_matches('.');
        f.write_str(if text == "-0" { "0" } else { text })
    }
}

fn trace(path: &Path, by: Point, out: &mut String) {
    let mut pen = Point::default();
    let p = |p: Point| format!("{} {}", N(p.x + by.x), N(p.y + by.y));
    for step in &path.0 {
        // Writing to a string can't fail.
        let _ = match *step {
            Step::Move(a) => {
                pen = a;
                writeln!(out, "{} m", p(a))
            }
            Step::Line(a) => {
                pen = a;
                writeln!(out, "{} l", p(a))
            }
            Step::Quad(..) | Step::Cubic(..) => {
                let (a, b, c) = step.as_cubic(pen).unwrap_or((pen, pen, pen));
                pen = c;
                writeln!(out, "{} {} {} c", p(a), p(b), p(c))
            }
            Step::Close => writeln!(out, "h"),
        };
    }
}

fn color(c: Color, paper: Color, out: &mut String) {
    let c = c.over(paper);
    let part = |v: u8| N(f64::from(v) / 255.0);
    let _ = writeln!(out, "{} {} {} rg", part(c.r), part(c.g), part(c.b));
}

fn pen(stroke: &Stroke, paper: Color, out: &mut String) {
    color(stroke.color, paper, out);
    let _ = writeln!(
        out,
        "{} setlinewidth {} setlinecap {} setlinejoin {} setmiterlimit",
        N(stroke.width),
        stroke.cap() as u8,
        stroke.join() as u8,
        N(stroke.sharpest())
    );
    let dash: Vec<String> = stroke.dash.iter().map(|d| N(*d).to_string()).collect();
    let _ = writeln!(out, "[{}] 0 setdash", dash.join(" "));
}

fn picture(picture: &Picture, paper: Color, out: &mut String) {
    let image = &picture.image;
    let mut data = ZlibEncoder::new(Vec::new(), Compression::default());
    for p in image.pixels.as_chunks::<4>().0 {
        let c = Color {
            r: p[0],
            g: p[1],
            b: p[2],
            a: p[3],
        }
        .over(paper);
        let _ = data.write_all(&[c.r, c.g, c.b]);
    }
    let data = data.finish().unwrap_or_default();
    let (w, h) = (image.width, image.height);
    let [a, b, c, d, e, f] = picture.place().0.map(N);
    let _ = writeln!(
        out,
        "[{a} {b} {c} {d} {e} {f}] concat /DeviceRGB setcolorspace\n\
         << /ImageType 1 /Width {w} /Height {h} /BitsPerComponent 8 /Decode [0 1 0 1 0 1] /Interpolate {}\n\
         /ImageMatrix [{w} 0 0 {h} 0 0] /DataSource currentfile /ASCIIHexDecode filter /FlateDecode filter >> image",
        picture.smooth
    );
    for row in data.chunks(40) {
        row.iter().for_each(|b| {
            let _ = write!(out, "{b:02x}");
        });
        out.push('\n');
    }
    out.push_str(">\n");
}

fn write(shape: &Shape, paper: Color, out: &mut String) {
    let stroke = shape
        .stroke
        .as_ref()
        .filter(|s| s.width > 0.0 && s.color.a > 0);
    let fill = shape.fill.filter(|c| c.a > 0);
    out.push_str("gsave\n");
    if let Some(Clip::Rect(c)) = &shape.clip {
        let _ = writeln!(out, "{} {} {} {} rectclip", N(c.x), N(c.y), N(c.w), N(c.h));
    } else if let Some(clip) = &shape.clip {
        for path in clip.paths() {
            trace(&path, Point::default(), out);
            out.push_str("clip newpath\n");
        }
    }
    if let Some(image) = &shape.picture {
        picture(image, paper, out);
    }
    let paint = |by: Point, out: &mut String| {
        if let Some(c) = fill {
            color(c, paper, out);
            trace(&shape.path, by, out);
            out.push_str("fill\n");
        }
        if let Some(stroke) = stroke {
            pen(stroke, paper, out);
            trace(&shape.path, by, out);
            out.push_str("stroke\n");
        }
    };
    if shape.at.len() > 4 {
        out.push_str("/mark {\n");
        paint(Point::default(), out);
        out.push_str("} bind def\n");
        for at in &shape.at {
            let (x, y) = (N(at.x), N(at.y));
            let _ = writeln!(out, "gsave {x} {y} translate mark grestore");
        }
    } else if !shape.path.is_empty() {
        shape.at.iter().for_each(|at| paint(*at, out));
    }
    out.push_str("grestore\n");
}

/// The page as an EPS, which goes into another document, or as a PostScript file with a page of its own.
pub fn draw(scene: &Scene, embedded: bool) -> String {
    let (w, h) = (scene.width, scene.height);
    let mut out = String::from(if embedded {
        "%!PS-Adobe-3.0 EPSF-3.0\n"
    } else {
        "%!PS-Adobe-3.0\n"
    });
    let _ = writeln!(
        out,
        "%%Creator: vizers\n%%LanguageLevel: 3\n%%BoundingBox: 0 0 {} {}\n%%HiResBoundingBox: 0 0 {} {}\n%%Pages: 1\n\
         %%EndComments\n%%Page: 1 1",
        w.ceil(),
        h.ceil(),
        N(w),
        N(h)
    );
    if !embedded {
        let _ = writeln!(out, "<< /PageSize [{} {}] >> setpagedevice", N(w), N(h));
    }
    let _ = writeln!(
        out,
        "gsave\n/m {{moveto}} bind def /l {{lineto}} bind def /c {{curveto}} bind def /h {{closepath}} bind def\n\
         /rg {{setrgbcolor}} bind def\n0 {} translate 1 -1 scale 4 setmiterlimit",
        N(h)
    );
    let paper = match scene.background.filter(|c| c.a > 0) {
        Some(c) => {
            color(c, scene.paper, &mut out);
            let _ = writeln!(out, "0 0 {} {} rectfill", N(w), N(h));
            c.over(scene.paper)
        }
        None => scene.paper,
    };
    for shape in &scene.shapes {
        write(shape, paper, &mut out);
    }
    out + "grestore\nshowpage\n%%EOF\n"
}
