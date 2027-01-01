//! Blocks of 4 by 4 as frequencies, and how exactly these are kept (ITU-T H.264, 8.5).

/// The order of frequencies, from the lowest to the highest.
pub const ZIGZAG: [usize; 16] = [0, 1, 4, 8, 5, 2, 3, 6, 9, 12, 13, 10, 7, 11, 14, 15];

/// By how much each frequency is multiplied, for the six steps in which the quantiser doubles: first those at even places,
/// then those at odd ones, then the others.
const SCALE: [[i64; 3]; 6] = [
    [13107, 5243, 8066],
    [11916, 4660, 7490],
    [10082, 4194, 6554],
    [9362, 3647, 5825],
    [8192, 3355, 5243],
    [7282, 2893, 4559],
];
const BACK: [[i32; 3]; 6] = [
    [10, 16, 13],
    [11, 18, 14],
    [13, 20, 16],
    [14, 23, 18],
    [16, 25, 20],
    [18, 29, 23],
];

fn kind(i: usize) -> usize {
    match (i % 2, i / 4 % 2) {
        (0, 0) => 0,
        (1, 1) => 1,
        _ => 2,
    }
}

/// How exactly numbers are kept: a quantiser from 0 to 51, and how readily a number is rounded up.
#[derive(Clone, Copy)]
pub struct Quantiser {
    qp: u8,
    /// A share of a step: 1 / `down`.
    down: i64,
}

impl Quantiser {
    /// For what is guessed from its neighbours.
    pub fn intra(qp: u8) -> Self {
        Self { qp, down: 3 }
    }

    /// For what is guessed from the picture before, where small differences are more often noise.
    pub fn inter(qp: u8) -> Self {
        Self { qp, down: 6 }
    }

    fn step(self) -> (usize, u32) {
        ((self.qp % 6).into(), (self.qp / 6).into())
    }

    fn keep(self, v: i32, scale: i64, shift: u32) -> i32 {
        let size = (i64::from(v.abs()) * scale + (1 << shift) / self.down) >> shift;
        (size as i32).min(super::cavlc::MOST) * v.signum()
    }

    pub fn quantise(self, block: &mut [i32; 16]) {
        let (row, doubled) = self.step();
        for (i, v) in block.iter_mut().enumerate() {
            *v = self.keep(*v, SCALE[row][kind(i)], 15 + doubled);
        }
    }

    pub fn back(self, block: &mut [i32; 16]) {
        let (row, doubled) = self.step();
        for (i, v) in block.iter_mut().enumerate() {
            *v = (*v * BACK[row][kind(i)]) << doubled;
        }
    }

    /// The same for the averages of 16 blocks, or of 4 blocks of colour, after [`hadamard`] or [`small_hadamard`].
    pub fn quantise_averages(self, averages: &mut [i32]) {
        let (row, doubled) = self.step();
        for v in averages {
            *v = self.keep(*v, SCALE[row][0], 16 + doubled);
        }
    }

    pub fn back_averages(self, averages: &mut [i32; 16]) {
        let (row, doubled) = self.step();
        for v in averages {
            let scaled = *v * 16 * BACK[row][0];
            *v = if doubled >= 6 {
                scaled << (doubled - 6)
            } else {
                (scaled + (1 << (5 - doubled))) >> (6 - doubled)
            };
        }
    }

    pub fn back_color_averages(self, averages: &mut [i32; 4]) {
        let (row, doubled) = self.step();
        for v in averages {
            *v = ((*v * 16 * BACK[row][0]) << doubled) >> 5;
        }
    }
}

/// Runs a step over the rows and then over the columns.
fn both_ways(block: &mut [i32; 16], step: impl Fn([i32; 4]) -> [i32; 4]) {
    for r in 0..4 {
        let row = step(std::array::from_fn(|i| block[4 * r + i]));
        (0..4).for_each(|i| block[4 * r + i] = row[i]);
    }
    for c in 0..4 {
        let column = step(std::array::from_fn(|i| block[4 * i + c]));
        (0..4).for_each(|i| block[4 * i + c] = column[i]);
    }
}

pub fn forward(block: &mut [i32; 16]) {
    both_ways(block, |[a, b, c, d]| {
        let (s0, s1, d0, d1) = (a + d, b + c, a - d, b - c);
        [s0 + s1, 2 * d0 + d1, s0 - s1, d0 - 2 * d1]
    });
}

pub fn inverse(block: &mut [i32; 16]) {
    both_ways(block, |[a, b, c, d]| {
        let (e, f) = (a + c, a - c);
        let (g, h) = ((b >> 1) - d, b + (d >> 1));
        [e + h, f + g, f - g, e - h]
    });
    block.iter_mut().for_each(|v| *v = (*v + 32) >> 6);
}

/// Sums and differences of the averages of 16 blocks. It undoes itself but for a factor.
pub fn hadamard(block: &mut [i32; 16]) {
    both_ways(block, |[a, b, c, d]| {
        let (s0, s1, d0, d1) = (a + d, b + c, a - d, b - c);
        [s0 + s1, d0 + d1, s0 - s1, d0 - d1]
    });
}

pub fn small_hadamard([a, b, c, d]: [i32; 4]) -> [i32; 4] {
    [a + b + c + d, a - b + c - d, a + b - c - d, a - b - c + d]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_kept_exactly_comes_back() {
        let pixels: [i32; 16] = std::array::from_fn(|i| ((i * 37) % 200) as i32 - 90);
        for (qp, most) in [(0, 1), (10, 2), (18, 5), (30, 20)] {
            let q = Quantiser::intra(qp);
            let mut block = pixels;
            forward(&mut block);
            q.quantise(&mut block);
            q.back(&mut block);
            inverse(&mut block);
            let worst = pixels.iter().zip(block).map(|(a, b)| (a - b).abs()).max();
            assert!(worst.unwrap() <= most, "{qp}: {worst:?}");
        }
    }

    #[test]
    fn averages_come_back() {
        // 16 blocks of one colour each: all that there is are the averages.
        let levels: [i32; 16] = std::array::from_fn(|i| 10 * i as i32 - 70);
        for qp in [0, 18, 36, 40] {
            let q = Quantiser::intra(qp);
            let mut averages = levels.map(|v| 16 * v);
            hadamard(&mut averages);
            averages.iter_mut().for_each(|v| *v = (*v + 1) >> 1);
            q.quantise_averages(&mut averages);
            hadamard(&mut averages);
            q.back_averages(&mut averages);
            for (level, average) in levels.iter().zip(averages) {
                let mut block = [0; 16];
                block[0] = average;
                inverse(&mut block);
                let most = if qp > 30 { 20 } else { 2 };
                assert!(
                    (block[5] - level).abs() <= most,
                    "{qp}: {level} {}",
                    block[5]
                );
            }
        }
    }
}
