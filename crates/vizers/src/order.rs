//! Exact draw order for 3D primitives.
//!
//! Sorting faces by their mean depth is what makes 3D charts go wrong: faces of
//! different size swap places and intersecting surfaces can't be drawn right in
//! any order. This module works on the projected scene instead and answers, for
//! every two primitives that overlap on the page, which one is in front *where
//! they overlap*:
//!
//! 1. primitives that pass through each other are cut along the line where they meet;
//! 2. the "is behind" answers form a graph, which is sorted topologically;
//! 3. primitives that cover each other in a ring, which have no valid order, go
//!    through a small BSP tree that cuts them until they have one.
//!
//! The result is a plain painter's list, so every renderer, raster or vector,
//! shows the same picture.
//!
//! Coordinates are page coordinates plus a depth that grows **towards** the
//! viewer. The projection must keep planes flat (an orthographic depth, or the
//! perspective `z / w`), which makes depth an affine function over each face.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap, HashMap};

/// A projected point: page position and depth, larger is nearer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct P3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl P3 {
    pub const fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    fn lerp(self, other: Self, t: f64) -> Self {
        Self::new(
            self.x + (other.x - self.x) * t,
            self.y + (other.y - self.y) * t,
            self.z + (other.z - self.z) * t,
        )
    }
}

/// What a primitive looks like on the page.
#[derive(Debug, Clone, PartialEq)]
pub enum Shape {
    /// A flat convex polygon.
    Face(Vec<P3>),
    /// A straight stroke and half its width.
    Line([P3; 2], f64),
    /// A marker that faces the viewer, and its radius.
    Dot(P3, f64),
}

/// A primitive to put in order.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub shape: Shape,
    /// Index of the caller's own record (colour, width). Pieces keep the key of
    /// the primitive they were cut from.
    pub key: usize,
    /// Primitives of one group are kept together where the picture allows it.
    /// Where nothing says which of two is in front, the lower group is drawn first.
    pub group: u32,
    /// True for a piece of a primitive that had to be cut.
    pub cut: bool,
}

impl Item {
    pub fn new(shape: Shape, key: usize, group: u32) -> Self {
        Self {
            shape,
            key,
            group,
            cut: false,
        }
    }
}

/// Sorts primitives from the farthest to the nearest, cutting those that pass
/// through each other. Faces seen exactly edge-on are dropped.
#[cfg(test)]
fn painter_order(items: Vec<Item>) -> Vec<Item> {
    order_with(items, &[])
}

/// The same, with the items of each of these keys beside each other, unless something has to be drawn between them.
pub fn order_with(mut items: Vec<Item>, whole: &[usize]) -> Vec<Item> {
    // Markers face the viewer, so each has one depth, and a chart of nothing else needs no more than that.
    if items.iter().all(|i| matches!(i.shape, Shape::Dot(..))) {
        let depth = |i: &Item| points(&i.shape)[0].z;
        items.retain(|i| {
            points(&i.shape)
                .iter()
                .all(|p| p.x.is_finite() && p.y.is_finite() && p.z.is_finite())
        });
        items.sort_by(|a, b| depth(a).total_cmp(&depth(b)).then(a.group.cmp(&b.group)));
        return items;
    }
    let Some(frame) = Frame::of(&items) else {
        return Vec::new();
    };
    let prims: Vec<Prim> = items
        .into_iter()
        .filter_map(|i| Prim::new(i, frame.min_area))
        .collect();
    let prims = cut_intersections(prims, &frame);
    let mut graph = Graph::build(&prims, &frame);
    let mut out = Vec::with_capacity(prims.len());
    let all: Vec<u32> = (0..prims.len() as u32).collect();
    let mut local = vec![u32::MAX; prims.len()];
    let links = if whole.is_empty() {
        Links::All
    } else {
        graph.join(&prims, whole);
        Links::Whole
    };
    graph.sort(&all, links, &prims, &frame, &mut local, &mut out);
    out
}

/// Tolerances, relative to the size of the picture.
struct Frame {
    min_area: f64,
    depth: f64,
}

impl Frame {
    fn of(items: &[Item]) -> Option<Self> {
        let mut b = Bounds::EMPTY;
        let (mut z0, mut z1) = (f64::INFINITY, f64::NEG_INFINITY);
        for item in items {
            for p in points(&item.shape) {
                b.add(p.x, p.y);
                z0 = z0.min(p.z);
                z1 = z1.max(p.z);
            }
        }
        if !b.x0.is_finite() || !b.x1.is_finite() || !(z1 - z0).is_finite() {
            return None;
        }
        let size = (b.x1 - b.x0).max(b.y1 - b.y0).max(1e-12);
        Some(Self {
            min_area: size * size * 1e-10,
            depth: (z1 - z0).max(f64::MIN_POSITIVE) * 1e-7,
        })
    }
}

fn points(shape: &Shape) -> &[P3] {
    match shape {
        Shape::Face(v) => v,
        Shape::Line(ends, _) => ends,
        Shape::Dot(p, _) => std::slice::from_ref(p),
    }
}

#[derive(Debug, Clone, Copy)]
struct Bounds {
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
}

impl Bounds {
    const EMPTY: Self = Self {
        x0: f64::INFINITY,
        y0: f64::INFINITY,
        x1: f64::NEG_INFINITY,
        y1: f64::NEG_INFINITY,
    };

    fn add(&mut self, x: f64, y: f64) {
        self.x0 = self.x0.min(x);
        self.y0 = self.y0.min(y);
        self.x1 = self.x1.max(x);
        self.y1 = self.y1.max(y);
    }

    fn overlaps(&self, o: &Self) -> bool {
        self.x0 <= o.x1 && o.x0 <= self.x1 && self.y0 <= o.y1 && o.y0 <= self.y1
    }
}

/// Depth over a face: `z = a x + b y + c`.
#[derive(Debug, Clone, Copy, Default)]
struct Plane {
    a: f64,
    b: f64,
    c: f64,
}

impl Plane {
    fn at(&self, x: f64, y: f64) -> f64 {
        self.a * x + self.b * y + self.c
    }

    /// How far `p` is in front of the plane.
    fn front(&self, p: P3) -> f64 {
        p.z - self.at(p.x, p.y)
    }
}

/// An item with what the pair tests need worked out once.
#[derive(Debug, Clone)]
struct Prim {
    item: Item,
    bounds: Bounds,
    plane: Plane,
    /// Mean depth, used only between primitives that don't cover each other.
    depth: f64,
}

impl Prim {
    fn new(mut item: Item, min_area: f64) -> Option<Self> {
        if points(&item.shape)
            .iter()
            .any(|p| !(p.x.is_finite() && p.y.is_finite() && p.z.is_finite()))
        {
            return None;
        }
        let mut plane = Plane::default();
        let mut pad = 0.0;
        match &mut item.shape {
            Shape::Face(v) => {
                if v.len() < 3 {
                    return None;
                }
                let area = signed_area(v);
                if area.abs() <= min_area {
                    return None;
                }
                if area < 0.0 {
                    v.reverse();
                }
                plane = plane_of(v)?;
            }
            Shape::Line(_, half) => pad = *half,
            Shape::Dot(_, radius) => pad = *radius,
        }
        let mut bounds = Bounds::EMPTY;
        let pts = points(&item.shape);
        for p in pts {
            bounds.add(p.x - pad, p.y - pad);
            bounds.add(p.x + pad, p.y + pad);
        }
        let depth = pts.iter().map(|p| p.z).sum::<f64>() / pts.len() as f64;
        Some(Self {
            item,
            bounds,
            plane,
            depth,
        })
    }

    /// Ties go to lines over faces and to markers over both.
    fn rank(&self) -> u8 {
        match self.item.shape {
            Shape::Face(_) => 0,
            Shape::Line(..) => 1,
            Shape::Dot(..) => 2,
        }
    }

    fn piece(&self, shape: Shape, min_area: f64) -> Option<Self> {
        Self::new(
            Item {
                shape,
                cut: true,
                ..self.item
            },
            min_area,
        )
    }
}

fn signed_area(v: &[P3]) -> f64 {
    let o = v[0];
    v.windows(2)
        .map(|w| (w[0].x - o.x) * (w[1].y - o.y) - (w[1].x - o.x) * (w[0].y - o.y))
        .sum::<f64>()
        * 0.5
}

/// The plane through the widest triangle of the polygon, which stays stable for
/// the slivers that cutting leaves.
fn plane_of(v: &[P3]) -> Option<Plane> {
    let o = v[0];
    let (mut best, mut pick) = (0.0, (v[1], v[2]));
    for w in v[1..].windows(2) {
        let d = (w[0].x - o.x) * (w[1].y - o.y) - (w[1].x - o.x) * (w[0].y - o.y);
        if d.abs() > best {
            best = d.abs();
            pick = (w[0], w[1]);
        }
    }
    let (p, q) = pick;
    let (ux, uy, uz) = (p.x - o.x, p.y - o.y, p.z - o.z);
    let (vx, vy, vz) = (q.x - o.x, q.y - o.y, q.z - o.z);
    let d = ux * vy - vx * uy;
    if d == 0.0 {
        return None;
    }
    let a = (uz * vy - vz * uy) / d;
    let b = (ux * vz - vx * uz) / d;
    Some(Plane {
        a,
        b,
        c: o.z - a * o.x - b * o.y,
    })
}

/// Keeps the part of a convex polygon where `side` is not negative. `side` must
/// be affine over the polygon.
fn clip(v: &[P3], side: impl Fn(P3) -> f64, out: &mut Vec<P3>) {
    out.clear();
    let Some(&last) = v.last() else { return };
    let (mut prev, mut dp) = (last, side(last));
    for &cur in v {
        let dc = side(cur);
        if (dp < 0.0) != (dc < 0.0) {
            out.push(prev.lerp(cur, dp / (dp - dc)));
        }
        if dc >= 0.0 {
            out.push(cur);
        }
        (prev, dp) = (cur, dc);
    }
}

/// Signed distance-like value of `p` from the directed edge `a -> b`; positive
/// inside a counter-clockwise polygon.
fn edge(a: P3, b: P3, x: f64, y: f64) -> f64 {
    (b.x - a.x) * (y - a.y) - (b.y - a.y) * (x - a.x)
}

fn edges(v: &[P3]) -> impl Iterator<Item = (P3, P3)> + '_ {
    (0..v.len()).map(move |i| (v[i], v[(i + 1) % v.len()]))
}

/// The part `t0..t1` of a segment within `grow` of a convex polygon.
fn clip_line(v: &[P3], ends: &[P3; 2], grow: f64) -> Option<(f64, f64)> {
    let (mut t0, mut t1) = (0.0f64, 1.0f64);
    for (a, b) in edges(v) {
        let len = (b.x - a.x).hypot(b.y - a.y);
        let d0 = edge(a, b, ends[0].x, ends[0].y) + grow * len;
        let d1 = edge(a, b, ends[1].x, ends[1].y) + grow * len;
        if d0 < 0.0 && d1 < 0.0 {
            return None;
        }
        if d0 < 0.0 {
            t0 = t0.max(d0 / (d0 - d1));
        } else if d1 < 0.0 {
            t1 = t1.min(d0 / (d0 - d1));
        }
    }
    (t0 <= t1).then_some((t0, t1))
}

/// The point of a convex polygon closest to `(x, y)` on the page.
fn nearest(v: &[P3], x: f64, y: f64) -> (f64, f64) {
    if edges(v).all(|(a, b)| edge(a, b, x, y) >= 0.0) {
        return (x, y);
    }
    let mut best = (f64::INFINITY, (x, y));
    for (a, b) in edges(v) {
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let l2 = dx * dx + dy * dy;
        let t = if l2 > 0.0 {
            (((x - a.x) * dx + (y - a.y) * dy) / l2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let q = (a.x + dx * t, a.y + dy * t);
        let d = (q.0 - x).hypot(q.1 - y);
        if d < best.0 {
            best = (d, q);
        }
    }
    best.1
}

/// How the first of two primitives lies to the second on the page.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Relation {
    Apart,
    /// The first is in front.
    Front,
    /// The first is behind.
    Behind,
    /// Only the thickness of a stroke or marker overlaps: a preference, given up
    /// when it contradicts the faces.
    SoftFront,
    SoftBehind,
    /// They pass through each other.
    Crossing,
}

impl Relation {
    fn flip(self) -> Self {
        match self {
            Self::Front => Self::Behind,
            Self::Behind => Self::Front,
            Self::SoftFront => Self::SoftBehind,
            Self::SoftBehind => Self::SoftFront,
            r => r,
        }
    }

    fn from_range(lo: f64, hi: f64, tol: f64, tie: Self) -> Self {
        match (lo < -tol, hi > tol) {
            (true, true) => Self::Crossing,
            (true, false) => Self::Behind,
            (false, true) => Self::Front,
            (false, false) => tie,
        }
    }
}

#[derive(Default)]
struct Scratch {
    a: Vec<P3>,
    b: Vec<P3>,
}

/// `later` says that `p` comes after `q` in the caller's list: on a tie it is
/// drawn on top, as in 2D.
fn relate(p: &Prim, q: &Prim, later: bool, f: &Frame, s: &mut Scratch) -> Relation {
    use Relation::*;
    if p.rank() < q.rank() {
        return relate(q, p, !later, f, s).flip();
    }
    let tie = if p.rank() > q.rank() || later {
        Front
    } else {
        Behind
    };
    match (&p.item.shape, &q.item.shape) {
        (Shape::Face(a), Shape::Face(b)) => {
            s.a.clear();
            s.a.extend_from_slice(a);
            for (u, v) in edges(b) {
                clip(&s.a, |c| edge(u, v, c.x, c.y), &mut s.b);
                std::mem::swap(&mut s.a, &mut s.b);
                if s.a.len() < 3 {
                    return Apart;
                }
            }
            if signed_area(&s.a).abs() <= f.min_area {
                return Apart;
            }
            let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
            for c in &s.a {
                let d = p.plane.at(c.x, c.y) - q.plane.at(c.x, c.y);
                lo = lo.min(d);
                hi = hi.max(d);
            }
            Relation::from_range(lo, hi, f.depth, tie)
        }
        (Shape::Line(ends, half), Shape::Face(face)) => {
            if let Some((t0, t1)) = clip_line(face, ends, 0.0)
                && (t1 - t0) * (ends[1].x - ends[0].x).hypot(ends[1].y - ends[0].y)
                    > f.min_area.sqrt()
            {
                let d0 = q.plane.front(ends[0].lerp(ends[1], t0));
                let d1 = q.plane.front(ends[0].lerp(ends[1], t1));
                return Relation::from_range(d0.min(d1), d0.max(d1), f.depth, Front);
            }
            let Some((t0, t1)) = clip_line(face, ends, *half) else {
                return Apart;
            };
            let m = ends[0].lerp(ends[1], (t0 + t1) * 0.5);
            soft(m, q, face, f)
        }
        (Shape::Dot(c, r), Shape::Face(face)) => {
            let n = nearest(face, c.x, c.y);
            let d = (n.0 - c.x).hypot(n.1 - c.y);
            if d == 0.0 {
                let front = q.plane.front(*c) >= -f.depth;
                return if front { Front } else { Behind };
            }
            if d >= *r { Apart } else { soft(*c, q, face, f) }
        }
        (Shape::Line(a, ha), Shape::Line(b, hb)) => lines(a, b, ha + hb, tie, f),
        (Shape::Dot(c, r), Shape::Line(b, half)) => {
            let t = project_on(b, c.x, c.y);
            let n = b[0].lerp(b[1], t);
            if (n.x - c.x).hypot(n.y - c.y) >= r + half {
                Apart
            } else if c.z >= n.z - f.depth {
                SoftFront
            } else {
                SoftBehind
            }
        }
        (Shape::Dot(a, ra), Shape::Dot(b, rb)) => {
            if (a.x - b.x).hypot(a.y - b.y) >= ra + rb {
                Apart
            } else if (a.z - b.z).abs() <= f.depth {
                tie
            } else if a.z > b.z {
                Front
            } else {
                Behind
            }
        }
        _ => unreachable!("ranks are ordered above"),
    }
}

/// Where only the thickness of a mark reaches the face: in front if it is ahead
/// of the face's nearest point or of the face's plane carried on to the mark.
fn soft(m: P3, q: &Prim, face: &[P3], f: &Frame) -> Relation {
    let n = nearest(face, m.x, m.y);
    let z = q.plane.at(n.0, n.1).min(q.plane.at(m.x, m.y));
    if m.z >= z - f.depth {
        Relation::SoftFront
    } else {
        Relation::SoftBehind
    }
}

fn project_on(b: &[P3; 2], x: f64, y: f64) -> f64 {
    let (dx, dy) = (b[1].x - b[0].x, b[1].y - b[0].y);
    let l2 = dx * dx + dy * dy;
    if l2 > 0.0 {
        (((x - b[0].x) * dx + (y - b[0].y) * dy) / l2).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

fn lines(a: &[P3; 2], b: &[P3; 2], reach: f64, tie: Relation, f: &Frame) -> Relation {
    let (rx, ry) = (a[1].x - a[0].x, a[1].y - a[0].y);
    let (sx, sy) = (b[1].x - b[0].x, b[1].y - b[0].y);
    let d = rx * sy - ry * sx;
    let (qx, qy) = (b[0].x - a[0].x, b[0].y - a[0].y);
    if d.abs() > 1e-9 * (rx.hypot(ry) * sx.hypot(sy)) {
        let t = (qx * sy - qy * sx) / d;
        let u = (qx * ry - qy * rx) / d;
        if (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u) {
            let dz = a[0].lerp(a[1], t).z - b[0].lerp(b[1], u).z;
            return match () {
                () if dz.abs() <= f.depth => tie,
                () if dz > 0.0 => Relation::Front,
                () => Relation::Behind,
            };
        }
    }
    // No crossing: compare at the closest pair of ends.
    let mut best = (f64::INFINITY, 0.0);
    for p in a {
        let n = b[0].lerp(b[1], project_on(b, p.x, p.y));
        let g = (n.x - p.x).hypot(n.y - p.y);
        if g < best.0 {
            best = (g, p.z - n.z);
        }
    }
    for p in b {
        let n = a[0].lerp(a[1], project_on(a, p.x, p.y));
        let g = (n.x - p.x).hypot(n.y - p.y);
        if g < best.0 {
            best = (g, n.z - p.z);
        }
    }
    match best {
        (g, _) if g >= reach => Relation::Apart,
        (_, dz) if dz.abs() <= f.depth => match tie {
            Relation::Front => Relation::SoftFront,
            _ => Relation::SoftBehind,
        },
        (_, dz) if dz > 0.0 => Relation::SoftFront,
        _ => Relation::SoftBehind,
    }
}

/// Calls `visit` once for every pair whose bounds overlap, lower index first.
fn for_each_pair(prims: &[Prim], mut visit: impl FnMut(usize, usize)) {
    if prims.len() < 2 {
        return;
    }
    let mut b = Bounds::EMPTY;
    let (mut w, mut h) = (0.0, 0.0);
    for p in prims {
        b.add(p.bounds.x0, p.bounds.y0);
        b.add(p.bounds.x1, p.bounds.y1);
        w += p.bounds.x1 - p.bounds.x0;
        h += p.bounds.y1 - p.bounds.y0;
    }
    let n = prims.len() as f64;
    let limit = (n.sqrt() * 2.0).clamp(1.0, 1024.0);
    let count = |size: f64, mean: f64| {
        if mean > 0.0 {
            (size / (mean * 1.5)).clamp(1.0, limit) as usize
        } else {
            1
        }
    };
    let (nx, ny) = (count(b.x1 - b.x0, w / n), count(b.y1 - b.y0, h / n));
    let col = |x: f64| (((x - b.x0) / (b.x1 - b.x0).max(1e-300) * nx as f64) as usize).min(nx - 1);
    let row = |y: f64| (((y - b.y0) / (b.y1 - b.y0).max(1e-300) * ny as f64) as usize).min(ny - 1);
    let mut cells: Vec<Vec<u32>> = vec![Vec::new(); nx * ny];
    for (i, p) in prims.iter().enumerate() {
        let (c0, c1) = (col(p.bounds.x0), col(p.bounds.x1));
        for r in row(p.bounds.y0)..=row(p.bounds.y1) {
            for c in c0..=c1 {
                let cell = &mut cells[r * nx + c];
                for &j in cell.iter() {
                    let q = &prims[j as usize];
                    // Report a pair only in the first cell that both share.
                    if p.bounds.overlaps(&q.bounds)
                        && col(p.bounds.x0.max(q.bounds.x0)) == c
                        && row(p.bounds.y0.max(q.bounds.y0)) == r
                    {
                        visit(j as usize, i);
                    }
                }
                cell.push(i as u32);
            }
        }
    }
}

/// Cuts faces and lines along the lines where they pass through other faces.
fn cut_intersections(prims: Vec<Prim>, f: &Frame) -> Vec<Prim> {
    let mut cuts: Vec<Vec<u32>> = vec![Vec::new(); prims.len()];
    let mut s = Scratch::default();
    for_each_pair(&prims, |i, j| {
        if relate(&prims[j], &prims[i], true, f, &mut s) == Relation::Crossing {
            // A line is cut by a face; of two faces, the one cut already goes on.
            let cut_i = match (prims[i].rank(), prims[j].rank()) {
                (1, 0) => true,
                (0, 1) => false,
                _ => cuts[i].len() > cuts[j].len(),
            };
            let (cut, by) = if cut_i { (i, j) } else { (j, i) };
            cuts[cut].push(by as u32);
        }
    });
    if cuts.iter().all(Vec::is_empty) {
        return prims;
    }
    let mut out = Vec::with_capacity(prims.len() * 2);
    for (i, p) in prims.iter().enumerate() {
        if cuts[i].is_empty() {
            out.push(p.clone());
            continue;
        }
        let mut pieces = vec![p.clone()];
        for &by in &cuts[i] {
            let q = &prims[by as usize];
            let mut next = Vec::with_capacity(pieces.len() + 1);
            for piece in pieces {
                if relate(&piece, q, true, f, &mut s) == Relation::Crossing {
                    let (back, front) = split(&piece, &q.plane, f);
                    next.extend(back);
                    next.extend(front);
                } else {
                    next.push(piece);
                }
            }
            pieces = next;
        }
        out.extend(pieces);
    }
    out
}

/// The parts of a primitive behind and in front of a plane.
fn split(p: &Prim, plane: &Plane, f: &Frame) -> (Option<Prim>, Option<Prim>) {
    match &p.item.shape {
        Shape::Face(v) => {
            let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
            for c in v {
                let d = plane.front(*c);
                lo = lo.min(d);
                hi = hi.max(d);
            }
            if lo >= -f.depth {
                return (None, Some(p.clone()));
            }
            if hi <= f.depth {
                return (Some(p.clone()), None);
            }
            let (mut back, mut front) = (Vec::new(), Vec::new());
            clip(v, |c| -plane.front(c), &mut back);
            clip(v, |c| plane.front(c), &mut front);
            (
                p.piece(Shape::Face(back), f.min_area),
                p.piece(Shape::Face(front), f.min_area),
            )
        }
        Shape::Line(ends, half) => {
            let (d0, d1) = (plane.front(ends[0]), plane.front(ends[1]));
            if d0.min(d1) >= -f.depth {
                return (None, Some(p.clone()));
            }
            if d0.max(d1) <= f.depth {
                return (Some(p.clone()), None);
            }
            let m = ends[0].lerp(ends[1], d0 / (d0 - d1));
            let first = p.piece(Shape::Line([ends[0], m], *half), f.min_area);
            let second = p.piece(Shape::Line([m, ends[1]], *half), f.min_area);
            if d0 < 0.0 {
                (first, second)
            } else {
                (second, first)
            }
        }
        Shape::Dot(c, _) => {
            if plane.front(*c) >= -f.depth {
                (None, Some(p.clone()))
            } else {
                (Some(p.clone()), None)
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Links {
    /// With what has to stay together.
    Whole,
    All,
    Hard,
}

/// For every primitive, those that must be drawn after it.
struct Graph {
    above: Vec<Vec<(u32, bool)>>,
    /// For parts of one thing, the next one.
    beside: Vec<Option<u32>>,
}

impl Graph {
    fn build(prims: &[Prim], f: &Frame) -> Self {
        let mut above = vec![Vec::new(); prims.len()];
        let mut s = Scratch::default();
        for_each_pair(prims, |i, j| {
            let (i32_, j32) = (i as u32, j as u32);
            match relate(&prims[j], &prims[i], true, f, &mut s) {
                Relation::Apart => {}
                Relation::Front => above[i].push((j32, true)),
                Relation::Behind => above[j].push((i32_, true)),
                Relation::SoftFront => above[i].push((j32, false)),
                Relation::SoftBehind => above[j].push((i32_, false)),
                // What rounding leaves after a cut is thinner than a hairline.
                Relation::Crossing => {
                    if prims[j].depth >= prims[i].depth {
                        above[i].push((j32, false));
                    } else {
                        above[j].push((i32_, false));
                    }
                }
            }
        });
        Self {
            above,
            beside: Vec::new(),
        }
    }

    /// Ties the parts of each of these keys into a ring, so that they have one place.
    fn join(&mut self, prims: &[Prim], whole: &[usize]) {
        self.beside = vec![None; prims.len()];
        let mut ends: HashMap<usize, (u32, u32)> = HashMap::new();
        for (i, prim) in prims.iter().enumerate() {
            // Pieces of what was cut are on both sides of something.
            if prim.item.cut || whole.binary_search(&prim.item.key).is_err() {
                continue;
            }
            let i = i as u32;
            let (first, last) = ends.entry(prim.item.key).or_insert((i, i));
            self.beside[*last as usize] = Some(i);
            self.beside[i as usize] = Some(*first);
            *last = i;
        }
    }

    /// `local` is scratch space, one entry per primitive, left as it was found.
    fn sort(
        &self,
        nodes: &[u32],
        links: Links,
        prims: &[Prim],
        f: &Frame,
        local: &mut [u32],
        out: &mut Vec<Item>,
    ) {
        for (k, &v) in nodes.iter().enumerate() {
            local[v as usize] = k as u32;
        }
        let next: Vec<Vec<u32>> = nodes
            .iter()
            .map(|&v| {
                self.above[v as usize]
                    .iter()
                    .filter(|(_, hard)| *hard || links != Links::Hard)
                    .map(|(w, _)| *w)
                    .chain(
                        self.beside
                            .get(v as usize)
                            .copied()
                            .flatten()
                            .filter(|_| links == Links::Whole),
                    )
                    .map(|w| local[w as usize])
                    .filter(|w| *w != u32::MAX)
                    .collect()
            })
            .collect();
        for &v in nodes {
            local[v as usize] = u32::MAX;
        }
        let (ring, members) = components(&next);

        // Kahn's algorithm over the rings. Among those that are ready the group in hand goes on, then comes the lowest one.
        let n = members.len();
        let mut waits = vec![0u32; n];
        for (v, ws) in next.iter().enumerate() {
            for &w in ws {
                if ring[v] != ring[w as usize] {
                    waits[ring[w as usize] as usize] += 1;
                }
            }
        }
        // The group and the number of the first member, which is also the order in which a group is drawn.
        let rank = |r: usize| {
            let first = members[r].iter().map(|&m| nodes[m as usize]).min();
            let first = first.unwrap_or(0);
            (prims[first as usize].item.group, first)
        };
        let mut ready: BTreeMap<u32, BinaryHeap<Reverse<(u32, u32)>>> = BTreeMap::new();
        for r in (0..n).filter(|&r| waits[r] == 0) {
            let (group, first) = rank(r);
            ready
                .entry(group)
                .or_default()
                .push(Reverse((first, r as u32)));
        }
        let mut hand = 0;
        loop {
            let group = match ready.get(&hand) {
                Some(_) => hand,
                None => match ready.first_key_value() {
                    Some((&group, _)) => group,
                    None => break,
                },
            };
            hand = group;
            let Some(queue) = ready.get_mut(&group) else {
                break;
            };
            let Some(Reverse((_, r))) = queue.pop() else {
                break;
            };
            if queue.is_empty() {
                ready.remove(&group);
            }
            let r = r as usize;
            match members[r].as_slice() {
                [one] => out.push(prims[nodes[*one as usize] as usize].item.clone()),
                all => {
                    let mut all: Vec<u32> = all.iter().map(|&m| nodes[m as usize]).collect();
                    all.sort_unstable();
                    let less = match links {
                        Links::Whole => Some(Links::All),
                        Links::All => Some(Links::Hard),
                        Links::Hard => None,
                    };
                    if let Some(less) = less {
                        self.sort(&all, less, prims, f, local, out);
                    } else {
                        bsp(
                            all.iter().map(|&v| prims[v as usize].clone()).collect(),
                            f,
                            out,
                        );
                    }
                }
            }
            for &m in &members[r] {
                for &w in &next[m as usize] {
                    let t = ring[w as usize] as usize;
                    if t != r {
                        waits[t] -= 1;
                        if waits[t] == 0 {
                            let (group, first) = rank(t);
                            ready
                                .entry(group)
                                .or_default()
                                .push(Reverse((first, t as u32)));
                        }
                    }
                }
            }
        }
    }
}

/// Strongly connected components (Tarjan, without recursion): the group of each
/// node and the nodes of each group.
fn components(next: &[Vec<u32>]) -> (Vec<u32>, Vec<Vec<u32>>) {
    const NEW: u32 = u32::MAX;
    let n = next.len();
    let (mut index, mut low) = (vec![NEW; n], vec![0u32; n]);
    let (mut group, mut members) = (vec![NEW; n], Vec::new());
    let mut stack = Vec::new();
    let mut calls: Vec<(u32, usize)> = Vec::new();
    let mut counter = 0;
    for root in 0..n {
        if index[root] != NEW {
            continue;
        }
        calls.push((root as u32, 0));
        while let Some((v, k)) = calls.pop() {
            let vi = v as usize;
            if k == 0 {
                index[vi] = counter;
                low[vi] = counter;
                counter += 1;
                stack.push(v);
            } else {
                let child = next[vi][k - 1] as usize;
                low[vi] = low[vi].min(low[child]);
            }
            let mut k = k;
            let mut descend = None;
            while let Some(&w) = next[vi].get(k) {
                k += 1;
                let wi = w as usize;
                if index[wi] == NEW {
                    descend = Some(w);
                    break;
                }
                if group[wi] == NEW {
                    low[vi] = low[vi].min(index[wi]);
                }
            }
            if let Some(w) = descend {
                calls.push((v, k));
                calls.push((w, 0));
            } else if low[vi] == index[vi] {
                let mut set = Vec::new();
                while let Some(w) = stack.pop() {
                    group[w as usize] = members.len() as u32;
                    set.push(w);
                    if w == v {
                        break;
                    }
                }
                members.push(set);
            }
        }
    }
    (group, members)
}

/// Orders primitives that cover each other in a ring by cutting them with each
/// other's planes.
fn bsp(prims: Vec<Prim>, f: &Frame, out: &mut Vec<Item>) {
    enum Step {
        Sort(Vec<Prim>),
        Emit(Vec<Prim>),
    }
    let mut steps = vec![Step::Sort(prims)];
    while let Some(step) = steps.pop() {
        let prims = match step {
            Step::Emit(ps) => {
                out.extend(ps.into_iter().map(|p| p.item));
                continue;
            }
            Step::Sort(ps) => ps,
        };
        let Some(at) = prims
            .iter()
            .enumerate()
            .filter(|(_, p)| p.rank() == 0)
            .max_by(|(_, a), (_, b)| face_area(a).total_cmp(&face_area(b)))
            .map(|(i, _)| i)
        else {
            let mut rest = prims;
            rest.sort_by(|a, b| a.depth.total_cmp(&b.depth));
            out.extend(rest.into_iter().map(|p| p.item));
            continue;
        };
        let plane = prims[at].plane;
        let (mut back, mut on, mut front) = (Vec::new(), Vec::new(), Vec::new());
        for (i, p) in prims.into_iter().enumerate() {
            let flat = p.rank() == 0
                && points(&p.item.shape)
                    .iter()
                    .all(|c| plane.front(*c).abs() <= f.depth);
            if i == at || flat {
                on.push(p);
                continue;
            }
            let (b, a) = split(&p, &plane, f);
            back.extend(b);
            front.extend(a);
        }
        // Last in, first out: behind, on the plane, in front.
        if !front.is_empty() {
            steps.push(Step::Sort(front));
        }
        steps.push(Step::Emit(on));
        if !back.is_empty() {
            steps.push(Step::Sort(back));
        }
    }
}

fn face_area(p: &Prim) -> f64 {
    match &p.item.shape {
        Shape::Face(v) => signed_area(v).abs(),
        _ => 0.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A small xorshift generator, so the tests need no crate.
    struct Rng(u64);

    impl Rng {
        fn next(&mut self) -> f64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 >> 11) as f64 / (1u64 << 53) as f64
        }

        fn point(&mut self, size: f64) -> P3 {
            P3::new(self.next() * size, self.next() * size, self.next() * size)
        }
    }

    fn depth_at(v: &[P3], x: f64, y: f64) -> Option<f64> {
        let sign = signed_area(v).signum();
        edges(v)
            .all(|(a, b)| sign * edge(a, b, x, y) > 1e-7)
            .then(|| plane_of(v).map(|p| p.at(x, y)))
            .flatten()
    }

    /// Compares the painter's list with a depth buffer at scattered points:
    /// the last face drawn over a point must be the nearest face there.
    fn wrong_points(faces: &[Vec<P3>], order: &[Item], rng: &mut Rng, size: f64) -> (usize, usize) {
        let (mut wrong, mut seen) = (0, 0);
        for _ in 0..4000 {
            let (x, y) = (rng.next() * size, rng.next() * size);
            let mut depths: Vec<(f64, usize)> = faces
                .iter()
                .enumerate()
                .filter_map(|(i, f)| depth_at(f, x, y).map(|z| (z, i)))
                .collect();
            depths.sort_by(|a, b| b.0.total_cmp(&a.0));
            let Some(&(z, nearest)) = depths.first() else {
                continue;
            };
            if depths.get(1).is_some_and(|d| z - d.0 < 1e-3) {
                continue;
            }
            let top = order.iter().rev().find(|i| match &i.shape {
                Shape::Face(v) => depth_at(v, x, y).is_some(),
                _ => false,
            });
            // A point on a cut belongs to neither piece.
            let Some(top) = top else { continue };
            seen += 1;
            if top.key != nearest {
                wrong += 1;
            }
        }
        (wrong, seen)
    }

    fn faces_of(faces: &[Vec<P3>]) -> Vec<Item> {
        faces
            .iter()
            .enumerate()
            .map(|(i, f)| Item::new(Shape::Face(f.clone()), i, 0))
            .collect()
    }

    #[test]
    fn random_intersecting_triangles_match_a_depth_buffer() {
        let mut rng = Rng(7);
        for round in 0..40 {
            let n = 3 + round;
            let faces: Vec<Vec<P3>> = (0..n)
                .map(|_| (0..3).map(|_| rng.point(100.0)).collect())
                .collect();
            let order = painter_order(faces_of(&faces));
            let (wrong, seen) = wrong_points(&faces, &order, &mut rng, 100.0);
            assert!(seen > 100, "round {round}: only {seen} points covered");
            assert!(
                wrong * 1000 <= seen,
                "round {round}: {wrong} of {seen} wrong"
            );
        }
    }

    #[test]
    fn a_ring_of_overlapping_faces_gets_an_order() {
        // Three bars, each over the next: no order exists without a cut.
        let bar = |ax: f64, ay: f64, az: f64, bx: f64, by: f64, bz: f64| {
            let (dx, dy) = (bx - ax, by - ay);
            let l = dx.hypot(dy);
            let (nx, ny) = (-dy / l * 5.0, dx / l * 5.0);
            vec![
                P3::new(ax + nx, ay + ny, az),
                P3::new(bx + nx, by + ny, bz),
                P3::new(bx - nx, by - ny, bz),
                P3::new(ax - nx, ay - ny, az),
            ]
        };
        let faces = vec![
            bar(10.0, 20.0, 0.0, 90.0, 20.0, 10.0),
            bar(80.0, 10.0, 0.0, 45.0, 90.0, 10.0),
            bar(55.0, 90.0, 0.0, 20.0, 10.0, 10.0),
        ];
        let order = painter_order(faces_of(&faces));
        assert!(order.len() > 3, "a ring has to be cut");
        let (wrong, seen) = wrong_points(&faces, &order, &mut Rng(3), 100.0);
        assert!(seen > 200);
        assert_eq!(wrong, 0);
    }

    #[test]
    fn parts_come_together_where_nothing_is_between_them() {
        let square = |x: f64, z: f64, key| {
            let corners = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
            let corners = corners.map(|[a, b]| P3::new(x + a, b, z)).to_vec();
            Item::new(Shape::Face(corners), key, 0)
        };
        let order = |items: &[Item], whole: &[usize]| {
            let found = order_with(items.to_vec(), whole);
            found.iter().map(|i| i.key).collect::<Vec<_>>()
        };
        // The second part of 1 is behind 2, which is behind nothing of 1.
        let list = [
            square(0.0, 5.0, 1),
            square(4.5, 4.0, 2),
            square(4.0, 3.0, 1),
        ];
        assert_eq!(order(&list, &[1]), [1, 1, 2]);
        // In front of one part and behind the other: there is no way.
        let list = [
            square(0.0, 5.0, 1),
            square(0.5, 4.0, 2),
            square(1.0, 3.0, 1),
        ];
        assert_eq!(order(&list, &[1]), [1, 2, 1]);
    }

    #[test]
    fn faces_that_do_not_meet_are_not_cut() {
        let quad = |z: f64| {
            vec![
                P3::new(0.0, 0.0, z),
                P3::new(10.0, 0.0, z),
                P3::new(10.0, 10.0, z),
                P3::new(0.0, 10.0, z),
            ]
        };
        let order = painter_order(faces_of(&[quad(3.0), quad(1.0), quad(2.0)]));
        let keys: Vec<usize> = order.iter().map(|i| i.key).collect();
        assert_eq!(keys, [1, 2, 0]);
        assert!(order.iter().all(|i| !i.cut));
    }

    #[test]
    fn a_line_through_a_face_is_half_hidden() {
        let face = vec![
            P3::new(0.0, 0.0, 5.0),
            P3::new(10.0, 0.0, 5.0),
            P3::new(10.0, 10.0, 5.0),
            P3::new(0.0, 10.0, 5.0),
        ];
        let line = [P3::new(2.0, 5.0, 0.0), P3::new(8.0, 5.0, 10.0)];
        let order = painter_order(vec![
            Item::new(Shape::Line(line, 0.5), 1, 0),
            Item::new(Shape::Face(face), 0, 0),
        ]);
        let keys: Vec<usize> = order.iter().map(|i| i.key).collect();
        assert_eq!(keys, [1, 0, 1]);
        let Shape::Line([a, b], _) = order[0].shape else {
            panic!("a line is behind")
        };
        assert!(
            (a.x.max(b.x) - 5.0).abs() < 1e-9,
            "cut where it meets the face"
        );
    }

    #[test]
    fn lines_and_markers_on_a_face_are_drawn_over_it() {
        let face = vec![
            P3::new(0.0, 0.0, 0.0),
            P3::new(10.0, 0.0, 10.0),
            P3::new(0.0, 10.0, 0.0),
        ];
        let edge = [P3::new(0.0, 0.0, 0.0), P3::new(10.0, 0.0, 10.0)];
        let order = painter_order(vec![
            Item::new(Shape::Dot(P3::new(3.0, 2.0, 3.0), 2.0), 2, 0),
            Item::new(Shape::Line(edge, 1.0), 1, 0),
            Item::new(Shape::Face(face), 0, 0),
        ]);
        let keys: Vec<usize> = order.iter().map(|i| i.key).collect();
        assert_eq!(keys, [0, 1, 2]);
    }

    #[test]
    fn markers_alone_go_by_their_depth() {
        let dot = |z, key| Item::new(Shape::Dot(P3::new(0.0, 0.0, z), 1.0), key, key as u32);
        let order = painter_order(vec![
            dot(3.0, 2),
            dot(1.0, 1),
            dot(3.0, 0),
            dot(f64::NAN, 3),
        ]);
        assert_eq!(order.iter().map(|i| i.key).collect::<Vec<_>>(), [1, 0, 2]);
    }

    #[test]
    fn bad_input_is_dropped() {
        assert!(painter_order(Vec::new()).is_empty());
        let nan = vec![
            P3::new(f64::NAN, 0.0, 0.0),
            P3::new(1.0, 0.0, 0.0),
            P3::new(0.0, 1.0, 0.0),
        ];
        let thin = vec![
            P3::new(0.0, 0.0, 0.0),
            P3::new(1.0, 1.0, 5.0),
            P3::new(2.0, 2.0, 0.0),
        ];
        let good = vec![
            P3::new(0.0, 0.0, 0.0),
            P3::new(1.0, 0.0, 0.0),
            P3::new(0.0, 1.0, 0.0),
        ];
        let order = painter_order(faces_of(&[nan, thin, good]));
        assert_eq!(order.len(), 1);
        assert_eq!(order[0].key, 2);
    }

    /// Two wavy surfaces through each other, seen from above at an angle.
    #[test]
    fn two_surfaces_through_each_other_match_a_depth_buffer() {
        let n = 24;
        let mut faces = Vec::new();
        for (k, sign) in [(0, 1.0), (1, -1.0)] {
            let at = |i: usize, j: usize| {
                let (u, v) = (i as f64 / n as f64, j as f64 / n as f64);
                let h = sign * ((u * 6.0).sin() + (v * 5.0).cos()) * 0.2 + 0.01 * k as f64;
                let (sx, sy) = (u - 0.5, v - 0.5);
                let (rx, ry) = (sx * 0.8 - sy * 0.6, sx * 0.6 + sy * 0.8);
                P3::new(
                    50.0 + rx * 65.0,
                    50.0 + ry * 35.0 - h * 55.0,
                    -ry * 55.0 + h * 35.0,
                )
            };
            for i in 0..n {
                for j in 0..n {
                    faces.push(vec![at(i, j), at(i + 1, j), at(i + 1, j + 1)]);
                    faces.push(vec![at(i, j), at(i + 1, j + 1), at(i, j + 1)]);
                }
            }
        }
        let order = painter_order(faces_of(&faces));
        let (wrong, seen) = wrong_points(&faces, &order, &mut Rng(11), 100.0);
        assert!(seen > 1000);
        assert!(wrong * 500 <= seen, "{wrong} of {seen} wrong");
        assert!(
            order.len() < faces.len() * 2,
            "{} pieces of {}",
            order.len(),
            faces.len()
        );
    }

    #[test]
    #[ignore = "timing"]
    fn timing() {
        for n in [50, 100, 200] {
            let mut items = Vec::new();
            let at = |i: usize, j: usize| {
                let (u, v) = (i as f64 / n as f64 - 0.5, j as f64 / n as f64 - 0.5);
                let h = (u * 12.0).sin() * (v * 12.0).cos() * 0.3;
                let (rx, ry) = (u * 0.8 - v * 0.6, u * 0.6 + v * 0.8);
                P3::new(rx * 650.0, ry * 350.0 - h * 550.0, -ry * 550.0 + h * 350.0)
            };
            for i in 0..n {
                for j in 0..n {
                    let k = items.len();
                    items.push(Item::new(
                        Shape::Face(vec![at(i, j), at(i + 1, j), at(i + 1, j + 1)]),
                        k,
                        0,
                    ));
                    items.push(Item::new(
                        Shape::Face(vec![at(i, j), at(i + 1, j + 1), at(i, j + 1)]),
                        k,
                        0,
                    ));
                }
            }
            let count = items.len();
            let t = std::time::Instant::now();
            let out = painter_order(items);
            println!("{n}x{n}: {count} -> {} in {:?}", out.len(), t.elapsed());
        }
    }
}
