//! The files that a picture can be written to.

use std::io::{Cursor, Write as _};
use std::path::Path as FilePath;

use flate2::Compression;
use flate2::write::{GzEncoder, ZlibEncoder};
use image_webp::WebPEncoder;
use jpeg_encoder::{ColorType, Encoder, PixelDensity, PixelDensityUnit};

use super::film::Setup;
use super::raster::{Image, write_png_about};
use super::{pdf, postscript, svg};
use crate::color::Color;
use crate::error::{Error, Result};
use crate::scene::Scene;

/// What a picture is written as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileFormat {
    /// Pixels, with transparency. For slides.
    Png,
    /// Shapes. Its words are outlines, so that it needs no fonts.
    Svg,
    /// The same, packed.
    Svgz,
    /// Shapes, and words that can be selected and searched. For papers.
    Pdf,
    /// Shapes for journals that ask for it. It has no transparency, so colours are mixed with the paper, and its words are
    /// outlines.
    Eps,
    /// The same with a page of its own.
    Ps,
    /// Pixels for photographs: small, with faint marks around letters, and never transparent.
    Jpeg,
    /// Pixels without loss, with transparency. For print.
    Tiff,
    /// Pixels without loss, with transparency. For web pages.
    Webp,
    /// At most 256 colours.
    Gif,
    /// Nothing but the pixels, row by row: red, green, blue and alpha.
    Raw,
}

/// What a file has besides the picture.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct About {
    /// Of a JPEG, from 1 to 100.
    pub quality: Option<u8>,
    /// What the file says of itself, such as its `Title`: PDF, PNG and SVG can.
    pub info: Vec<(String, String)>,
}

/// Of a JPEG: good enough for letters.
const QUALITY: u8 = 92;

impl FileFormat {
    /// The names of all formats, as files end in them.
    pub const NAMES: [&str; 13] = [
        "eps", "gif", "jpeg", "jpg", "pdf", "png", "ps", "raw", "rgba", "svg", "svgz", "tiff",
        "webp",
    ];

    pub fn named(name: &str) -> Result<Self> {
        Ok(match name.to_ascii_lowercase().as_str() {
            "png" => Self::Png,
            "svg" => Self::Svg,
            "svgz" => Self::Svgz,
            "pdf" => Self::Pdf,
            "eps" => Self::Eps,
            "ps" => Self::Ps,
            "jpg" | "jpeg" => Self::Jpeg,
            "tif" | "tiff" => Self::Tiff,
            "webp" => Self::Webp,
            "gif" => Self::Gif,
            "raw" | "rgba" => Self::Raw,
            "pgf" => {
                return Err(Error::value(
                    "vizers writes no PGF: a .pdf goes into LaTeX with \\includegraphics, and its text stays text",
                ));
            }
            _ => {
                return Err(Error::value(format!(
                    "vizers does not write {name:?}: it writes {}",
                    Self::NAMES.join(", ")
                )));
            }
        })
    }

    /// What the names of its files end in.
    pub fn name(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Svg => "svg",
            Self::Svgz => "svgz",
            Self::Pdf => "pdf",
            Self::Eps => "eps",
            Self::Ps => "ps",
            Self::Jpeg => "jpg",
            Self::Tiff => "tiff",
            Self::Webp => "webp",
            Self::Gif => "gif",
            Self::Raw => "raw",
        }
    }

    /// The format that the name of a file ends in.
    pub fn of(path: &FilePath) -> Result<Self> {
        Self::named(path.extension().and_then(|e| e.to_str()).unwrap_or(""))
    }
}

impl Scene {
    /// The page as the bytes of a file, with so many pixels per inch if it has any.
    pub fn to_bytes(&self, format: FileFormat, dpi: f64, about: &About) -> Result<Vec<u8>> {
        let info = &about.info;
        let silent = !matches!(
            format,
            FileFormat::Pdf | FileFormat::Png | FileFormat::Svg | FileFormat::Svgz
        );
        if silent && !info.is_empty() {
            return Err(Error::value(
                "only PDF, PNG and SVG files can say something of themselves",
            ));
        }
        match format {
            FileFormat::Svg => Ok(svg::draw(self, info)?.into_bytes()),
            FileFormat::Svgz => {
                let mut out = GzEncoder::new(Vec::new(), Compression::default());
                out.write_all(svg::draw(self, info)?.as_bytes())?;
                Ok(out.finish()?)
            }
            FileFormat::Pdf => pdf::pdf(std::slice::from_ref(self), info),
            FileFormat::Eps => Ok(postscript::draw(self, true).into_bytes()),
            FileFormat::Ps => Ok(postscript::draw(self, false).into_bytes()),
            _ => self.to_image(dpi)?.to_bytes(format, dpi, self.paper, about),
        }
    }
}

impl Image {
    /// The pixels as the bytes of a file, so many to an inch. `paper` is what a format without transparency has under them.
    pub fn to_bytes(
        &self,
        format: FileFormat,
        dpi: f64,
        paper: Color,
        about: &About,
    ) -> Result<Vec<u8>> {
        if 4 * self.width as usize * self.height as usize != self.pixels.len() {
            return Err(Error::value("a picture has four bytes for each pixel"));
        }
        match format {
            FileFormat::Png => write_png_about(self, dpi, &about.info),
            FileFormat::Jpeg => jpeg(self, dpi, paper, about.quality.unwrap_or(QUALITY)),
            FileFormat::Tiff => tiff(self, dpi),
            FileFormat::Webp => webp(self),
            FileFormat::Gif => {
                let setup = Setup {
                    size: (self.width, self.height),
                    dpi,
                    fps: 1.0,
                    repeat: false,
                    paper,
                };
                let mut film = super::Format::Gif.writer(setup)?;
                film.push(self, 1.0)?;
                film.finish()
            }
            FileFormat::Raw => Ok(self.pixels.clone()),
            _ => Err(Error::value(format!(
                "a .{} is for shapes, and not for pixels",
                format.name()
            ))),
        }
    }

    /// The pixels of a PNG or a WebP.
    pub fn read(bytes: &[u8]) -> Result<Self> {
        let wrong = |e: &dyn std::fmt::Display| {
            Error::value(format!("this is not a picture that can be read: {e}"))
        };
        if bytes.starts_with(b"RIFF") {
            let mut reader =
                image_webp::WebPDecoder::new(Cursor::new(bytes)).map_err(|e| wrong(&e))?;
            let (width, height) = reader.dimensions();
            let size = reader.output_buffer_size().unwrap_or(0);
            let mut pixels = vec![0; size];
            reader.read_image(&mut pixels).map_err(|e| wrong(&e))?;
            if !reader.has_alpha() {
                let (rgb, _) = pixels.as_chunks::<3>();
                pixels = rgb.iter().flat_map(|[r, g, b]| [*r, *g, *b, 255]).collect();
            }
            return Ok(Self {
                width,
                height,
                pixels,
            });
        }
        let mut decoder = png::Decoder::new(Cursor::new(bytes));
        decoder.set_transformations(png::Transformations::normalize_to_color8());
        let mut reader = decoder.read_info().map_err(|e| wrong(&e))?;
        let size = reader
            .output_buffer_size()
            .ok_or_else(|| wrong(&"it is too large"))?;
        let mut pixels = vec![0; size];
        let info = reader.next_frame(&mut pixels).map_err(|e| wrong(&e))?;
        pixels.truncate(info.buffer_size());
        let pixels = match info.color_type {
            png::ColorType::Rgba => pixels,
            png::ColorType::Rgb => {
                let (rgb, _) = pixels.as_chunks::<3>();
                rgb.iter().flat_map(|[r, g, b]| [*r, *g, *b, 255]).collect()
            }
            png::ColorType::GrayscaleAlpha => {
                let (grey, _) = pixels.as_chunks::<2>();
                grey.iter().flat_map(|[g, a]| [*g, *g, *g, *a]).collect()
            }
            _ => pixels.iter().flat_map(|g| [*g, *g, *g, 255]).collect(),
        };
        Ok(Self {
            width: info.width,
            height: info.height,
            pixels,
        })
    }
}

fn jpeg(image: &Image, dpi: f64, paper: Color, quality: u8) -> Result<Vec<u8>> {
    let wrong =
        |e: jpeg_encoder::EncodingError| Error::value(format!("the JPEG can't be written: {e}"));
    let side = |v: u32| {
        u16::try_from(v).map_err(|_| Error::value("a JPEG has at most 65535 pixels on a side"))
    };
    let (width, height) = (side(image.width)?, side(image.height)?);
    let solid = image.pixels.as_chunks::<4>().0.iter().flat_map(|p| {
        let [r, g, b, a] = *p;
        let c = Color { r, g, b, a }.over(paper);
        [c.r, c.g, c.b]
    });
    let solid: Vec<u8> = solid.collect();
    let mut out = Vec::new();
    let mut encoder = Encoder::new(&mut out, quality.clamp(1, 100));
    let dots = dpi.round().clamp(1.0, 65535.0) as u16;
    encoder.set_density(PixelDensity {
        density: (dots, dots),
        unit: PixelDensityUnit::Inches,
    });
    encoder
        .encode(&solid, width, height, ColorType::Rgb)
        .map_err(wrong)?;
    Ok(out)
}

fn webp(image: &Image) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    WebPEncoder::new(&mut out)
        .encode(
            &image.pixels,
            image.width,
            image.height,
            image_webp::ColorType::Rgba8,
        )
        .map_err(|e| Error::value(format!("the WebP can't be written: {e}")))?;
    Ok(out)
}

/// A TIFF with one strip of packed pixels.
fn tiff(image: &Image, dpi: f64) -> Result<Vec<u8>> {
    let mut data = ZlibEncoder::new(Vec::new(), Compression::default());
    data.write_all(&image.pixels)?;
    let data = data.finish()?;
    let length = u32::try_from(data.len()).map_err(|_| Error::value("the TIFF is too large"))?;

    const ENTRIES: u32 = 14;
    // The header, the list of entries, and then the values that are too long for it.
    let after = 8 + 2 + ENTRIES * 12 + 4;
    let (bits, dots, pixels) = (after, after + 8, after + 16);
    let (short, long, ratio) = (3_u16, 4_u16, 5_u16);
    let entries: [(u16, u16, u32, u32); ENTRIES as usize] = [
        (256, long, 1, image.width),
        (257, long, 1, image.height),
        (258, short, 4, bits),
        (259, short, 1, 8), // packed with deflate
        (262, short, 1, 2), // red, green and blue
        (273, long, 1, pixels),
        (277, short, 1, 4),
        (278, long, 1, image.height),
        (279, long, 1, length),
        (282, ratio, 1, dots),
        (283, ratio, 1, dots),
        (284, short, 1, 1),
        (296, short, 1, 2), // per inch
        (338, short, 1, 2), // alpha that is not multiplied in
    ];
    let mut out = b"II*\0\x08\0\0\0".to_vec();
    out.extend((ENTRIES as u16).to_le_bytes());
    for (tag, kind, count, value) in entries {
        out.extend(tag.to_le_bytes());
        out.extend(kind.to_le_bytes());
        out.extend(count.to_le_bytes());
        out.extend(value.to_le_bytes());
    }
    out.extend([0; 4]);
    out.extend([8_u16; 4].into_iter().flat_map(u16::to_le_bytes));
    out.extend(((dpi * 100.0).round() as u32).to_le_bytes());
    out.extend(100_u32.to_le_bytes());
    out.extend(data);
    Ok(out)
}
