//! MP4 with H.264: small files and smooth movement, but always with a solid background.
//!
//! H.264 comes from Cisco's OpenH264, compiled into the library, so nothing has to be installed.

use super::delta::Ticks;
use super::film::Film;
use super::mux::{Sample, TIMESCALE, Track, mp4};
use super::palette::Rgb;
use super::raster::Image;
use openh264::OpenH264API;
use openh264::encoder::{
    BitRate, Complexity, Encoder, EncoderConfig, FrameRate, FrameType, IntraFramePeriod, QpRange,
    RateControlMode, UsageType, VuiConfig,
};
use openh264::formats::YUVSlices;

use crate::error::{Error, Result};

/// H.264 quantiser. Lower is sharper and larger; at 18 thin lines and small text stay clean.
const QP: u8 = 18;

/// Encodes frames as they come and writes them as one MP4.
pub struct Mp4Writer {
    size: (usize, usize),
    /// `size` rounded up: H.264 stores colour for 2×2 blocks.
    even: (usize, usize),
    background: Rgb,
    encoder: Encoder,
    sps: Vec<u8>,
    pps: Vec<u8>,
    samples: Vec<Sample>,
    /// Counts frames of the even beat.
    clock: Ticks,
    length: u32,
    yuv: [Vec<u8>; 3],
}

fn fail(e: impl std::fmt::Display) -> Error {
    Error::value(e.to_string())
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
        let config = EncoderConfig::new()
            .usage_type(UsageType::ScreenContentRealTime)
            .rate_control_mode(RateControlMode::Quality)
            .bitrate(BitRate::from_bps(288_000_000))
            .qp(QpRange::new(QP, QP))
            .max_frame_rate(FrameRate::from_hz(fps as f32))
            .skip_frames(true)
            .adaptive_quantization(false)
            .background_detection(false)
            .complexity(Complexity::High)
            // A whole picture about every two seconds, so that a presenter can jump around.
            .intra_frame_period(IntraFramePeriod::from_num_frames((fps * 2.0).ceil() as u32))
            .num_threads(1)
            .vui(VuiConfig::bt709());
        let encoder = Encoder::with_api_config(OpenH264API::from_source(), config).map_err(fail)?;
        let luma = even.0 * even.1;
        Ok(Self {
            size,
            even,
            background,
            encoder,
            sps: Vec::new(),
            pps: Vec::new(),
            samples: Vec::new(),
            clock: Ticks::new(fps),
            length: (f64::from(TIMESCALE) / fps).round().max(1.0) as u32,
            yuv: [vec![0; luma], vec![0; luma / 4], vec![0; luma / 4]],
        })
    }

    /// Encodes what is in `yuv` once more.
    fn encode(&mut self) -> Result<()> {
        let (w, h) = self.even;
        let source = YUVSlices::new(
            (&self.yuv[0], &self.yuv[1], &self.yuv[2]),
            (w, h),
            (w, w / 2, w / 2),
        );
        // The encoder skips a frame when those before it were very large. Asked again, it catches up.
        for _ in 0..100 {
            let bits = self.encoder.encode(&source).map_err(fail)?;
            let key = matches!(bits.frame_type(), FrameType::IDR | FrameType::I);
            let mut data = Vec::new();
            for l in (0..bits.num_layers()).filter_map(|i| bits.layer(i)) {
                for nal in (0..l.nal_count()).filter_map(|i| l.nal_unit(i)) {
                    let nal = strip_start_code(nal);
                    match nal.first().map(|b| b & 0x1f) {
                        Some(7) => self.sps = nal.to_vec(),
                        Some(8) => self.pps = nal.to_vec(),
                        Some(_) => {
                            data.extend((nal.len() as u32).to_be_bytes());
                            data.extend(nal);
                        }
                        None => {}
                    }
                }
            }
            if !data.is_empty() {
                self.samples.push(Sample {
                    data,
                    ticks: self.length,
                    key,
                });
                return Ok(());
            }
        }
        Err(fail("the video encoder can't take so much detail"))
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
    /// The lowest level that this video needs. The encoder writes that of its highest bit rate, which is far from used, and
    /// some players would not even try.
    fn level(&self) -> u8 {
        let fps = f64::from(TIMESCALE) / f64::from(self.length);
        let blocks = self.even.0.div_ceil(16) * self.even.1.div_ceil(16);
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
        let pixels = &image.pixels;
        to_yuv(pixels, self.size, self.even, self.background, &mut self.yuv);
        (0..self.clock.step(seconds, 1)).try_for_each(|_| self.encode())
    }

    fn finish(mut self: Box<Self>) -> Result<Vec<u8>> {
        if self.samples.is_empty() || self.sps.len() < 4 {
            return Err(fail("there are no frames"));
        }
        self.sps[3] = self.level();
        let track = Track {
            width: self.even.0 as u16,
            height: self.even.1 as u16,
            sps: &self.sps,
            pps: &self.pps,
        };
        mp4(&track, &self.samples).ok_or_else(|| fail("the video is over 4 GB"))
    }
}

fn strip_start_code(nal: &[u8]) -> &[u8] {
    let zeros = nal.iter().take_while(|&&b| b == 0).count();
    if zeros >= 2 && nal.get(zeros) == Some(&1) {
        &nal[zeros + 1..]
    } else {
        nal
    }
}

/// Lays the picture on the background and converts it to BT.709 video colours.
fn to_yuv(
    rgba: &[u8],
    (w, h): (usize, usize),
    (ew, eh): (usize, usize),
    background: Rgb,
    [luma, cb, cr]: &mut [Vec<u8>; 3],
) {
    let pixel = |x: usize, y: usize| -> [f32; 3] {
        // The odd row or column that was added repeats its neighbour.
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use openh264::decoder::Decoder;
    use openh264::formats::YUVSource;

    #[test]
    fn white_black_and_colour_convert_to_video_levels() {
        let convert = |p: [u8; 4]| {
            let mut yuv = [vec![0; 4], vec![0; 1], vec![0; 1]];
            to_yuv(&p.repeat(4), (2, 2), (2, 2), [255; 3], &mut yuv);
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
    fn video_decodes_to_the_frames_that_went_in() {
        let (w, h) = (97, 65); // odd on purpose
        let frames: Vec<Vec<u8>> = (0..12)
            .map(|i| {
                (0..w * h)
                    .flat_map(|p| {
                        let (x, y) = (p % w, p / w);
                        if (20 + i * 4..40 + i * 4).contains(&x) && (16..48).contains(&y) {
                            [42, 120, 214, 255]
                        } else {
                            [0, 0, 0, 0]
                        }
                    })
                    .collect()
            })
            .collect();
        let mut m = Mp4Writer::new(w, h, [255; 3], 25.0).unwrap();
        for f in &frames {
            let image = Image {
                width: w,
                height: h,
                pixels: f.clone(),
            };
            m.push(&image, 0.04).unwrap();
        }
        assert!(m.samples[0].key && m.samples.iter().all(|s| s.ticks == 3600));

        assert_eq!(m.level(), 30, "a small video plays on the simplest player");

        let mut decoder = Decoder::new().unwrap();
        let head = [&[0, 0, 0, 1][..], &m.sps, &[0, 0, 0, 1], &m.pps].concat();
        decoder.decode(&head).ok();
        let mut expected = [vec![0; 98 * 66], vec![0; 49 * 33], vec![0; 49 * 33]];
        for (i, (s, f)) in m.samples.iter().zip(&frames).enumerate() {
            let mut bits = s.data.clone();
            bits[..4].copy_from_slice(&[0, 0, 0, 1]); // one slice per frame
            let got = decoder.decode(&bits).unwrap().expect("a picture");
            assert_eq!(got.dimensions(), (98, 66));
            to_yuv(f, (97, 65), (98, 66), [255; 3], &mut expected);
            let stride = got.strides().0;
            let worst = (0..66 * 98)
                .map(|p| got.y()[p / 98 * stride + p % 98].abs_diff(expected[0][p]))
                .max();
            assert!(worst.unwrap() <= 12, "frame {i}: off by {worst:?}");
        }
    }
}
