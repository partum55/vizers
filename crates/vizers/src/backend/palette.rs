//! Picks the colours of a GIF, which can hold at most 256.
//!
//! General-purpose quantisers nudge every colour a little. On a chart that is visible: the bar is
//! no longer the blue that was asked for, and it differs from the same bar on the next slide. So
//! the colours that cover most of the picture are kept exactly, and only the rest, the blends
//! along smooth edges and gradients, are merged. A chart with few enough colours loses nothing.

use std::collections::HashMap;

/// An opaque colour.
pub type Rgb = [u8; 3];

/// How many pixels have each colour.
pub type Histogram = HashMap<Rgb, u64>;

/// At most this many colours are kept exactly when some have to be merged.
const EXACT: usize = 64;

#[derive(Debug, Clone)]
pub struct Palette {
    pub colors: Vec<Rgb>,
    index: HashMap<Rgb, u8>,
}

impl Palette {
    /// Builds a palette of at most `limit` colours for the given histogram.
    ///
    /// # Panics
    /// If `limit` is 0 or more than 256.
    #[must_use]
    pub fn new(histogram: &Histogram, limit: usize) -> Self {
        assert!(
            (1..=256).contains(&limit),
            "a palette holds 1 to 256 colours"
        );
        let mut all: Vec<(Rgb, u64)> = histogram.iter().map(|(&c, &n)| (c, n)).collect();
        // Ties are broken by colour, so the same chart always gives the same file.
        all.sort_unstable_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));

        let colors = if all.len() <= limit {
            all.iter().map(|p| p.0).collect()
        } else {
            let keep = EXACT.min(limit / 2);
            let mut colors: Vec<Rgb> = all[..keep].iter().map(|p| p.0).collect();
            colors.extend(median_cut(&all[keep..], limit - keep));
            colors.sort_unstable();
            colors.dedup();
            colors
        };
        let index = all.iter().map(|&(c, _)| (c, nearest(&colors, c))).collect();
        Self { colors, index }
    }

    /// Index of the palette colour that stands for `c`.
    #[must_use]
    pub fn index_of(&self, c: Rgb) -> u8 {
        self.index
            .get(&c)
            .copied()
            .unwrap_or_else(|| nearest(&self.colors, c))
    }
}

fn distance(a: Rgb, b: Rgb) -> u32 {
    // Weights follow the eye's sensitivity: green most, blue least.
    let d = |i: usize| (i32::from(a[i]) - i32::from(b[i])).unsigned_abs().pow(2);
    2 * d(0) + 4 * d(1) + d(2)
}

fn nearest(colors: &[Rgb], c: Rgb) -> u8 {
    let best = (0..colors.len()).min_by_key(|&i| distance(colors[i], c));
    best.unwrap_or(0) as u8
}

/// Splits the colours into `n` groups of similar colours and returns the mean of each.
fn median_cut(pixels: &[(Rgb, u64)], n: usize) -> Vec<Rgb> {
    // Rare colours still matter along edges, so a colour counts by the root of its area.
    let weight = |n: u64| (n as f64).sqrt();
    let spread = |b: &[(Rgb, u64)]| {
        let total: f64 = b.iter().map(|p| weight(p.1)).sum();
        (0..3)
            .map(|ch| {
                let mean = b
                    .iter()
                    .map(|p| f64::from(p.0[ch]) * weight(p.1))
                    .sum::<f64>()
                    / total;
                let var: f64 = b
                    .iter()
                    .map(|p| (f64::from(p.0[ch]) - mean).powi(2) * weight(p.1))
                    .sum();
                (ch, var * [2.0, 4.0, 1.0][ch])
            })
            .fold((0, 0.0), |a, b| if b.1 > a.1 { b } else { a })
    };

    let first = pixels.to_vec();
    let s = spread(&first);
    let mut boxes = vec![(first, s)];
    while boxes.len() < n {
        let widest = (0..boxes.len()).max_by(|&a, &b| boxes[a].1.1.total_cmp(&boxes[b].1.1));
        let Some(i) = widest.filter(|&i| boxes[i].1.1 > 0.0) else {
            break;
        };
        let (mut group, (ch, _)) = boxes.swap_remove(i);
        group.sort_unstable_by_key(|p| (p.0[ch], p.0));
        let total: f64 = group.iter().map(|p| weight(p.1)).sum();
        let mean = group
            .iter()
            .map(|p| f64::from(p.0[ch]) * weight(p.1))
            .sum::<f64>()
            / total;
        let at = group
            .partition_point(|p| f64::from(p.0[ch]) <= mean)
            .clamp(1, group.len() - 1);
        let right = group.split_off(at);
        let (sl, sr) = (spread(&group), spread(&right));
        boxes.push((group, sl));
        boxes.push((right, sr));
    }
    boxes
        .iter()
        .map(|(b, _)| {
            let total: f64 = b.iter().map(|p| weight(p.1)).sum();
            std::array::from_fn(|ch| {
                (b.iter()
                    .map(|p| f64::from(p.0[ch]) * weight(p.1))
                    .sum::<f64>()
                    / total)
                    .round() as u8
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn few_colours_are_kept_exactly() {
        let h: Histogram = (0..=254u8)
            .map(|i| ([i, 255 - i, i / 2], u64::from(i) + 1))
            .collect();
        let p = Palette::new(&h, 255);
        for &c in h.keys() {
            assert_eq!(p.colors[p.index_of(c) as usize], c);
        }
    }

    #[test]
    fn large_areas_stay_exact_when_the_rest_is_merged() {
        let blue = [0x2a, 0x78, 0xd6];
        let mut h: Histogram = HashMap::new();
        for r in 0..32u8 {
            for g in 0..32u8 {
                h.insert([r * 8, g * 8, 90], 3);
            }
        }
        h.insert(blue, 50_000);
        let p = Palette::new(&h, 255);
        assert!(p.colors.len() <= 255);
        assert_eq!(p.colors[p.index_of(blue) as usize], blue);
        let worst = h
            .keys()
            .map(|&c| distance(c, p.colors[p.index_of(c) as usize]))
            .max();
        assert!(worst.unwrap() < 7 * 16 * 16, "worst {worst:?}");
    }

    #[test]
    fn same_picture_gives_the_same_palette() {
        let h: Histogram = (0..2000u32)
            .map(|i| {
                (
                    [(i % 251) as u8, (i % 241) as u8, (i % 239) as u8],
                    1 + u64::from(i % 7),
                )
            })
            .collect();
        let again: Histogram = h.iter().map(|(k, v)| (*k, *v)).collect();
        assert_eq!(
            Palette::new(&h, 200).colors,
            Palette::new(&again, 200).colors
        );
    }
}
