use std::fmt::Write;

use super::write_png;
use crate::color::Color;
use crate::error::{Error, Result};
use crate::geom::{Path, Rect, Step};
use crate::scene::{Clip, Picture, Scene, Shape};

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
        if s.round {
            out += " stroke-linecap=\"round\"";
        }
        if s.round || !s.dash.is_empty() {
            out += " stroke-linejoin=\"round\"";
        }
        if !s.dash.is_empty() {
            let dash: Vec<String> = s.dash.iter().map(|d| N(*d).to_string()).collect();
            let _ = write!(out, " stroke-dasharray=\"{}\"", dash.join(" "));
        }
    }
    out
}

fn base64(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for three in bytes.chunks(3) {
        let all =
            three.iter().fold(0_u32, |all, b| all << 8 | u32::from(*b)) << (8 * (3 - three.len()));
        for i in 0..4 {
            let letter = LETTERS[(all >> (18 - 6 * i) & 63) as usize];
            out.push(if i > three.len() {
                '='
            } else {
                char::from(letter)
            });
        }
    }
    out
}

fn image(picture: &Picture, more: &str) -> String {
    // A picture that can't be written is left out.
    let Ok(png) = write_png(&picture.image, 72.0) else {
        return String::new();
    };
    let Rect { x, y, w, h } = picture.area;
    let sharp = if picture.smooth {
        ""
    } else {
        " style=\"image-rendering:pixelated\""
    };
    format!(
        "<image x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" preserveAspectRatio=\"none\"{sharp}{more} \
         xlink:href=\"data:image/png;base64,{}\"/>\n",
        N(x),
        N(y),
        N(w),
        N(h),
        base64(&png)
    )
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
    for (i, shape) in scene.shapes.iter().enumerate() {
        if shape.picture.is_none() && (shape.path.is_empty() || shape.at.is_empty()) {
            continue;
        }
        let mut more = if shape.picture.is_some() {
            String::new()
        } else {
            look(shape)
        };
        if let Some(clip) = &shape.clip {
            let known = clips.iter().position(|c| *c == clip);
            let id = known.unwrap_or_else(|| {
                let id = clips.len();
                let inside = match clip {
                    Clip::Rect(Rect { x, y, w, h }) => format!(
                        "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"/>",
                        N(*x),
                        N(*y),
                        N(*w),
                        N(*h)
                    ),
                    Clip::Path(path) => format!(
                        "<path clip-rule=\"evenodd\" d=\"{}\"/>",
                        data(path, 0.0, 0.0)
                    ),
                };
                let _ = writeln!(out, "<clipPath id=\"clip{id}\">{inside}</clipPath>");
                clips.push(clip);
                id
            });
            let _ = write!(more, " clip-path=\"url(#clip{id})\"");
        }
        if let Some(picture) = &shape.picture {
            out += &image(picture, &more);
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
    }
    Ok(out + "</svg>\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_is_padded() {
        assert_eq!(
            ["", "f", "fo", "foo", "foob"].map(|t| base64(t.as_bytes())),
            ["", "Zg==", "Zm8=", "Zm9v", "Zm9vYg=="]
        );
    }

    #[test]
    fn numbers_are_short() {
        assert_eq!(
            [1.0, 0.125, -0.001, 12.5].map(|v| N(v).to_string()),
            ["1", "0.12", "0", "12.5"]
        );
    }
}
