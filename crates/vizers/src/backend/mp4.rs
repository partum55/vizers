//! MP4 with H.264: small files and smooth movement, but always with a solid background.
//!
//! The pictures are encoded by [`h264`](super::h264) and put into a file by [`mux`](super::mux), so nothing has to be installed.

use super::delta::Ticks;
use super::film::Film;
use super::h264::{Encoder, Planes};
use super::mux::{Sample, TIMESCALE, Track, mp4};
use super::palette::Rgb;
use super::raster::Image;
use crate::error::{Error, Result};

/// H.264 quantiser. Lower is sharper and larger; at 18 thin lines and small text stay clean.
const QP: u8 = 18;

/// Encodes frames as they come and writes them as one MP4.
pub struct Mp4Writer {
    size: (usize, usize),
    /// `size` rounded up: H.264 stores colour for 2×2 pixels.
    even: (usize, usize),
    /// And in blocks of 16×16.
    blocks: (usize, usize),
    background: Rgb,
    encoder: Encoder,
    /// How many frames there are from one that can be shown without those before it to the next.
    between_keys: usize,
    samples: Vec<Sample>,
    /// Counts frames of the even beat.
    clock: Ticks,
    length: u32,
}

fn fail(message: &str) -> Error {
    Error::value(message)
}

impl Mp4Writer {
    /// `fps` frames a second on a `background`. A frame that is shown for longer is repeated, which takes next to no room and
    /// gives an even beat, as some players expect.
    pub fn new(width: u32, height: u32, background: Rgb, fps: f64) -> Result<Self> {
        let size = (width as usize, height as usize);
        let even = (size.0.next_multiple_of(2), size.1.next_multiple_of(2));
        if even.0.min(even.1) < 16 || even.0.max(even.1) > 3840 || even.0.min(even.1) > 2160 {
            return Err(fail(
                "an MP4 is at least 16×16 and at most 3840×2160 pixels",
            ));
        }
        let blocks = (even.0.div_ceil(16), even.1.div_ceil(16));
        Ok(Self {
            size,
            even,
            blocks,
            background,
            encoder: Encoder::new(blocks, QP),
            // About two seconds, so that a presenter can jump around.
            between_keys: (fps * 2.0).ceil() as usize,
            samples: Vec::new(),
            clock: Ticks::new(fps),
            length: (f64::from(TIMESCALE) / fps).round().max(1.0) as u32,
        })
    }

    fn encode(&mut self, picture: &Planes) {
        let key = self.samples.len().is_multiple_of(self.between_keys);
        let unit = self.encoder.encode(picture, key);
        let mut data = (unit.len() as u32).to_be_bytes().to_vec();
        data.extend(unit);
        self.samples.push(Sample {
            data,
            ticks: self.length,
            key,
        });
    }
}

/// What a player has to manage at each level (ITU-T H.264, table A-1): blocks of 16×16 pixels in a second and in a picture, and
/// thousands of bits in a second.
const LEVELS: [(u8, usize, usize, usize); 9] = [
    (30, 40_500, 1_620, 10_000),
    (31, 108_000, 3_600, 14_000),
    (32, 216_000, 5_120, 20_000),
    (40, 245_760, 8_192, 20_000),
    (41, 245_760, 8_192, 50_000),
    (42, 522_240, 8_704, 50_000),
    (50, 589_824, 22_080, 135_000),
    (51, 983_040, 36_864, 240_000),
    (52, 2_073_600, 36_864, 240_000),
];

impl Mp4Writer {
    /// The lowest level that this video needs, so that every player tries that can.
    fn level(&self) -> u8 {
        let fps = f64::from(TIMESCALE) / f64::from(self.length);
        let blocks = self.blocks.0 * self.blocks.1;
        let second = self.samples.chunks(fps.ceil() as usize);
        let most = second.map(|s| s.iter().map(|s| s.data.len()).sum::<usize>());
        let bits = most.max().unwrap_or(0) * 8 / 1000;
        let fits = |l: &&(u8, usize, usize, usize)| {
            (blocks as f64 * fps) as usize <= l.1 && blocks <= l.2 && bits <= l.3
        };
        LEVELS.iter().find(fits).map_or(52, |l| l.0)
    }
}

impl Film for Mp4Writer {
    fn push(&mut self, image: &Image, seconds: f64) -> Result<()> {
        if (image.width as usize, image.height as usize) != self.size {
            return Err(fail("the frames differ in size"));
        }
        let times = self.clock.step(seconds, 1);
        if times > 0 {
            let picture = to_yuv(&image.pixels, self.size, self.blocks, self.background);
            (0..times).for_each(|_| self.encode(&picture));
        }
        Ok(())
    }

    fn finish(self: Box<Self>) -> Result<Vec<u8>> {
        if self.samples.is_empty() {
            return Err(fail("there are no frames"));
        }
        let beat = (TIMESCALE, self.length);
        let [sps, pps] = self.encoder.head(self.even, self.level(), beat);
        let track = Track {
            width: self.even.0 as u16,
            height: self.even.1 as u16,
            sps: &sps,
            pps: &pps,
        };
        mp4(&track, &self.samples).ok_or_else(|| fail("the video is over 4 GB"))
    }
}

/// Lays the picture on the background and converts it to BT.709 video colours, in whole blocks of 16×16.
fn to_yuv(rgba: &[u8], (w, h): (usize, usize), blocks: (usize, usize), background: Rgb) -> Planes {
    let (ew, eh) = (16 * blocks.0, 16 * blocks.1);
    let [mut luma, mut cb, mut cr] = [1, 4, 4].map(|part| vec![0; ew * eh / part]);
    let pixel = |x: usize, y: usize| -> [f32; 3] {
        // What is added at the right and below repeats its neighbour.
        let p = &rgba[(y.min(h - 1) * w + x.min(w - 1)) * 4..][..4];
        let a = f32::from(p[3]) / 255.0;
        std::array::from_fn(|i| f32::from(p[i]) * a + f32::from(background[i]) * (1.0 - a))
    };
    let y_of = |[r, g, b]: [f32; 3]| 0.2126 * r + 0.7152 * g + 0.0722 * b;
    for by in (0..eh).step_by(2) {
        for bx in (0..ew).step_by(2) {
            let mut sum = [0.0; 3];
            for (x, y) in [(bx, by), (bx + 1, by), (bx, by + 1), (bx + 1, by + 1)] {
                let p = pixel(x, y);
                luma[y * ew + x] = (16.5 + y_of(p) * 219.0 / 255.0) as u8;
                (0..3).for_each(|i| sum[i] += p[i] / 4.0);
            }
            let l = y_of(sum);
            let at = by / 2 * (ew / 2) + bx / 2;
            cb[at] = (128.5 + (sum[2] - l) / 1.8556 * 224.0 / 255.0) as u8;
            cr[at] = (128.5 + (sum[0] - l) / 1.5748 * 224.0 / 255.0) as u8;
        }
    }
    [luma, cb, cr]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn white_black_and_colour_convert_to_video_levels() {
        let convert = |p: [u8; 4]| {
            let yuv = to_yuv(&p.repeat(4), (2, 2), (1, 1), [255; 3]);
            [yuv[0][0], yuv[1][0], yuv[2][0]]
        };
        assert_eq!(convert([255, 255, 255, 255]), [235, 128, 128]);
        assert_eq!(convert([0, 0, 0, 255]), [16, 128, 128]);
        assert_eq!(convert([255, 0, 0, 255]), [63, 102, 240]);
        assert_eq!(
            convert([9, 9, 9, 0]),
            [235, 128, 128],
            "clear shows the background"
        );
    }

    #[test]
    fn a_still_picture_takes_next_to_no_room() {
        let (w, h) = (97, 65); // odd on purpose
        let pixels = (0..w * h).flat_map(|p| [(p % w) as u8, (p / w * 3) as u8, 90, 255]);
        let image = Image {
            width: w,
            height: h,
            pixels: pixels.collect(),
        };
        let mut m = Mp4Writer::new(w, h, [255; 3], 25.0).unwrap();
        m.push(&image, 2.04).unwrap();
        let (first, rest) = m.samples.split_first().unwrap();
        assert!(first.key && first.data.len() > 300 && first.ticks == 3600);
        assert_eq!(rest.len(), 50);
        assert!(rest[..49].iter().all(|s| !s.key && s.data.len() < 16));
        assert!(rest[49].key, "one can jump to every second second");
        assert_eq!(m.level(), 30, "a small video plays on the simplest player");
    }
}
