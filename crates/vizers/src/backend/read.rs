//! Pictures that were made elsewhere.

use std::io::Cursor;
use std::path::Path as FilePath;

use zune_jpeg::JpegDecoder;
use zune_jpeg::zune_core::bytestream::ZCursor;
use zune_jpeg::zune_core::colorspace::ColorSpace;
use zune_jpeg::zune_core::options::DecoderOptions;

use super::raster::Image;
use crate::colormap::Colormap;
use crate::error::{Error, Result};
use crate::matrix::Matrix;
use crate::norm::FittedNorm;

/// The pixels of a file as they are there, row by row from the top.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pixels {
    pub width: usize,
    pub height: usize,
    /// How many numbers each pixel has: 1 is grey, 3 red, green and blue, and 4 these and alpha.
    pub channels: usize,
    /// From 0 to 255, or to 65535 if they are fine.
    pub values: Vec<u16>,
    pub fine: bool,
    /// Whether it was a PNG, whose numbers matplotlib gives from 0 to 1.
    pub png: bool,
}

impl Pixels {
    /// Reads a PNG, JPEG, WebP or GIF, of which the first picture counts.
    pub fn open(path: impl AsRef<FilePath>) -> Result<Self> {
        Self::read(&std::fs::read(path)?)
    }

    /// The same from the bytes of a file.
    pub fn read(bytes: &[u8]) -> Result<Self> {
        match bytes {
            [0x89, b'P', b'N', b'G', ..] => read_png(bytes),
            [0xff, 0xd8, ..] => read_jpeg(bytes),
            [
                b'R',
                b'I',
                b'F',
                b'F',
                _,
                _,
                _,
                _,
                b'W',
                b'E',
                b'B',
                b'P',
                ..,
            ] => read_webp(bytes),
            [b'G', b'I', b'F', ..] => read_gif(bytes),
            _ => Err(Error::value("vizers reads PNG, JPEG, WebP and GIF files")),
        }
    }

    fn new((width, height): (u32, u32), channels: usize, bytes: Vec<u8>) -> Result<Self> {
        let (width, height) = (width as usize, height as usize);
        if bytes.len() != width * height * channels {
            return Err(Error::value("the file ends too early"));
        }
        Ok(Self {
            width,
            height,
            channels,
            values: bytes.into_iter().map(u16::from).collect(),
            fine: false,
            png: false,
        })
    }

    /// The same as red, green, blue and alpha.
    pub fn to_image(&self) -> Image {
        let byte = |v: &u16| {
            if self.fine { (v >> 8) as u8 } else { *v as u8 }
        };
        let pixel = |p: &[u16]| match p {
            [v] => [byte(v), byte(v), byte(v), 255],
            [r, g, b] => [byte(r), byte(g), byte(b), 255],
            [r, g, b, a, ..] => [byte(r), byte(g), byte(b), byte(a)],
            _ => [0; 4],
        };
        Image {
            width: self.width as u32,
            height: self.height as u32,
            pixels: self.values.chunks(self.channels).flat_map(pixel).collect(),
        }
    }
}

fn read_png(bytes: &[u8]) -> Result<Pixels> {
    let wrong = |e: png::DecodingError| Error::value(format!("the PNG can't be read: {e}"));
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    // Palettes become colours, and a colour that is transparent becomes alpha.
    decoder.set_transformations(png::Transformations::EXPAND);
    let mut reader = decoder.read_info().map_err(wrong)?;
    let size = reader
        .output_buffer_size()
        .ok_or_else(|| Error::value("the PNG is too large"))?;
    let mut data = vec![0; size];
    let info = reader.next_frame(&mut data).map_err(wrong)?;
    data.truncate(info.buffer_size());
    let palette = reader.info().color_type == png::ColorType::Indexed;
    let fine = info.bit_depth == png::BitDepth::Sixteen;
    let values: Vec<u16> = if fine {
        let (pairs, _) = data.as_chunks::<2>();
        pairs.iter().map(|p| u16::from_be_bytes(*p)).collect()
    } else {
        data.into_iter().map(u16::from).collect()
    };
    let (channels, values) = match info.color_type.samples() {
        // Grey with alpha.
        2 => {
            let (pairs, _) = values.as_chunks::<2>();
            (
                4,
                pairs.iter().flat_map(|[v, a]| [*v, *v, *v, *a]).collect(),
            )
        }
        // As matplotlib has it: those of a palette have alpha, even if all of it is full.
        3 if palette => {
            let (colors, _) = values.as_chunks::<3>();
            let full = colors.iter().flat_map(|[r, g, b]| [*r, *g, *b, 255]);
            (4, full.collect())
        }
        n => (n, values),
    };
    Ok(Pixels {
        width: info.width as usize,
        height: info.height as usize,
        channels,
        values,
        fine,
        png: true,
    })
}

fn read_jpeg(bytes: &[u8]) -> Result<Pixels> {
    let wrong = |e: &dyn std::fmt::Display| Error::value(format!("the JPEG can't be read: {e}"));
    let mut decoder = JpegDecoder::new(ZCursor::new(bytes));
    decoder.decode_headers().map_err(|e| wrong(&e))?;
    let grey = decoder.input_colorspace() == Some(ColorSpace::Luma);
    let space = if grey {
        ColorSpace::Luma
    } else {
        ColorSpace::RGB
    };
    decoder.set_options(DecoderOptions::default().jpeg_set_out_colorspace(space));
    let data = decoder.decode().map_err(|e| wrong(&e))?;
    let (width, height) = decoder
        .dimensions()
        .ok_or_else(|| Error::value("the JPEG has no size"))?;
    Pixels::new(
        (width as u32, height as u32),
        if grey { 1 } else { 3 },
        data,
    )
}

fn read_webp(bytes: &[u8]) -> Result<Pixels> {
    let wrong = |e: image_webp::DecodingError| Error::value(format!("the WebP can't be read: {e}"));
    let mut decoder = image_webp::WebPDecoder::new(Cursor::new(bytes)).map_err(wrong)?;
    let size = decoder
        .output_buffer_size()
        .ok_or_else(|| Error::value("the WebP is too large"))?;
    let mut data = vec![0; size];
    decoder.read_image(&mut data).map_err(wrong)?;
    let channels = if decoder.has_alpha() { 4 } else { 3 };
    Pixels::new(decoder.dimensions(), channels, data)
}

fn read_gif(bytes: &[u8]) -> Result<Pixels> {
    let wrong = |e: gif::DecodingError| Error::value(format!("the GIF can't be read: {e}"));
    let mut options = gif::DecodeOptions::new();
    options.set_color_output(gif::ColorOutput::RGBA);
    let mut decoder = options.read_info(bytes).map_err(wrong)?;
    let (width, height) = (decoder.width() as usize, decoder.height() as usize);
    let frame = decoder.read_next_frame().map_err(wrong)?;
    let frame = frame.ok_or_else(|| Error::value("the GIF has no picture"))?;
    // The first picture may be smaller than the page.
    let mut data = vec![0; width * height * 4];
    let wide = frame.width as usize * 4;
    for (y, row) in frame.buffer.chunks(wide.max(1)).enumerate() {
        let start = (frame.top as usize + y) * width * 4 + frame.left as usize * 4;
        if let Some(place) = data.get_mut(start..start + wide) {
            place.copy_from_slice(row);
        }
    }
    Pixels::new((width as u32, height as u32), 4, data)
}

impl Image {
    /// A pixel for each number, in the colours of a map. The first row is on top.
    pub fn of_numbers(numbers: &Matrix, map: &Colormap, norm: &FittedNorm) -> Self {
        let color = |v: &f64| {
            let c = map.at(norm.apply(*v));
            [c.r, c.g, c.b, c.a]
        };
        Self {
            width: numbers.cols() as u32,
            height: numbers.rows() as u32,
            pixels: numbers.values.iter().flat_map(color).collect(),
        }
    }

    /// The same with the last row on top.
    pub fn upside_down(mut self) -> Self {
        let wide = self.width as usize * 4;
        if wide > 0 {
            let rows = self.pixels.chunks(wide).rev();
            self.pixels = rows.flatten().copied().collect();
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::{About, FileFormat};
    use crate::color::Color;

    #[test]
    fn what_is_written_is_read() {
        let pixels = [[255, 0, 0, 255], [0, 200, 0, 255], [9, 9, 9, 255]].concat();
        let image = Image {
            width: 3,
            height: 1,
            pixels,
        };
        for format in [FileFormat::Png, FileFormat::Webp, FileFormat::Gif] {
            let about = About::default();
            let bytes = image.to_bytes(format, 72.0, Color::hex(0), &about).unwrap();
            let read = Pixels::read(&bytes).unwrap();
            assert_eq!((read.width, read.height), (3, 1), "{format:?}");
            assert_eq!(read.to_image(), image, "{format:?}");
        }
        assert!(Pixels::read(b"nothing").is_err());
        assert!(Pixels::read(b"\x89PNG and nothing").is_err());
    }
}
