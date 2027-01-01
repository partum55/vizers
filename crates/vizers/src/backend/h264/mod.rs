//! An encoder of H.264, the video that every program for presentations plays (ITU-T H.264, Constrained Baseline).
//!
//! It is made for charts: large still areas, sharp edges, and things that move as they are. So it has one quality for
//! everything and no target for the size, looks for movement by whole pixels, and blurs nothing between blocks. Each block of 16
//! by 16 pixels is written in the ways that are left after a quick look, and the one with the best balance of bits and errors
//! stays.

mod bits;
mod cavlc;
mod predict;
mod transform;

use bits::Bits;
use cavlc::{Context, block};
use predict::Around;
use transform::{Quantiser, ZIGZAG, forward, hadamard, inverse, small_hadamard};

/// A picture as light and two differences of colour, which have half as many pixels each way.
pub type Planes = [Vec<u8>; 3];

/// Where each of the 16 small blocks is, in the order that they are written.
const ORDER: [(usize, usize); 16] = [
    (0, 0),
    (1, 0),
    (0, 1),
    (1, 1),
    (2, 0),
    (3, 0),
    (2, 1),
    (3, 1),
    (0, 2),
    (1, 2),
    (0, 3),
    (1, 3),
    (2, 2),
    (3, 2),
    (2, 3),
    (3, 3),
];

/// The numbers for which quarters of a block have something in them, by how often they occur: guessed from the same picture,
/// and from the one before.
#[rustfmt::skip]
const FILLED: [[u8; 48]; 2] = [
    [47,31,15,0,23,27,29,30,7,11,13,14,39,43,45,46,16,3,5,10,12,19,21,26,28,35,37,42,44,1,2,4,8,17,18,20,24,6,9,22,25,32,33,34,36,40,38,41],
    [0,16,1,2,4,8,32,3,5,10,12,15,47,7,11,13,14,6,9,31,35,37,42,44,33,34,36,40,39,43,45,46,17,18,20,24,19,21,26,28,23,27,29,30,22,25,38,41],
];

/// How far a block may have moved, in pixels.
const REACH: i32 = 120;

/// Right and down, in pixels.
type Move = (i32, i32);

/// What the blocks that come after a block have to know of it.
#[derive(Clone, Copy, Default)]
struct Known {
    /// Where it came from; `None` if it was guessed from its own picture.
    from: Option<Move>,
    /// The directions of its small blocks, if it was guessed by these.
    modes: Option<[u8; 16]>,
    /// How many numbers each small block has: 16 of light, row by row, and 4 for each colour.
    light: [u8; 16],
    color: [[u8; 4]; 2],
}

/// One way to write a block.
struct Way {
    bits: Bits,
    pixels: (Pixels<256>, [Pixels<64>; 2]),
    known: Known,
}

type Pixels<const N: usize> = [u8; N];

/// The pixels of one block of the picture.
#[derive(PartialEq)]
struct Source {
    light: Pixels<256>,
    color: [Pixels<64>; 2],
}

pub struct Encoder {
    /// In blocks of 16 by 16.
    size: (usize, usize),
    qp: u8,
    /// The quantiser of the colours.
    color_qp: u8,
    /// The picture as a player has it, and the one before.
    now: Planes,
    before: Planes,
    /// The picture before as it was given.
    given: Planes,
    known: Vec<Known>,
    number: u32,
    keys: u32,
}

/// How many pixels differ and by how much.
fn distance(a: &[u8], b: &[u8]) -> u32 {
    a.iter()
        .zip(b)
        .map(|(a, b)| u32::from(a.abs_diff(*b)))
        .sum()
}

fn error(a: &[u8], b: &[u8]) -> u64 {
    let square = |(a, b): (&u8, &u8)| u64::from(a.abs_diff(*b)).pow(2);
    a.iter().zip(b).map(square).sum()
}

/// A square of a plane whose right lower part may be outside.
fn cut<const N: usize>(plane: &[u8], stride: usize, x: usize, y: usize, side: usize) -> Pixels<N> {
    let mut out = [0; N];
    for (r, row) in out.chunks_mut(side).enumerate() {
        row.copy_from_slice(&plane[(y + r) * stride + x..][..side]);
    }
    out
}

fn paste(plane: &mut [u8], stride: usize, x: usize, y: usize, side: usize, pixels: &[u8]) {
    for (r, row) in pixels.chunks(side).enumerate() {
        plane[(y + r) * stride + x..][..side].copy_from_slice(row);
    }
}

/// The small block at a place as differences of a guess.
fn differences<const N: usize>(
    a: &Pixels<N>,
    b: &Pixels<N>,
    side: usize,
    x: usize,
    y: usize,
) -> [i32; 16] {
    std::array::from_fn(|i| {
        let at = (4 * y + i / 4) * side + 4 * x + i % 4;
        i32::from(a[at]) - i32::from(b[at])
    })
}

/// Adds them back to the guess.
fn add_back<const N: usize>(
    guess: &mut Pixels<N>,
    block: &[i32; 16],
    side: usize,
    x: usize,
    y: usize,
) {
    for (i, d) in block.iter().enumerate() {
        let p = &mut guess[(4 * y + i / 4) * side + 4 * x + i % 4];
        *p = (i32::from(*p) + d).clamp(0, 255) as u8;
    }
}

fn in_order(block: &[i32; 16]) -> [i32; 16] {
    ZIGZAG.map(|i| block[i])
}

/// What is left of the colours of a block after a guess.
struct Colors {
    averages: [[i32; 4]; 2],
    rest: [[[i32; 16]; 4]; 2],
    /// 0 for nothing, 1 for averages only, 2 for everything.
    filled: u32,
    pixels: [Pixels<64>; 2],
}

impl Colors {
    fn new(source: &Source, guess: [Pixels<64>; 2], q: Quantiser) -> Self {
        let mut all = Self {
            averages: [[0; 4]; 2],
            rest: [[[0; 16]; 4]; 2],
            filled: 0,
            pixels: guess,
        };
        for c in 0..2 {
            let mut blocks: [[i32; 16]; 4] = std::array::from_fn(|i| {
                let mut b = differences(&source.color[c], &guess[c], 8, i % 2, i / 2);
                forward(&mut b);
                b
            });
            let mut averages = small_hadamard(blocks.map(|b| b[0]));
            q.quantise_averages(&mut averages);
            for b in &mut blocks {
                b[0] = 0;
                q.quantise(b);
            }
            (all.averages[c], all.rest[c]) = (averages, blocks);
            if blocks.iter().flatten().any(|v| *v != 0) {
                all.filled = 2;
            } else if averages.iter().any(|v| *v != 0) {
                all.filled = all.filled.max(1);
            }
            let mut back = small_hadamard(averages);
            q.back_color_averages(&mut back);
            for (i, b) in blocks.iter_mut().enumerate() {
                q.back(b);
                b[0] = back[i];
                inverse(b);
                add_back(&mut all.pixels[c], b, 8, i % 2, i / 2);
            }
        }
        all
    }
}

impl Encoder {
    /// For pictures of so many blocks of 16 by 16 pixels across and down.
    pub fn new(size: (usize, usize), qp: u8) -> Self {
        // Table 8-15: above 29 the colours are kept more exactly than the light.
        const ABOVE: [u8; 22] = [
            29, 30, 31, 32, 32, 33, 34, 34, 35, 35, 36, 36, 37, 37, 37, 38, 38, 38, 39, 39, 39, 39,
        ];
        let blank = || {
            let n = size.0 * size.1;
            [vec![0; 256 * n], vec![0; 64 * n], vec![0; 64 * n]]
        };
        Self {
            size,
            qp,
            color_qp: if qp < 30 {
                qp
            } else {
                ABOVE[usize::from(qp) - 30]
            },
            now: blank(),
            before: blank(),
            given: blank(),
            known: vec![Known::default(); size.0 * size.1],
            number: 0,
            keys: 0,
        }
    }

    /// What a player needs first: the size, of which `seen` pixels are shown, the level, and how many frames there are in
    /// `time` of so many parts of a second.
    pub fn head(&self, seen: (usize, usize), level: u8, (parts, time): (u32, u32)) -> [Vec<u8>; 2] {
        let mut s = Bits::default();
        // The profile, and that it keeps to the rules of both Baseline and Main.
        s.put(66, 8);
        s.put(0b1100_0000, 8);
        s.put(level.into(), 8);
        s.unsigned(0);
        s.unsigned(4); // frames are counted in 8 bits
        s.unsigned(2); // and shown in their order
        s.unsigned(1); // each from the one before
        s.flag(false);
        s.unsigned(self.size.0 as u32 - 1);
        s.unsigned(self.size.1 as u32 - 1);
        s.flag(true); // no half pictures
        s.flag(true);
        let beyond = (16 * self.size.0 - seen.0, 16 * self.size.1 - seen.1);
        s.flag(beyond != (0, 0));
        if beyond != (0, 0) {
            let sides = [0, beyond.0 / 2, 0, beyond.1 / 2];
            sides.into_iter().for_each(|v| s.unsigned(v as u32));
        }
        // Colours are BT.709, from 16 to 235.
        s.flag(true);
        s.flag(false);
        s.flag(false);
        s.flag(true);
        s.put(5, 3);
        s.flag(false);
        s.flag(true);
        (0..3).for_each(|_| s.put(1, 8));
        s.flag(false);
        s.flag(true);
        s.put(time, 32);
        s.put(2 * parts, 32);
        s.flag(true);
        s.flag(false);
        s.flag(false);
        s.flag(false);
        // Nothing waits for a later picture.
        s.flag(true);
        s.flag(true);
        [0, 0, 10, 10, 0, 1].into_iter().for_each(|v| s.unsigned(v));

        let mut p = Bits::default();
        p.unsigned(0);
        p.unsigned(0);
        p.flag(false);
        p.flag(false);
        (0..3).for_each(|_| p.unsigned(0));
        p.flag(false);
        p.put(0, 2);
        p.signed(i32::from(self.qp) - 26);
        p.signed(0);
        p.signed(0);
        p.flag(true); // pictures say themselves that nothing is blurred
        p.flag(false);
        p.flag(false);
        [s.into_unit(0x67), p.into_unit(0x68)]
    }

    /// Encodes the next picture. A `key` can be shown without those before it. The first has to be one.
    pub fn encode(&mut self, picture: &Planes, key: bool) -> Vec<u8> {
        std::mem::swap(&mut self.now, &mut self.before);
        let mut bits = Bits::default();
        bits.unsigned(0);
        bits.unsigned(if key { 7 } else { 5 });
        bits.unsigned(0);
        self.number = if key { 0 } else { (self.number + 1) % 256 };
        bits.put(self.number, 8);
        if key {
            self.keys += 1;
            bits.unsigned(self.keys % 2);
            bits.put(0, 2);
        } else {
            bits.put(0, 3);
        }
        bits.signed(0);
        bits.unsigned(1); // no filter over the edges of blocks

        let mut skipped = 0;
        for y in 0..self.size.1 {
            for x in 0..self.size.0 {
                let source = self.source(picture, x, y);
                // Writing what is still there more exactly is not worth its bits.
                let still = !key && self.source(&self.given, x, y) == source;
                let way = if key {
                    self.best_within(&source, x, y, 0)
                } else if let Some((pixels, from)) = self.unchanged(&source, x, y, still) {
                    skipped += 1;
                    let known = Known {
                        from: Some(from),
                        ..Known::default()
                    };
                    self.keep(x, y, &pixels.0, &pixels.1, known);
                    continue;
                } else {
                    let moved = self.moved(&source, x, y, still);
                    // What has a short way from the picture before needs no other.
                    if still || moved.bits.len() < 48 {
                        moved
                    } else {
                        let within = self.best_within(&source, x, y, 5);
                        if self.cost(&source, &within) < self.cost(&source, &moved) {
                            within
                        } else {
                            moved
                        }
                    }
                };
                if !key {
                    bits.unsigned(skipped);
                    skipped = 0;
                }
                bits.append(&way.bits);
                self.keep(x, y, &way.pixels.0, &way.pixels.1, way.known);
            }
        }
        if skipped > 0 {
            bits.unsigned(skipped);
        }
        self.given.clone_from(picture);
        bits.into_unit(if key { 0x65 } else { 0x61 })
    }

    fn source(&self, picture: &Planes, x: usize, y: usize) -> Source {
        let wide = 16 * self.size.0;
        Source {
            light: cut(&picture[0], wide, 16 * x, 16 * y, 16),
            color: [1, 2].map(|c| cut(&picture[c], wide / 2, 8 * x, 8 * y, 8)),
        }
    }

    fn keep(&mut self, x: usize, y: usize, light: &[u8], color: &[Pixels<64>; 2], known: Known) {
        let wide = 16 * self.size.0;
        paste(&mut self.now[0], wide, 16 * x, 16 * y, 16, light);
        for c in 0..2 {
            paste(&mut self.now[c + 1], wide / 2, 8 * x, 8 * y, 8, &color[c]);
        }
        self.known[y * self.size.0 + x] = known;
    }

    /// Bits and errors on one scale.
    fn cost(&self, source: &Source, way: &Way) -> f64 {
        let worth = 0.85 * 2f64.powf((f64::from(self.qp) - 12.0) / 3.0);
        let mut off = error(&source.light, &way.pixels.0);
        for c in 0..2 {
            off += error(&source.color[c], &way.pixels.1[c]);
        }
        off as f64 + worth * way.bits.len() as f64
    }

    /// The block at this distance from another, if it was written before.
    fn beside(&self, x: usize, y: usize, right: isize, down: isize) -> Option<&Known> {
        let x = x.checked_add_signed(right).filter(|x| *x < self.size.0)?;
        let y = y.checked_add_signed(down)?;
        Some(&self.known[y * self.size.0 + x])
    }

    // ------------------------------------------------------------------------------------------ the numbers of a block

    /// How many numbers the small blocks beside this one have on average, where `own` are those of the same block.
    fn light_context(&self, x: usize, y: usize, own: &[u8; 16], bx: usize, by: usize) -> Context {
        let left = if bx > 0 {
            Some(own[4 * by + bx - 1])
        } else {
            self.beside(x, y, -1, 0).map(|k| k.light[4 * by + 3])
        };
        let above = if by > 0 {
            Some(own[4 * (by - 1) + bx])
        } else {
            self.beside(x, y, 0, -1).map(|k| k.light[12 + bx])
        };
        average(left, above)
    }

    fn write_light(
        &self,
        bits: &mut Bits,
        (x, y): (usize, usize),
        blocks: &[[i32; 16]; 16],
        filled: u32,
        without_average: bool,
    ) -> [u8; 16] {
        let mut counts = [0; 16];
        for (i, &(bx, by)) in ORDER.iter().enumerate() {
            if filled >> (i / 4) & 1 == 1 {
                let context = self.light_context(x, y, &counts, bx, by);
                let numbers = in_order(&blocks[4 * by + bx]);
                let from = usize::from(without_average);
                counts[4 * by + bx] = block(bits, &numbers[from..], context);
            }
        }
        counts
    }

    fn write_color(
        &self,
        bits: &mut Bits,
        (x, y): (usize, usize),
        colors: &Colors,
    ) -> [[u8; 4]; 2] {
        let mut counts = [[0; 4]; 2];
        if colors.filled > 0 {
            for averages in &colors.averages {
                block(bits, averages, Context::Averages);
            }
        }
        if colors.filled == 2 {
            for c in 0..2 {
                for i in 0..4 {
                    let left = if i % 2 == 1 {
                        Some(counts[c][i - 1])
                    } else {
                        self.beside(x, y, -1, 0).map(|k| k.color[c][i + 1])
                    };
                    let above = if i >= 2 {
                        Some(counts[c][i - 2])
                    } else {
                        self.beside(x, y, 0, -1).map(|k| k.color[c][i + 2])
                    };
                    let numbers = in_order(&colors.rest[c][i]);
                    counts[c][i] = block(bits, &numbers[1..], average(left, above));
                }
            }
        }
        counts
    }

    // ------------------------------------------------------------------------------------- from the picture before

    /// What the blocks around say about where this one came from.
    fn guess_move(&self, x: usize, y: usize) -> Move {
        let left = self.beside(x, y, -1, 0);
        let above = self.beside(x, y, 0, -1);
        let third = self
            .beside(x, y, 1, -1)
            .or_else(|| self.beside(x, y, -1, -1));
        if above.is_none() && third.is_none() {
            return left.and_then(|k| k.from).unwrap_or_default();
        }
        let moves = [left, above, third].map(|k| k.and_then(|k| k.from));
        let mut some = moves.iter().flatten();
        if let (Some(only), None) = (some.next(), some.next()) {
            return *only;
        }
        let middle = |f: fn(Move) -> i32| {
            let mut v = moves.map(|m| f(m.unwrap_or_default()));
            v.sort_unstable();
            v[1]
        };
        (middle(|m| m.0), middle(|m| m.1))
    }

    /// The same for a block about which nothing is written.
    fn guess_of_unchanged(&self, x: usize, y: usize) -> Move {
        let sides = [self.beside(x, y, -1, 0), self.beside(x, y, 0, -1)];
        if sides
            .iter()
            .any(|k| k.is_none_or(|k| k.from == Some((0, 0))))
        {
            return (0, 0);
        }
        self.guess_move(x, y)
    }

    fn light_from(&self, x: usize, y: usize, (right, down): Move) -> Pixels<256> {
        let (w, h) = (16 * self.size.0 as i32, 16 * self.size.1 as i32);
        let (x, y) = (16 * x as i32 + right, 16 * y as i32 + down);
        let plane = &self.before[0];
        if x >= 0 && y >= 0 && x + 16 <= w && y + 16 <= h {
            return cut(plane, w as usize, x as usize, y as usize, 16);
        }
        // Beyond the edge the last pixel goes on.
        std::array::from_fn(|i| {
            let px = (x + i as i32 % 16).clamp(0, w - 1);
            let py = (y + i as i32 / 16).clamp(0, h - 1);
            plane[(py * w + px) as usize]
        })
    }

    fn color_from(&self, x: usize, y: usize, (right, down): Move) -> [Pixels<64>; 2] {
        let (w, h) = (8 * self.size.0 as i32, 8 * self.size.1 as i32);
        let (x, y) = (8 * x as i32 + (right >> 1), 8 * y as i32 + (down >> 1));
        // An odd pixel of light is half a pixel of colour.
        let (fx, fy) = (4 * (right & 1), 4 * (down & 1));
        [1, 2].map(|c| {
            let at = |px: i32, py: i32| {
                i32::from(self.before[c][(py.clamp(0, h - 1) * w + px.clamp(0, w - 1)) as usize])
            };
            std::array::from_fn(|i| {
                let (px, py) = (x + i as i32 % 8, y + i as i32 / 8);
                let top = (8 - fx) * at(px, py) + fx * at(px + 1, py);
                let low = (8 - fx) * at(px, py + 1) + fx * at(px + 1, py + 1);
                (((8 - fy) * top + fy * low + 32) >> 6) as u8
            })
        })
    }

    /// The differences of the light from a guess: what is written, which quarters have something, and what comes back.
    fn light_rest(
        &self,
        source: &Source,
        guess: Pixels<256>,
    ) -> ([[i32; 16]; 16], u32, Pixels<256>) {
        let q = Quantiser::inter(self.qp);
        let (mut blocks, mut filled, mut pixels) = ([[0; 16]; 16], 0, guess);
        for (i, &(bx, by)) in ORDER.iter().enumerate() {
            let mut b = differences(&source.light, &guess, 16, bx, by);
            if b == [0; 16] {
                continue;
            }
            forward(&mut b);
            q.quantise(&mut b);
            if b == [0; 16] {
                continue;
            }
            filled |= 1 << (i / 4);
            blocks[4 * by + bx] = b;
            q.back(&mut b);
            inverse(&mut b);
            add_back(&mut pixels, &b, 16, bx, by);
        }
        (blocks, filled, pixels)
    }

    /// The pixels of a block about which nothing has to be written, if it is such a one.
    #[allow(clippy::type_complexity)]
    fn unchanged(
        &self,
        source: &Source,
        x: usize,
        y: usize,
        still: bool,
    ) -> Option<((Pixels<256>, [Pixels<64>; 2]), Move)> {
        let from = self.guess_of_unchanged(x, y);
        let light = self.light_from(x, y, from);
        if still && from == (0, 0) {
            return Some(((light, self.color_from(x, y, from)), from));
        }
        if distance(&source.light, &light) > 1024 || self.light_rest(source, light).1 != 0 {
            return None;
        }
        let color = self.color_from(x, y, from);
        let colors = Colors::new(source, color, Quantiser::inter(self.color_qp));
        (colors.filled == 0).then_some(((light, color), from))
    }

    /// Where the block was in the picture before, as far as a short search finds it.
    fn search(&self, source: &Source, x: usize, y: usize) -> Move {
        let guess = self.guess_move(x, y);
        let length = |v: i32| 2 * (8 * v.unsigned_abs() + 1).ilog2();
        let cost = |m: Move| {
            let bits = length(m.0 - guess.0) + length(m.1 - guess.1);
            distance(&source.light, &self.light_from(x, y, m)) + 2 * bits
        };
        let around = [(-1, 0), (0, -1), (1, -1)];
        let around = around.map(|(r, d)| self.beside(x, y, r, d).and_then(|k| k.from));
        let starts = [guess, (0, 0)]
            .into_iter()
            .chain(around.into_iter().flatten());
        let mut best = starts.map(|m| (cost(m), m)).min().unwrap_or_default();
        for step in [16, 8, 4, 2, 1] {
            // As long as a step this way helps.
            for _ in 0..8 {
                let (_, (right, down)) = best;
                let next = [
                    (-1, 0),
                    (1, 0),
                    (0, -1),
                    (0, 1),
                    (-1, -1),
                    (1, 1),
                    (1, -1),
                    (-1, 1),
                ]
                .map(|(r, d)| (right + r * step, down + d * step))
                .into_iter()
                .filter(|m| m.0.abs() <= REACH && m.1.abs() <= REACH)
                .map(|m| (cost(m), m))
                .min();
                match next {
                    Some(next) if next.0 < best.0 => best = next,
                    _ => break,
                }
            }
        }
        best.1
    }

    /// The block as it was somewhere in the picture before, and what has changed.
    fn moved(&self, source: &Source, x: usize, y: usize, still: bool) -> Way {
        let from = if still {
            (0, 0)
        } else {
            self.search(source, x, y)
        };
        let guess = self.guess_move(x, y);
        let (light, color) = (self.light_from(x, y, from), self.color_from(x, y, from));
        // What is still has nothing to add.
        let as_it_is = Source { light, color };
        let source = if still { &as_it_is } else { source };
        let (blocks, filled, light) = self.light_rest(source, light);
        let colors = Colors::new(source, color, Quantiser::inter(self.color_qp));
        let mut bits = Bits::default();
        bits.unsigned(0);
        // In quarters of a pixel.
        bits.signed(4 * (from.0 - guess.0));
        bits.signed(4 * (from.1 - guess.1));
        let filled = filled | colors.filled << 4;
        bits.unsigned(place(1, filled));
        if filled > 0 {
            bits.signed(0);
        }
        let known = Known {
            from: Some(from),
            modes: None,
            light: self.write_light(&mut bits, (x, y), &blocks, filled, false),
            color: self.write_color(&mut bits, (x, y), &colors),
        };
        Way {
            bits,
            pixels: (light, colors.pixels),
            known,
        }
    }

    // ---------------------------------------------------------------------------------------- from the same picture

    /// The best way from the same picture. `first` is the number of the first such kind of block.
    fn best_within(&self, source: &Source, x: usize, y: usize, first: u32) -> Way {
        let wide = 8 * self.size.0;
        let guesses = [1, 2].map(|c| predict::color(&around(&self.now[c], wide, 8 * x, 8 * y)));
        // Both colours go the same way.
        let (mode, guess) = (0..guesses[0].len())
            .map(|i| {
                let off = |c: usize| distance(&source.color[c], &guesses[c][i].1);
                (off(0) + off(1), i)
            })
            .min()
            .map(|(_, i)| (guesses[0][i].0, [guesses[0][i].1, guesses[1][i].1]))
            .unwrap_or((0, [[128; 64]; 2]));
        let colors = Colors::new(source, guess, Quantiser::intra(self.color_qp));
        let whole = self.as_one(source, x, y, first, mode, &colors);
        // An even area has no better way.
        if whole.bits.len() < 24 {
            return whole;
        }
        let parts = self.in_parts(source, x, y, first, mode, &colors);
        if self.cost(source, &parts) < self.cost(source, &whole) {
            parts
        } else {
            whole
        }
    }

    /// One guess for the whole block. The averages of its small blocks are written apart.
    fn as_one(
        &self,
        source: &Source,
        x: usize,
        y: usize,
        first: u32,
        color: u8,
        colors: &Colors,
    ) -> Way {
        let wide = 16 * self.size.0;
        let guesses = predict::whole(&around(&self.now[0], wide, 16 * x, 16 * y));
        let best = guesses
            .iter()
            .min_by_key(|g| distance(&source.light, &g.1))
            .expect("there is always the average");
        let q = Quantiser::intra(self.qp);
        let mut blocks: [[i32; 16]; 16] = std::array::from_fn(|i| {
            let mut b = differences(&source.light, &best.1, 16, i % 4, i / 4);
            forward(&mut b);
            b
        });
        let mut averages = blocks.map(|b| b[0]);
        hadamard(&mut averages);
        averages.iter_mut().for_each(|v| *v = (*v + 1) >> 1);
        q.quantise_averages(&mut averages);
        for b in &mut blocks {
            b[0] = 0;
            q.quantise(b);
        }
        let filled = if blocks.iter().flatten().any(|v| *v != 0) {
            15
        } else {
            0
        };
        let mut bits = Bits::default();
        bits.unsigned(
            first + 1 + u32::from(best.0) + 4 * colors.filled + 12 * u32::from(filled > 0),
        );
        bits.unsigned(color.into());
        bits.signed(0);
        let context = self.light_context(x, y, &[0; 16], 0, 0);
        block(&mut bits, &in_order(&averages), context);
        let light = self.write_light(&mut bits, (x, y), &blocks, filled, true);
        let known = Known {
            light,
            color: self.write_color(&mut bits, (x, y), colors),
            ..Known::default()
        };
        hadamard(&mut averages);
        q.back_averages(&mut averages);
        let mut pixels = best.1;
        for (i, b) in blocks.iter_mut().enumerate() {
            q.back(b);
            b[0] = averages[i];
            inverse(b);
            add_back(&mut pixels, b, 16, i % 4, i / 4);
        }
        Way {
            bits,
            pixels: (pixels, colors.pixels),
            known,
        }
    }

    /// A guess for each small block, from those before it.
    fn in_parts(
        &self,
        source: &Source,
        x: usize,
        y: usize,
        first: u32,
        color: u8,
        colors: &Colors,
    ) -> Way {
        let wide = 16 * self.size.0;
        let outer: Around<16> = around(&self.now[0], wide, 16 * x, 16 * y);
        // The pixels above the next block to the right.
        let beyond: Option<[u8; 4]> = (y > 0 && x + 1 < self.size.0).then(|| {
            let at = (16 * y - 1) * wide + 16 * x + 16;
            std::array::from_fn(|i| self.now[0][at + i])
        });
        let q = Quantiser::intra(self.qp);
        let (mut blocks, mut filled, mut pixels) = ([[0; 16]; 16], 0, [0; 256]);
        let mut modes = [2; 16];
        let mut head = Bits::default();
        for (i, &(bx, by)) in ORDER.iter().enumerate() {
            let at = |px: usize, py: usize| pixels[16 * py + px];
            let above: Option<[u8; 4]> = if by > 0 {
                Some(std::array::from_fn(|k| at(4 * bx + k, 4 * by - 1)))
            } else {
                outer.above.map(|a| std::array::from_fn(|k| a[4 * bx + k]))
            };
            let left: Option<[u8; 4]> = if bx > 0 {
                Some(std::array::from_fn(|k| at(4 * bx - 1, 4 * by + k)))
            } else {
                outer.left.map(|a| std::array::from_fn(|k| a[4 * by + k]))
            };
            let corner = match (bx, by) {
                (0, 0) => outer.corner,
                (0, _) => outer.left.map_or(0, |l| l[4 * by - 1]),
                (_, 0) => outer.above.map_or(0, |a| a[4 * bx - 1]),
                _ => at(4 * bx - 1, 4 * by - 1),
            };
            let next: Option<[u8; 4]> = match (bx, by) {
                (3, 0) => beyond,
                (_, 0) => outer
                    .above
                    .map(|a| std::array::from_fn(|k| a[4 * bx + 4 + k])),
                // These come later in the order.
                (3, _) | (1, 1 | 3) => None,
                _ => Some(std::array::from_fn(|k| at(4 * bx + 4 + k, 4 * by - 1))),
            };
            let around = Around {
                above,
                left,
                corner,
            };
            let usual = self.usual_mode(x, y, &modes, bx, by);
            let wanted: Pixels<16> = cut(&source.light, 16, 4 * bx, 4 * by, 4);
            let (_, mode, guess) = predict::small(&around, next)
                .into_iter()
                .map(|(mode, guess)| {
                    let off = distance(&wanted, &guess);
                    (off + if mode == usual { 0 } else { 8 }, mode, guess)
                })
                .min_by_key(|g| g.0)
                .expect("there is always the average");
            modes[4 * by + bx] = mode;
            head.flag(mode == usual);
            if mode != usual {
                head.put((mode - u8::from(mode > usual)).into(), 3);
            }
            paste(&mut pixels, 16, 4 * bx, 4 * by, 4, &guess);
            let mut b = differences(&source.light, &pixels, 16, bx, by);
            forward(&mut b);
            q.quantise(&mut b);
            if b != [0; 16] {
                filled |= 1 << (i / 4);
                blocks[4 * by + bx] = b;
                q.back(&mut b);
                inverse(&mut b);
                add_back(&mut pixels, &b, 16, bx, by);
            }
        }
        let mut bits = Bits::default();
        bits.unsigned(first);
        bits.append(&head);
        bits.unsigned(color.into());
        let filled = filled | colors.filled << 4;
        bits.unsigned(place(0, filled));
        if filled > 0 {
            bits.signed(0);
        }
        let known = Known {
            from: None,
            modes: Some(modes),
            light: self.write_light(&mut bits, (x, y), &blocks, filled, false),
            color: self.write_color(&mut bits, (x, y), colors),
        };
        Way {
            bits,
            pixels: (pixels, colors.pixels),
            known,
        }
    }

    /// The direction that a small block most likely has, by those at its left and above.
    fn usual_mode(&self, x: usize, y: usize, own: &[u8; 16], bx: usize, by: usize) -> u8 {
        // A block that is not in parts counts as one of averages.
        let of = |known: Option<&Known>, i: usize| known.map(|k| k.modes.map_or(2, |m| m[i]));
        let left = if bx > 0 {
            Some(own[4 * by + bx - 1])
        } else {
            of(self.beside(x, y, -1, 0), 4 * by + 3)
        };
        let above = if by > 0 {
            Some(own[4 * (by - 1) + bx])
        } else {
            of(self.beside(x, y, 0, -1), 12 + bx)
        };
        left.zip(above).map_or(2, |(a, b)| a.min(b))
    }
}

/// The number by which it is written which quarters have something in them.
fn place(table: usize, filled: u32) -> u32 {
    let at = FILLED[table].iter().position(|f| u32::from(*f) == filled);
    at.unwrap_or(0) as u32
}

fn average(left: Option<u8>, above: Option<u8>) -> Context {
    Context::Beside(match (left, above) {
        (Some(a), Some(b)) => (a + b).div_ceil(2),
        (one, other) => one.or(other).unwrap_or(0),
    })
}

/// What is known around a block of a plane.
fn around<const N: usize>(plane: &[u8], stride: usize, x: usize, y: usize) -> Around<N> {
    Around {
        above: (y > 0).then(|| std::array::from_fn(|i| plane[(y - 1) * stride + x + i])),
        left: (x > 0).then(|| std::array::from_fn(|i| plane[(y + i) * stride + x - 1])),
        corner: if x > 0 && y > 0 {
            plane[(y - 1) * stride + x - 1]
        } else {
            0
        },
    }
}
