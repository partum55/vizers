use std::collections::HashMap;
use std::fmt::Write;

use super::base64::base64;
use super::write_png;
use crate::color::Color;
use crate::error::{Error, Result};
use crate::geom::{Path, Rect, Step};
use crate::scene::{Cap, Clip, Join, Picture, SHARP, Scene, Shape};
use crate::transform::Affine;

/// A number with at most two decimals: a hundredth of a point can't be seen.
struct N(f64);

impl std::fmt::Display for N {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let text = format!("{:.2}", self.0);
        let text = text.trim_end_matches('0').trim_end_matches('.');
        f.write_str(if text == "-0" { "0" } else { text })
    }
}

fn data(path: &Path, dx: f64, dy: f64) -> String {
    let mut d = String::new();
    let p = |p: crate::geom::Point| format!("{} {}", N(p.x + dx), N(p.y + dy));
    for step in &path.0 {
        // Writing to a string can't fail.
        let _ = match *step {
            Step::Move(a) => write!(d, "M{}", p(a)),
            Step::Line(a) => write!(d, "L{}", p(a)),
            Step::Quad(a, b) => write!(d, "Q{} {}", p(a), p(b)),
            Step::Cubic(a, b, c) => write!(d, "C{} {} {}", p(a), p(b), p(c)),
            Step::Close => write!(d, "Z"),
        };
    }
    d
}

fn paint(name: &str, c: Color) -> String {
    let mut out = format!(" {name}=\"#{:02x}{:02x}{:02x}\"", c.r, c.g, c.b);
    if c.a < 255 {
        let _ = write!(out, " {name}-opacity=\"{}\"", N(f64::from(c.a) / 255.0));
    }
    out
}

fn escape(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_control())
        .map(|c| match c {
            '&' => "&amp;".into(),
            '<' => "&lt;".into(),
            '>' => "&gt;".into(),
            '"' => "&quot;".into(),
            c => c.to_string(),
        })
        .collect()
}

fn look(shape: &Shape) -> String {
    let mut out = match shape.fill {
        Some(c) => paint("fill", c),
        None => " fill=\"none\"".into(),
    };
    if let Some(s) = &shape.stroke {
        out += &paint("stroke", s.color);
        let _ = write!(out, " stroke-width=\"{}\"", N(s.width));
        out += match s.cap() {
            Cap::Butt => "",
            Cap::Round => " stroke-linecap=\"round\"",
            Cap::Projecting => " stroke-linecap=\"square\"",
        };
        match s.join() {
            Join::Miter if s.sharpest() == SHARP => {}
            Join::Miter => {
                let _ = write!(out, " stroke-miterlimit=\"{}\"", N(s.sharpest()));
            }
            Join::Round => out += " stroke-linejoin=\"round\"",
            Join::Bevel => out += " stroke-linejoin=\"bevel\"",
        }
        if !s.dash.is_empty() {
            let dash: Vec<String> = s.dash.iter().map(|d| N(*d).to_string()).collect();
            let _ = write!(out, " stroke-dasharray=\"{}\"", dash.join(" "));
        }
    }
    out
}

fn image(picture: &Picture, more: &str) -> String {
    // A picture that can't be written is left out.
    let Ok(png) = write_png(&picture.image, 72.0) else {
        return String::new();
    };
    let mut out = String::new();
    let Rect { x, y, w, h } = picture.area;
    let sharp = if picture.smooth {
        ""
    } else {
        " style=\"image-rendering:pixelated\""
    };
    // What it is cut by does not turn with it.
    let (more, end) = match picture.turned {
        Some(Affine(turned)) => {
            let [a, b, c, d, e, f] = turned.map(|v| (v * 1e6).round() / 1e6);
            out += &format!("<g{more}>");
            (
                format!(" transform=\"matrix({a} {b} {c} {d} {e} {f})\""),
                "</g>",
            )
        }
        None => (more.to_string(), ""),
    };
    out += &format!(
        "<image x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" preserveAspectRatio=\"none\"{sharp}{more} \
         xlink:href=\"data:image/png;base64,{}\"/>{end}\n",
        N(x),
        N(y),
        N(w),
        N(h),
        base64(&png)
    );
    out
}

/// The number of something to cut by, which is written where it is first needed.
fn clip_id<'a>(clip: &'a Clip, known: &mut Vec<&'a Clip>, out: &mut String) -> usize {
    if let Some(id) = known.iter().position(|c| *c == clip) {
        return id;
    }
    // What is cut by two is cut by one that is cut by the other.
    let (own, other) = match clip {
        Clip::Both(a, b) => (&**a, Some(clip_id(b, known, out))),
        one => (one, None),
    };
    let inside = match own {
        Clip::Rect(Rect { x, y, w, h }) => format!(
            "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"/>",
            N(*x),
            N(*y),
            N(*w),
            N(*h)
        ),
        all => {
            let paths = all.paths();
            let path = paths.first().map_or(String::new(), |p| data(p, 0.0, 0.0));
            format!("<path d=\"{path}\"/>")
        }
    };
    let by = other.map_or(String::new(), |id| format!(" clip-path=\"url(#clip{id})\""));
    let id = known.len();
    let _ = writeln!(out, "<clipPath id=\"clip{id}\"{by}>{inside}</clipPath>");
    known.push(clip);
    id
}

/// The page, with its `Title` and `Description` if it has them.
pub fn draw(scene: &Scene, info: &[(String, String)]) -> Result<String> {
    let (w, h) = (N(scene.width), N(scene.height));
    let mut out = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" width=\"{w}pt\" height=\"{h}pt\" \
         viewBox=\"0 0 {w} {h}\">\n"
    );
    for (key, words) in info {
        let tag = match key.as_str() {
            "Title" => "title",
            "Description" => "desc",
            _ => {
                return Err(Error::value(format!(
                    "an SVG of vizers has no {key:?}: take Title or Description"
                )));
            }
        };
        let _ = writeln!(out, "<{tag}>{}</{tag}>", escape(words));
    }
    if let Some(c) = scene.background {
        let _ = writeln!(
            out,
            "<rect width=\"100%\" height=\"100%\"{}/>",
            paint("fill", c)
        );
    }
    let mut clips: Vec<&Clip> = Vec::new();
    let mut groups = Groups::default();
    for (i, shape) in scene.shapes.iter().enumerate() {
        if shape.picture.is_none() && (shape.path.is_empty() || shape.at.is_empty()) {
            continue;
        }
        groups.go_to(shape.id.as_deref(), &mut out);
        let mut more = if shape.picture.is_some() {
            String::new()
        } else {
            look(shape)
        };
        if let Some(clip) = &shape.clip {
            let id = clip_id(clip, &mut clips, &mut out);
            let _ = write!(more, " clip-path=\"url(#clip{id})\"");
        }
        let close = match &shape.link {
            Some(link) => {
                let _ = writeln!(out, "<a xlink:href=\"{}\">", escape(link));
                "</a>\n"
            }
            None => "",
        };
        if let Some(picture) = &shape.picture {
            out += &image(picture, &more);
            out += close;
            continue;
        }
        if let Some(text) = &shape.text {
            let _ = write!(more, " aria-label=\"{}\"", escape(text));
        }
        let _ = if let [at] = shape.at.as_slice() {
            writeln!(out, "<path d=\"{}\"{more}/>", data(&shape.path, at.x, at.y))
        } else {
            let _ = writeln!(
                out,
                "<defs><path id=\"mark{i}\" d=\"{}\"/></defs>\n<g{more}>",
                data(&shape.path, 0.0, 0.0)
            );
            for at in &shape.at {
                let _ = writeln!(
                    out,
                    "<use xlink:href=\"#mark{i}\" x=\"{}\" y=\"{}\"/>",
                    N(at.x),
                    N(at.y)
                );
            }
            writeln!(out, "</g>")
        };
        out += close;
    }
    groups.go_to(None, &mut out);
    Ok(out + "</svg>\n")
}

/// The groups of shapes with a name. A name is there once in a file, so that what else has it gets a number.
#[derive(Default)]
struct Groups<'a> {
    open: Option<&'a str>,
    seen: HashMap<&'a str, usize>,
}

impl<'a> Groups<'a> {
    /// Ends the group that is open and begins another one, unless it goes on.
    fn go_to(&mut self, id: Option<&'a str>, out: &mut String) {
        if self.open == id {
            return;
        }
        if self.open.is_some() {
            *out += "</g>\n";
        }
        if let Some(id) = id {
            let times = self.seen.entry(id).or_default();
            *times += 1;
            let more = match *times {
                1 => String::new(),
                n => format!("-{n}"),
            };
            let _ = writeln!(out, "<g id=\"{}{more}\">", escape(id));
        }
        self.open = id;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_short() {
        assert_eq!(
            [1.0, 0.125, -0.001, 12.5].map(|v| N(v).to_string()),
            ["1", "0.12", "0", "12.5"]
        );
    }

    #[test]
    fn what_has_a_name_is_a_group() {
        let shape = |id: Option<&str>| Shape {
            id: id.map(Into::into),
            ..Shape::filled(Path::rect(Rect::new(0.0, 0.0, 1.0, 1.0)), Color::hex(0))
        };
        let scene = Scene {
            shapes: [Some("a"), Some("a"), None, Some("a&"), Some("a")]
                .map(shape)
                .to_vec(),
            ..Scene::default()
        };
        let svg = draw(&scene, &[]).unwrap();
        let groups: Vec<&str> = svg.lines().filter(|l| l.contains("<g")).collect();
        assert_eq!(
            groups,
            ["<g id=\"a\">", "<g id=\"a&amp;\">", "<g id=\"a-2\">"]
        );
        assert_eq!(svg.matches("</g>").count(), 3);
        assert!(svg.ends_with("</g>\n</svg>\n"));
    }
}
