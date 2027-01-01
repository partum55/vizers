//! The part of a frame that differs from the frame before it.
//!
//! Most of a chart (axes, labels, grid) stands still, so storing only what changed makes the file
//! smaller, and it guarantees that the still part is bit-for-bit the same in every frame.

/// A rectangle in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Area {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

impl Area {
    /// The smallest rectangle that holds both.
    #[must_use]
    pub fn union(self, o: Self) -> Self {
        let (x, y) = (self.x.min(o.x), self.y.min(o.y));
        let right = (self.x + self.w).max(o.x + o.w);
        let bottom = (self.y + self.h).max(o.y + o.h);
        Self {
            x,
            y,
            w: right - x,
            h: bottom - y,
        }
    }
}

/// Bounding box of the pixels for which `differs(a, b)` holds, or `None` if there are none.
pub fn bounds<T: Copy>(
    a: &[T],
    b: &[T],
    width: u32,
    differs: impl Fn(T, T) -> bool,
) -> Option<Area> {
    debug_assert_eq!(a.len(), b.len());
    let w = width as usize;
    let mut found: Option<(usize, usize, usize, usize)> = None;
    for (y, (ra, rb)) in a.chunks_exact(w).zip(b.chunks_exact(w)).enumerate() {
        let hit = |x: usize| differs(ra[x], rb[x]);
        let Some(first) = (0..w).find(|&x| hit(x)) else {
            continue;
        };
        let last = (first..w).rev().find(|&x| hit(x)).unwrap_or(first);
        found = Some(match found {
            None => (first, last, y, y),
            Some((l, r, t, _)) => (l.min(first), r.max(last), t, y),
        });
    }
    found.map(|(l, r, t, b)| Area {
        x: l as u32,
        y: t as u32,
        w: (r - l + 1) as u32,
        h: (b - t + 1) as u32,
    })
}

/// Copies `rect` out of a `width`-wide image.
#[must_use]
pub fn crop<T: Copy>(image: &[T], width: u32, rect: Area) -> Vec<T> {
    let mut out = Vec::with_capacity(rect.w as usize * rect.h as usize);
    for y in rect.y..rect.y + rect.h {
        let start = (y * width + rect.x) as usize;
        out.extend_from_slice(&image[start..start + rect.w as usize]);
    }
    out
}

/// Writes `patch` into a `width`-wide image at `rect`.
pub fn paste<T: Copy>(image: &mut [T], width: u32, rect: Area, patch: &[T]) {
    for (row, y) in patch.chunks_exact(rect.w as usize).zip(rect.y..) {
        let start = (y * width + rect.x) as usize;
        image[start..start + rect.w as usize].copy_from_slice(row);
    }
}

/// Pixels that wait for the end of the film. Charts are mostly even areas, so runs of one colour take a fraction of the room.
#[derive(Debug)]
pub enum Packed<T> {
    Runs(Vec<(T, u32)>),
    Plain(Vec<T>),
}

impl<T: Copy + PartialEq> Packed<T> {
    pub fn new(pixels: Vec<T>) -> Self {
        let mut runs: Vec<(T, u32)> = Vec::new();
        for &p in &pixels {
            match runs.last_mut() {
                Some((color, n)) if *color == p => *n += 1,
                _ => runs.push((p, 1)),
            }
            if runs.len() > pixels.len() / 3 + 1 {
                // Noise would take more room this way, not less.
                return Self::Plain(pixels);
            }
        }
        runs.shrink_to_fit();
        Self::Runs(runs)
    }

    pub fn iter(&self) -> impl Iterator<Item = T> {
        let (runs, plain) = match self {
            Self::Runs(runs) => (&runs[..], &[][..]),
            Self::Plain(pixels) => (&[][..], &pixels[..]),
        };
        runs.iter()
            .flat_map(|&(p, n)| std::iter::repeat_n(p, n as usize))
            .chain(plain.iter().copied())
    }
}

/// Turns times in seconds into whole ticks without the rounding error adding up.
#[derive(Debug, Clone, Copy)]
pub struct Ticks {
    per_second: f64,
    clock: f64,
    done: u64,
}

impl Ticks {
    #[must_use]
    pub fn new(per_second: f64) -> Self {
        Self {
            per_second,
            clock: 0.0,
            done: 0,
        }
    }

    /// Ticks for the next `seconds`, at least `min`.
    pub fn step(&mut self, seconds: f64, min: u64) -> u64 {
        self.clock += seconds;
        let end = (self.clock * self.per_second).round() as u64;
        let ticks = end.saturating_sub(self.done).max(min);
        self.done += ticks;
        ticks
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounds_crop_and_paste_agree() {
        let a = vec![0u8; 20];
        let mut b = a.clone();
        b[6] = 1; // (1, 1)
        b[13] = 2; // (3, 2)
        let r = bounds(&a, &b, 5, |p, q| p != q).unwrap();
        assert_eq!(
            r,
            Area {
                x: 1,
                y: 1,
                w: 3,
                h: 2
            }
        );
        let patch = crop(&b, 5, r);
        let mut c = a.clone();
        paste(&mut c, 5, r, &patch);
        assert_eq!(c, b);
        assert_eq!(bounds(&a, &a, 5, |p, q| p != q), None);
    }

    #[test]
    fn packed_pixels_come_back() {
        let even = [vec![7u8; 90], vec![8; 5]].concat();
        let noise: Vec<u8> = (0..90u8).collect();
        assert!(matches!(Packed::new(even.clone()), Packed::Runs(r) if r.len() == 2));
        assert!(matches!(Packed::new(noise.clone()), Packed::Plain(_)));
        for pixels in [even, noise, vec![]] {
            assert_eq!(
                Packed::new(pixels.clone()).iter().collect::<Vec<_>>(),
                pixels
            );
        }
    }

    #[test]
    fn rounding_does_not_add_up() {
        // 30 fps in a GIF is 3.33 hundredths a frame.
        let mut t = Ticks::new(100.0);
        let steps: Vec<u64> = (0..300).map(|_| t.step(1.0 / 30.0, 1)).collect();
        assert_eq!(steps.iter().sum::<u64>(), 1000);
        assert!(steps.iter().all(|&s| s == 3 || s == 4));
    }
}
