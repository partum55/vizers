//! Light from one side on a field of heights, and on the colours of a picture of it.

use crate::color::Color;
use crate::error::{Error, Result};
use crate::layout::Light;
use crate::matrix::Matrix;

/// A lamp far away, like the sun on a map.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LightSource {
    /// Where it stands: degrees from the north, with the clock.
    pub azimuth: f64,
    /// Degrees above the ground.
    pub altitude: f64,
}

impl Default for LightSource {
    /// From the left upper corner, as on maps.
    fn default() -> Self {
        Self {
            azimuth: 315.0,
            altitude: 45.0,
        }
    }
}

/// How light and colours become one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LightBlend {
    /// Light and dark places go towards these values and saturations.
    Hsv {
        values: (f64, f64),
        saturations: (f64, f64),
    },
    Soft,
    /// Dark colours are made darker and light ones lighter.
    Overlay,
}

/// Changes along rows or columns, `step` apart: half of what lies on both sides, and at the ends of one side.
fn slopes(n: usize, step: f64, at: impl Fn(usize) -> f64) -> impl Fn(usize) -> f64 {
    move |i| {
        let (from, to) = (i.saturating_sub(1), (i + 1).min(n - 1));
        (at(to) - at(from)) / ((to - from) as f64 * step)
    }
}

impl LightSource {
    /// The way to the lamp: east, north and up.
    pub fn direction(&self) -> [f64; 3] {
        let (sa, ca) = (90.0 - self.azimuth).to_radians().sin_cos();
        let (se, ce) = self.altitude.to_radians().sin_cos();
        [ca * ce, sa * ce, se]
    }

    /// It in a chart in space.
    pub fn light(&self) -> Light {
        Light::From {
            azimuth: 90.0 - self.azimuth,
            elevation: self.altitude,
        }
    }

    /// How light surfaces are that face this way, from 0 to 1 between the darkest and the lightest of them. `contrast` beyond
    /// 1 makes more of both.
    pub fn shade(&self, normals: &[[f64; 3]], contrast: f64) -> Vec<f64> {
        let lamp = self.direction();
        let all: Vec<f64> = normals
            .iter()
            .map(|n| n[0] * lamp[0] + n[1] * lamp[1] + n[2] * lamp[2])
            .collect();
        let least = all.iter().copied().fold(f64::INFINITY, f64::min);
        let most = all.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let scaled = all.into_iter().map(|v| {
            let v = v * contrast;
            // What is even all over keeps its own light.
            if most - least > 1e-6 {
                (v - least) / (most - least)
            } else {
                v
            }
        });
        scaled.map(|v| v.clamp(0.0, 1.0)).collect()
    }

    /// The light on heights, whose first row is in the north. `dx` and `dy` are how far columns and rows are apart, in the
    /// units of the heights, which count `exaggeration` times.
    pub fn hillshade(
        &self,
        heights: &Matrix,
        exaggeration: f64,
        (dx, dy): (f64, f64),
        contrast: f64,
    ) -> Result<Vec<f64>> {
        let (rows, cols) = (heights.rows, heights.cols);
        if rows < 2 || cols < 2 {
            return Err(Error::value(
                "light needs heights in at least two rows and two columns",
            ));
        }
        let at = |row: usize, col: usize| exaggeration * heights.values[row * cols + col];
        let normal = |i: usize| {
            let (row, col) = (i / cols, i % cols);
            let east = slopes(cols, dx, |c| at(row, c))(col);
            let north = slopes(rows, -dy, |r| at(r, col))(row);
            let size = (east * east + north * north + 1.0).sqrt();
            [-east / size, -north / size, 1.0 / size]
        };
        let normals: Vec<[f64; 3]> = (0..rows * cols).map(normal).collect();
        Ok(self.shade(&normals, contrast))
    }
}

impl LightBlend {
    /// Red, green and blue from 0 to 1 with this much light on them.
    pub fn apply(self, rgb: [f64; 3], light: f64) -> [f64; 3] {
        match self {
            Self::Soft => rgb.map(|c| 2.0 * light * c + (1.0 - 2.0 * light) * c * c),
            Self::Overlay => rgb.map(|c| {
                if c <= 0.5 {
                    2.0 * light * c
                } else {
                    1.0 - 2.0 * (1.0 - light) * (1.0 - c)
                }
            }),
            Self::Hsv {
                values,
                saturations,
            } => {
                let light = 2.0 * light - 1.0;
                let [h, s, v] = Color::rgb_to_hsv(rgb);
                let toward = |own: f64, (dark, bright): (f64, f64)| {
                    let end = if light > 0.0 { bright } else { dark };
                    (1.0 - light.abs()) * own + light.abs() * end
                };
                // A grey has no hue to saturate.
                let s = if s.abs() > 1e-10 {
                    toward(s, saturations)
                } else {
                    s
                };
                let v = toward(v, values);
                Color::hsv_to_rgb([h, s.clamp(0.0, 1.0), v.clamp(0.0, 1.0)])
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slopes_towards_the_lamp_are_light() {
        // A roof along the rows: the west side is lit from the west.
        let roof = Matrix::from([[0.0, 1.0, 2.0, 1.0, 0.0]; 3]);
        let west = LightSource {
            azimuth: 270.0,
            altitude: 45.0,
        };
        let light = west.hillshade(&roof, 1.0, (1.0, 1.0), 1.0).unwrap();
        assert!((light[0] - 1.0).abs() < 1e-12 && light[4].abs() < 1e-12);
        let flat = Matrix::from([[1.0; 3]; 3]);
        let light = west.hillshade(&flat, 1.0, (1.0, 1.0), 1.0).unwrap();
        assert!((light[4] - 0.5f64.sqrt()).abs() < 1e-12);
        assert!(
            west.hillshade(&Matrix::from([[1.0, 2.0]]), 1.0, (1.0, 1.0), 1.0)
                .is_err()
        );
    }

    #[test]
    fn half_the_light_changes_nothing() {
        let color = [0.2, 0.5, 0.9];
        let hsv = LightBlend::Hsv {
            values: (0.0, 1.0),
            saturations: (1.0, 0.0),
        };
        for blend in [LightBlend::Soft, LightBlend::Overlay, hsv] {
            let same = blend.apply(color, 0.5);
            assert!(same.iter().zip(color).all(|(a, b)| (a - b).abs() < 1e-12));
            assert!(blend.apply(color, 0.9)[0] > 0.2 && blend.apply(color, 0.1)[2] < 0.9);
        }
    }
}
