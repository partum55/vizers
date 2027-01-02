//! Signs of formulas: those of Noto Sans Math, which fits Inter, and of STIX Two Math, which fits letters with serifs; and what
//! their `MATH` tables say of them.

use std::sync::OnceLock;

use skrifa::instance::{LocationRef, Size};
use skrifa::raw::TableProvider;
use skrifa::raw::tables::math::{Math, MathGlyphConstruction, PartFlags, StretchAxis};
use skrifa::{FontRef, GlyphId, MetadataProvider};

pub use skrifa::raw::tables::math::MathConstant as Constant;

use super::draw;
use crate::geom::{Path, Point, Rect, Step};

/// An outline on the baseline, and the room that it takes.
#[derive(Clone, Debug, Default)]
pub struct Glyph {
    pub path: Path,
    pub width: f64,
    /// How far what comes above it has to move to the right.
    pub slant: f64,
}

impl Glyph {
    pub fn bounds(&self) -> Rect {
        self.path.bounds().unwrap_or_default()
    }
}

/// Which signs: those that go with plain letters, or with letters that have serifs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Sans,
    Serif,
}

struct Signs {
    font: FontRef<'static>,
    math: Math<'static>,
    per_em: f64,
    constants: Vec<f64>,
}

fn signs(kind: Kind) -> &'static Signs {
    static SIGNS: [OnceLock<Signs>; 2] = [const { OnceLock::new() }; 2];
    SIGNS[kind as usize].get_or_init(|| {
        let data: &'static [u8] = match kind {
            Kind::Sans => include_bytes!("../../fonts/NotoSansMath-Regular.otf"),
            Kind::Serif => include_bytes!("../../fonts/STIXTwoMath-Regular.ttf"),
        };
        let font = FontRef::new(data).expect("the built-in font");
        let math = font.math().expect("its table for formulas");
        let all = math.math_constants().expect("its table for formulas");
        let per_em = f64::from(font.head().map_or(1000, |h| h.units_per_em()));
        let constants = Constant::ALL.iter().map(|&c| f64::from(all.constant(c)));
        Signs {
            constants: constants.collect(),
            font,
            math,
            per_em,
        }
    })
}

/// A length that the font gives for formulas, per size.
pub fn constant(kind: Kind, which: Constant) -> f64 {
    signs(kind).constants[which as usize] / signs(kind).per_em
}

fn glyph_of(kind: Kind, c: char) -> Option<GlyphId> {
    let glyph = signs(kind).font.charmap().map(c);
    glyph.filter(|g| *g != GlyphId::NOTDEF)
}

pub fn has(kind: Kind, c: char) -> bool {
    glyph_of(kind, c).is_some()
}

/// How much wider strokes get, per size, so that they are as heavy as those of the letters.
const HEAVIER: [[f64; 2]; 2] = [[0.012, 0.055], [0.0, 0.035]];

fn outline(kind: Kind, glyph: GlyphId, size: f64, bold: bool) -> Glyph {
    let signs = signs(kind);
    let mut path = Path::new();
    draw(&signs.font, glyph, size, Point::default(), &mut path);
    thicken(&mut path, HEAVIER[kind as usize][usize::from(bold)] * size);
    let metrics = signs
        .font
        .glyph_metrics(Size::new(size as f32), LocationRef::default());
    let info = signs.math.math_glyph_info().ok();
    let slants = info.and_then(|i| i.math_italics_correction_info()?.ok());
    let slant = slants.and_then(|s| s.correction(glyph)).unwrap_or(0);
    Glyph {
        path,
        width: f64::from(metrics.advance_width(glyph).unwrap_or_default()),
        slant: f64::from(slant) / signs.per_em * size,
    }
}

/// A sign as it stands in a line. An empty box if there is none.
pub fn sign(kind: Kind, c: char, size: f64, bold: bool) -> Glyph {
    outline(
        kind,
        glyph_of(kind, c).unwrap_or(GlyphId::NOTDEF),
        size,
        bold,
    )
}

/// A sign at least this high, or this wide with `across`. One that the font has no larger form of stays as it is.
pub fn grown(kind: Kind, c: char, long: f64, size: f64, bold: bool, across: bool) -> Glyph {
    let Some(glyph) = glyph_of(kind, c) else {
        return sign(kind, c, size, bold);
    };
    let Some(forms) = forms(kind, glyph, across) else {
        return outline(kind, glyph, size, bold);
    };
    let scale = size / signs(kind).per_em;
    let variants = forms.math_glyph_variant_records();
    for variant in variants {
        if f64::from(variant.advance_measurement().to_u16()) * scale >= long {
            return outline(kind, variant.variant_glyph().into(), size, bold);
        }
    }
    built(kind, &forms, long, size, bold, across).unwrap_or_else(|| {
        let largest = variants.last().map(|v| v.variant_glyph().into());
        outline(kind, largest.unwrap_or(glyph), size, bold)
    })
}

/// The widest form that is not wider than this.
pub fn within(kind: Kind, c: char, wide: f64, size: f64, bold: bool) -> Glyph {
    let Some(glyph) = glyph_of(kind, c) else {
        return sign(kind, c, size, bold);
    };
    let scale = size / signs(kind).per_em;
    let forms = forms(kind, glyph, true);
    let records = forms.iter().flat_map(|f| f.math_glyph_variant_records());
    let fits = records
        .take_while(|v| f64::from(v.advance_measurement().to_u16()) * scale <= wide)
        .last();
    outline(
        kind,
        fits.map_or(glyph, |v| v.variant_glyph().into()),
        size,
        bold,
    )
}

fn forms(kind: Kind, glyph: GlyphId, across: bool) -> Option<MathGlyphConstruction<'static>> {
    let axis = if across {
        StretchAxis::Horizontal
    } else {
        StretchAxis::Vertical
    };
    let variants = signs(kind).math.math_variants().ok()?;
    variants.glyph_construction(glyph, axis)
}

/// A sign put together from its parts, with as many of those that repeat as it takes.
fn built(
    kind: Kind,
    forms: &MathGlyphConstruction,
    long: f64,
    size: f64,
    bold: bool,
    across: bool,
) -> Option<Glyph> {
    let parts = forms.glyph_assembly()?.ok()?;
    let parts = parts.part_records();
    let scale = size / signs(kind).per_em;
    let least = signs(kind)
        .math
        .math_variants()
        .ok()?
        .min_connector_overlap();
    let least = f64::from(least.to_u16()) * scale;
    let length = |v: skrifa::raw::types::UfWord| f64::from(v.to_u16()) * scale;
    // Long enough with the least overlap, and then as much more of it as takes what is too long.
    for repeats in 0..200 {
        let row: Vec<_> = parts
            .iter()
            .flat_map(|p| {
                let times = if p.part_flags().contains(PartFlags::EXTENDER_FLAG) {
                    repeats
                } else {
                    1
                };
                std::iter::repeat_n(p, times)
            })
            .collect();
        let joints = row.len().saturating_sub(1) as f64;
        let whole: f64 = row.iter().map(|p| length(p.full_advance())).sum();
        if row.is_empty() || whole - joints * least < long && repeats < 199 {
            continue;
        }
        let most = row
            .windows(2)
            .map(|p| length(p[0].end_connector_length()).min(length(p[1].start_connector_length())))
            .fold(f64::INFINITY, f64::min);
        let overlap = if joints > 0.0 {
            ((whole - long) / joints).clamp(least, most.max(least))
        } else {
            0.0
        };
        let (mut path, mut at, mut width) = (Path::new(), 0.0, 0.0_f64);
        for part in row {
            let glyph = outline(kind, part.glyph_id().into(), size, bold);
            // Parts go to the right, or up from the lowest.
            let b = glyph.bounds();
            path.extend(if across {
                glyph.path.translated(at - b.x, 0.0)
            } else {
                glyph.path.translated(0.0, -at - b.bottom())
            });
            width = width.max(glyph.width);
            at += length(part.full_advance()) - overlap;
        }
        return Some(Glyph {
            path,
            width: if across { at + overlap } else { width },
            slant: 0.0,
        });
    }
    None
}

/// Moves every point of an outline out by half of `by`, so that all strokes get wider by it.
fn thicken(path: &mut Path, by: f64) {
    let area = |points: &[Point]| -> f64 {
        let next = |i: usize| points[(i + 1) % points.len()];
        (0..points.len())
            .map(|i| points[i].x * next(i).y - next(i).x * points[i].y)
            .sum()
    };
    let contours = path
        .0
        .split_inclusive(|s| *s == Step::Close)
        .map(<[Step]>::to_vec);
    let contours: Vec<Vec<Step>> = contours.collect();
    let points = |steps: &[Step]| -> Vec<Point> {
        let mut out = Vec::new();
        for step in steps {
            match *step {
                Step::Move(a) | Step::Line(a) => out.push(a),
                Step::Quad(a, b) => out.extend([a, b]),
                Step::Cubic(a, b, c) => out.extend([a, b, c]),
                Step::Close => {}
            }
        }
        out
    };
    // What lies inside goes round the other way than what lies outside, so one side is out for both.
    let whole: f64 = contours.iter().map(|c| area(&points(c))).sum();
    let side = if whole > 0.0 { 0.5 * by } else { -0.5 * by };
    path.0.clear();
    for contour in contours {
        let all = points(&contour);
        let n = all.len();
        let near = |a: Point, b: Point| (a.x - b.x).hypot(a.y - b.y) < 1e-4 * (1.0 + by);
        let moved: Vec<Point> = (0..n)
            .map(|i| {
                let p = all[i];
                // The nearest points before and after it that are not in the same place.
                let before = (1..n).map(|k| all[(i + n - k) % n]).find(|q| !near(*q, p));
                let after = (1..n).map(|k| all[(i + k) % n]).find(|q| !near(*q, p));
                let (Some(a), Some(b)) = (before, after) else {
                    return p;
                };
                let unit = |u: Point, v: Point| {
                    let long = (v.x - u.x).hypot(v.y - u.y);
                    ((v.x - u.x) / long, (v.y - u.y) / long)
                };
                let ((ax, ay), (bx, by)) = (unit(a, p), unit(p, b));
                let (nx, ny) = (ay + by, -ax - bx);
                // Long enough to move both sides by the same, but no spikes at sharp corners.
                let share = (1.0 + ax * bx + ay * by).max(0.4);
                Point::new(p.x + side * nx / share, p.y + side * ny / share)
            })
            .collect();
        let mut next = moved.into_iter();
        let mut take = || next.next().unwrap_or_default();
        path.0.extend(contour.iter().map(|step| match step {
            Step::Move(_) => Step::Move(take()),
            Step::Line(_) => Step::Line(take()),
            Step::Quad(..) => Step::Quad(take(), take()),
            Step::Cubic(..) => Step::Cubic(take(), take(), take()),
            Step::Close => Step::Close,
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brackets_grow_as_high_as_they_have_to() {
        for c in ['(', ']', '{', '|', '√', '∑', '↑'] {
            let mut last = 0.0;
            for high in [8.0, 15.0, 30.0, 60.0, 300.0] {
                let glyph = grown(Kind::Sans, c, high, 10.0, false, false);
                let h = glyph.bounds().h;
                assert!(h >= last - 1e-6, "{c} {high}: {h} after {last}");
                if c != '∑' {
                    assert!(h > 0.85 * high && h < 1.3 * high + 8.0, "{c} {high}: {h}");
                }
                last = h;
            }
        }
        let arrow = grown(Kind::Sans, '\u{20d7}', 80.0, 10.0, false, true);
        assert!(
            (arrow.bounds().w - 80.0).abs() < 8.0,
            "{:?}",
            arrow.bounds()
        );
    }

    #[test]
    fn thicker_outlines_keep_their_holes() {
        let square = |a: f64, b: f64, turn: bool| {
            let mut corners = [(a, a), (b, a), (b, b), (a, b)].map(|p| Point::new(p.0, p.1));
            if turn {
                corners.reverse();
            }
            Path::polygon(&corners)
        };
        let mut frame = square(0.0, 10.0, false);
        frame.extend(square(3.0, 7.0, true));
        thicken(&mut frame, 1.0);
        let b = frame.bounds().unwrap();
        assert!((b.w - 11.0).abs() < 1e-9 && (b.x + 0.5).abs() < 1e-9);
        let hole = Path(frame.0[5..].to_vec()).bounds().unwrap();
        assert!((hole.w - 3.0).abs() < 1e-9, "{hole:?}");
    }
}
