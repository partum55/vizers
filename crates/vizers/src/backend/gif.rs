//! Animated GIF: the one animated picture every presentation program documents as playing.
//!
//! GIF has no partial transparency: a pixel is either see-through or solid. Smooth edges are
//! therefore blended with a matte, the colour of the slide the chart is meant for, while the empty
//! background stays see-through.

use super::delta::{Area, Packed, Ticks, bounds, crop, paste};
use super::film::Film;
use super::palette::{Histogram, Palette, Rgb};
use super::raster::Image;
use gif::{DisposalMethod, Encoder, Frame, Repeat};
use rayon::prelude::*;

use crate::error::{Error, Result};

/// Fainter pixels than this (of 255) are dropped rather than blended with the matte.
const FAINT: u8 = 16;
/// Index of the see-through colour; the palette proper starts at 1.
const CLEAR: u8 = 0;

/// `None` is see-through.
type Pixel = Option<Rgb>;

struct Patch {
    rect: Area,
    pixels: Packed<Pixel>,
    seconds: f64,
}

/// Collects frames and writes them as one GIF.
pub struct GifWriter {
    width: u16,
    height: u16,
    matte: Rgb,
    repeat: bool,
    last: Vec<Pixel>,
    patches: Vec<Patch>,
    histogram: Histogram,
}

impl GifWriter {
    /// Smooth edges are blended with `matte`. It plays for ever, or once.
    pub fn new(width: u32, height: u32, matte: Rgb, repeat: bool) -> Result<Self> {
        let side = |v: u32| {
            u16::try_from(v)
                .ok()
                .filter(|&v| v > 0)
                .ok_or_else(|| Error::value("a GIF is 1 to 65535 pixels wide and high"))
        };
        Ok(Self {
            width: side(width)?,
            height: side(height)?,
            matte,
            repeat,
            last: Vec::new(),
            patches: Vec::new(),
            histogram: Histogram::new(),
        })
    }
}

impl Film for GifWriter {
    fn push(&mut self, image: &Image, seconds: f64) -> Result<()> {
        let (w, h) = (u32::from(self.width), u32::from(self.height));
        if (image.width, image.height) != (w, h) {
            return Err(Error::value("the frames differ in size"));
        }
        let frame: Vec<Pixel> = image
            .pixels
            .as_chunks::<4>()
            .0
            .iter()
            .map(|&p| on_matte(p, self.matte))
            .collect();

        let rect = if self.last.is_empty() {
            Some(Area { x: 0, y: 0, w, h })
        } else {
            bounds(&self.last, &frame, w, |a, b| a != b)
        };
        let Some(rect) = rect else {
            // Nothing moved: the frame before simply stays longer.
            if let Some(p) = self.patches.last_mut() {
                p.seconds += seconds;
            }
            return Ok(());
        };
        let pixels = crop(&frame, w, rect);
        for &c in pixels.iter().flatten() {
            *self.histogram.entry(c).or_default() += 1;
        }
        self.patches.push(Patch {
            rect,
            pixels: Packed::new(pixels),
            seconds,
        });
        self.last = frame;
        Ok(())
    }

    fn finish(self: Box<Self>) -> Result<Vec<u8>> {
        if self.patches.is_empty() {
            return Err(Error::value("there are no frames"));
        }
        let palette = Palette::new(&self.histogram, 255);
        let mut frames = self.index_frames(&palette);
        frames.par_iter_mut().for_each(Frame::make_lzw_pre_encoded);

        let mut table = vec![self.matte[0], self.matte[1], self.matte[2]];
        table.extend(palette.colors.iter().flatten());
        let fail = |e: gif::EncodingError| Error::value(e.to_string());
        let mut gif = Encoder::new(Vec::new(), self.width, self.height, &table).map_err(fail)?;
        if self.repeat {
            gif.set_repeat(Repeat::Infinite).map_err(fail)?; // without this it plays once
        }
        for f in &frames {
            gif.write_lzw_pre_encoded_frame(f).map_err(fail)?;
        }
        gif.into_inner().map_err(fail)
    }
}

impl GifWriter {
    /// Works out what each frame has to draw on top of what a player has on screen by then.
    fn index_frames(&self, palette: &Palette) -> Vec<Frame<'static>> {
        let w = u32::from(self.width);
        let index = |p: Pixel| p.map_or(CLEAR, |c| palette.index_of(c) + 1);
        let size = w as usize * usize::from(self.height);
        let mut target = vec![CLEAR; size]; // what this frame has to look like
        let mut screen = vec![CLEAR; size]; // what the player shows before it
        let mut ticks = Ticks::new(100.0);
        let mut out = Vec::with_capacity(self.patches.len());

        for (i, patch) in self.patches.iter().enumerate() {
            let pixels: Vec<u8> = patch.pixels.iter().map(index).collect();
            paste(&mut target, w, patch.rect, &pixels);

            // A frame can only add solid pixels. If the next one needs some gone, this frame has
            // to cover them and ask the player to wipe its area afterwards.
            let wiped = self.patches.get(i + 1).and_then(|next| {
                let after: Vec<u8> = next.pixels.iter().map(|p| u8::from(p.is_some())).collect();
                let now = crop(&target, w, next.rect);
                bounds(&now, &after, next.rect.w, |now, after| {
                    now != CLEAR && after == 0
                })
                .map(|r| Area {
                    x: r.x + next.rect.x,
                    y: r.y + next.rect.y,
                    ..r
                })
            });
            let drawn = bounds(&screen, &target, w, |a, b| a != b);
            let rect = match (drawn, wiped) {
                (Some(a), Some(b)) => a.union(b),
                (Some(r), None) | (None, Some(r)) => r,
                // Two colours merged into one: nothing to draw, but the time still counts.
                (None, None) => Area {
                    x: 0,
                    y: 0,
                    w: 1,
                    h: 1,
                },
            };
            let (now, before) = (crop(&target, w, rect), crop(&screen, w, rect));
            let buffer: Vec<u8> = now
                .iter()
                .zip(&before)
                .map(|(&n, &b)| if n == b { CLEAR } else { n })
                .collect();

            screen.copy_from_slice(&target);
            if wiped.is_some() {
                paste(&mut screen, w, rect, &vec![CLEAR; buffer.len()]);
            }
            out.push(Frame {
                // Players slow frames shorter than 2 hundredths down to 10.
                delay: u16::try_from(ticks.step(patch.seconds, 2)).unwrap_or(u16::MAX),
                dispose: if wiped.is_some() {
                    DisposalMethod::Background
                } else {
                    DisposalMethod::Keep
                },
                transparent: Some(CLEAR),
                left: rect.x as u16,
                top: rect.y as u16,
                width: rect.w as u16,
                height: rect.h as u16,
                buffer: buffer.into(),
                ..Frame::default()
            });
        }
        out
    }
}

fn on_matte([r, g, b, a]: [u8; 4], matte: Rgb) -> Pixel {
    let mix = |c: u8, m: u8| {
        let a = u32::from(a);
        ((u32::from(c) * a + u32::from(m) * (255 - a) + 127) / 255) as u8
    };
    (a >= FAINT).then(|| [mix(r, matte[0]), mix(g, matte[1]), mix(b, matte[2])])
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Plays a GIF the way a viewer does and returns each full picture with its delay.
    pub(crate) fn play(bytes: &[u8]) -> Vec<(Vec<Pixel>, u16)> {
        let mut options = gif::DecodeOptions::new();
        options.set_color_output(gif::ColorOutput::Indexed);
        let mut d = options.read_info(bytes).unwrap();
        let (w, h) = (u32::from(d.width()), usize::from(d.height()));
        let table = d.global_palette().unwrap().to_vec();
        let mut screen: Vec<Pixel> = vec![None; w as usize * h];
        let mut shown = Vec::new();
        while let Some(f) = d.read_next_frame().unwrap() {
            let rect = Area {
                x: f.left.into(),
                y: f.top.into(),
                w: f.width.into(),
                h: f.height.into(),
            };
            let mut area = crop(&screen, w, rect);
            for (p, &i) in area.iter_mut().zip(f.buffer.iter()) {
                if Some(i) != f.transparent {
                    let i = usize::from(i) * 3;
                    *p = Some([table[i], table[i + 1], table[i + 2]]);
                }
            }
            paste(&mut screen, w, rect, &area);
            shown.push((screen.clone(), f.delay));
            if f.dispose == DisposalMethod::Background {
                paste(&mut screen, w, rect, &vec![None; area.len()]);
            }
        }
        shown
    }

    fn encode(w: u32, h: u32, frames: &[Vec<u8>], seconds: f64) -> Vec<u8> {
        let mut g = Box::new(GifWriter::new(w, h, [255; 3], true).unwrap());
        for f in frames {
            let image = Image {
                width: w,
                height: h,
                pixels: f.clone(),
            };
            g.push(&image, seconds).unwrap();
        }
        g.finish().unwrap()
    }

    #[test]
    fn a_moving_square_leaves_no_trail_on_a_clear_background() {
        let frames: Vec<Vec<u8>> = (0..6)
            .map(|i| {
                let mut f = vec![0u8; 16 * 8 * 4];
                for y in 2..5 {
                    for x in i * 2..i * 2 + 4 {
                        f[(y * 16 + x) * 4..][..4].copy_from_slice(&[200, 30, i as u8, 255]);
                    }
                }
                f[..4].copy_from_slice(&[9, 9, 9, 255]); // stands still
                f
            })
            .collect();
        let shown = play(&encode(16, 8, &frames, 0.04));
        assert_eq!(shown.len(), 6);
        for (f, (s, delay)) in frames.iter().zip(&shown) {
            let want: Vec<Pixel> = f
                .as_chunks::<4>()
                .0
                .iter()
                .map(|p| (p[3] > 0).then(|| [p[0], p[1], p[2]]))
                .collect();
            assert_eq!(*s, want);
            assert_eq!(*delay, 4);
        }
    }

    #[test]
    fn random_frames_play_back_exactly() {
        let mut seed = 7u32;
        let mut next = || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            seed >> 24
        };
        let frames: Vec<Vec<u8>> = (0..40)
            .map(|_| {
                (0..12 * 9)
                    .flat_map(|_| match next() % 4 {
                        0 | 1 => [0; 4],
                        c => [(c * 40) as u8, 10, (next() % 3) as u8, 255],
                    })
                    .collect()
            })
            .collect();
        let shown = play(&encode(12, 9, &frames, 0.05));
        assert_eq!(shown.len(), frames.len());
        for (f, (s, _)) in frames.iter().zip(&shown) {
            let want: Vec<Pixel> = f
                .as_chunks::<4>()
                .0
                .iter()
                .map(|p| (p[3] > 0).then(|| [p[0], p[1], p[2]]))
                .collect();
            assert_eq!(*s, want);
        }
    }

    #[test]
    fn a_pause_is_one_long_frame() {
        let a = vec![255u8; 4 * 4 * 4];
        let mut b = a.clone();
        b[0] = 0;
        let shown = play(&encode(4, 4, &[a.clone(), a.clone(), a, b], 0.1));
        assert_eq!(shown.iter().map(|s| s.1).collect::<Vec<_>>(), [30, 10]);
    }

    #[test]
    fn edges_blend_with_the_matte() {
        assert_eq!(on_matte([0, 0, 0, 128], [255; 3]), Some([127; 3]));
        assert_eq!(on_matte([0, 0, 0, 255], [255; 3]), Some([0; 3]));
        assert_eq!(on_matte([90, 0, 0, 3], [255; 3]), None);
    }
}
