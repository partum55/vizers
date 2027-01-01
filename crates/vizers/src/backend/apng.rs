//! Animated PNG: every colour and smooth transparency, for web pages and programs that play it.
//!
//! PowerPoint shows an animated PNG as a still picture, so this is not the default.

use super::delta::{Area, Packed, Ticks, bounds, crop};
use super::film::Film;
use super::raster::Image;
use super::raster::pixel_size;
use png::{BitDepth, BlendOp, ColorType, Compression, DisposeOp, Encoder};

use crate::error::{Error, Result};

/// Ticks per second for frame times; divides evenly by the usual frame rates.
const TICKS: u32 = 6000;

type Pixel = [u8; 4];

/// Collects frames and writes them as one animated PNG.
pub struct ApngWriter {
    width: u32,
    height: u32,
    dpi: f64,
    repeat: bool,
    last: Vec<Pixel>,
    patches: Vec<(Area, Packed<Pixel>, f64)>,
}

impl ApngWriter {
    /// It plays for ever, or once.
    #[must_use]
    pub fn new(width: u32, height: u32, dpi: f64, repeat: bool) -> Self {
        Self {
            width,
            height,
            dpi,
            repeat,
            last: Vec::new(),
            patches: Vec::new(),
        }
    }
}

impl Film for ApngWriter {
    fn push(&mut self, image: &Image, seconds: f64) -> Result<()> {
        let (w, h) = (self.width, self.height);
        if (image.width, image.height) != (w, h) {
            return Err(Error::value("the frames differ in size"));
        }
        // The colour under a see-through pixel is invisible; dropping it keeps patches small.
        let frame: Vec<Pixel> = image
            .pixels
            .as_chunks::<4>()
            .0
            .iter()
            .map(|&p| if p[3] == 0 { [0; 4] } else { p })
            .collect();
        let rect = if self.last.is_empty() {
            Some(Area { x: 0, y: 0, w, h })
        } else {
            bounds(&self.last, &frame, w, |a, b| a != b)
        };
        match (rect, self.patches.last_mut()) {
            (Some(r), _) => {
                self.patches
                    .push((r, Packed::new(crop(&frame, w, r)), seconds));
                self.last = frame;
            }
            (None, Some(p)) => p.2 += seconds,
            (None, None) => {}
        }
        Ok(())
    }

    fn finish(self: Box<Self>) -> Result<Vec<u8>> {
        let wrong = |e: png::EncodingError| Error::value(format!("the PNG can't be written: {e}"));
        if self.patches.is_empty() {
            return Err(Error::value("there are no frames"));
        }
        let mut out = Vec::new();
        let mut png = Encoder::new(&mut out, self.width, self.height);
        png.set_color(ColorType::Rgba);
        png.set_depth(BitDepth::Eight);
        png.set_compression(Compression::Balanced);
        png.set_pixel_dims(Some(pixel_size(self.dpi)));
        // APNG counts plays, and 0 means for ever.
        let plays = u32::from(!self.repeat);
        png.set_animated(self.patches.len() as u32, plays)
            .map_err(wrong)?;
        let mut png = png.write_header().map_err(wrong)?;
        let mut ticks = Ticks::new(f64::from(TICKS));
        for (rect, pixels, seconds) in &self.patches {
            let pixels: Vec<Pixel> = pixels.iter().collect();
            let (num, den) = fraction(ticks.step(*seconds, 1));
            png.reset_frame_position()
                .and_then(|()| png.set_frame_dimension(rect.w, rect.h))
                .and_then(|()| png.set_frame_position(rect.x, rect.y))
                .and_then(|()| png.set_dispose_op(DisposeOp::None))
                .and_then(|()| png.set_blend_op(BlendOp::Source))
                .and_then(|()| png.set_frame_delay(num, den))
                .and_then(|()| png.write_image_data(pixels.as_flattened()))
                .map_err(wrong)?;
        }
        png.finish().map_err(wrong)?;
        Ok(out)
    }
}

/// A time in ticks as the two 16-bit numbers APNG stores; coarser only when it has to be.
fn fraction(ticks: u64) -> (u16, u16) {
    let mut den = TICKS as u16;
    let mut num = ticks;
    while num > u64::from(u16::MAX) && den > 1 {
        num = num.div_ceil(2);
        den /= 2;
    }
    (u16::try_from(num).unwrap_or(u16::MAX), den)
}

#[cfg(test)]
mod tests {
    use super::super::delta::paste;
    use super::*;

    #[test]
    fn frames_play_back_exactly_with_partial_transparency() {
        let frames: Vec<Vec<u8>> = (0..5u8)
            .map(|i| {
                let mut f = vec![0u8; 10 * 6 * 4];
                for x in 0..4 {
                    let at = (2 * 10 + usize::from(i) + x) * 4;
                    f[at..at + 4].copy_from_slice(&[10 * i, 200, 30, 50 * x as u8 + 1]);
                }
                f
            })
            .collect();
        let mut w = Box::new(ApngWriter::new(10, 6, 200.0, true));
        for f in &frames {
            let image = Image {
                width: 10,
                height: 6,
                pixels: f.clone(),
            };
            w.push(&image, 0.04).unwrap();
        }
        let bytes = w.finish().unwrap();

        let mut r = png::Decoder::new(std::io::Cursor::new(bytes))
            .read_info()
            .unwrap();
        assert_eq!(r.info().animation_control().unwrap().num_frames, 5);
        assert_eq!(r.info().animation_control().unwrap().num_plays, 0);
        let mut screen = vec![[0u8; 4]; 60];
        for f in &frames {
            let mut buf = vec![0; r.output_buffer_size().unwrap()];
            r.next_frame(&mut buf).unwrap();
            let c = *r.info().frame_control().unwrap();
            let rect = Area {
                x: c.x_offset,
                y: c.y_offset,
                w: c.width,
                h: c.height,
            };
            let n = (c.width * c.height) as usize;
            paste(&mut screen, 10, rect, &buf.as_chunks::<4>().0[..n]);
            assert_eq!(screen.as_flattened(), &f[..]);
            assert!((f64::from(c.delay_num) / f64::from(c.delay_den) - 0.04).abs() < 1e-9);
        }
    }

    #[test]
    fn long_pauses_fit() {
        assert_eq!(fraction(240), (240, 6000));
        let (n, d) = fraction(6000 * 60);
        assert!((f64::from(n) / f64::from(d) - 60.0).abs() < 0.1);
    }
}
