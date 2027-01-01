//! What all formats of moving pictures share.

use std::path::Path as FilePath;

use super::apng::ApngWriter;
use super::gif::GifWriter;
use super::html::HtmlWriter;
use super::mp4::Mp4Writer;
use super::raster::Image;
use crate::color::Color;
use crate::error::{Error, Result};

/// Takes frames one by one and gives a file. Another format implements this and gets a line in [`Format`].
pub trait Film {
    fn push(&mut self, image: &Image, seconds: f64) -> Result<()>;

    fn finish(self: Box<Self>) -> Result<Vec<u8>>;
}

/// The formats of moving pictures.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    /// Plays in PowerPoint, Keynote, Google Slides and everywhere else. At most 256 colours and 50 frames a second, and a pixel
    /// is transparent or not, with nothing in between.
    Gif,
    /// Plays in browsers, with all colours and smooth transparency. PowerPoint shows it as a still picture.
    Apng,
    /// A video, H.264: small and smooth, never transparent.
    Mp4,
    /// A page that plays by itself, with buttons and a slider, and a picture for each frame inside. It can stand in another page.
    Html,
}

/// What a file of moving pictures has to know besides them.
#[derive(Clone, Copy, Debug)]
pub struct Setup {
    /// In pixels.
    pub size: (u32, u32),
    pub dpi: f64,
    pub fps: f64,
    pub repeat: bool,
    /// The colour of the slide: what a video has for a background, and what a GIF blends its edges with.
    pub paper: Color,
}

impl Format {
    /// `gif`, `png`, `apng`, `mp4` or `html`.
    pub fn named(name: &str) -> Result<Self> {
        match name.to_ascii_lowercase().as_str() {
            "gif" => Ok(Self::Gif),
            "png" | "apng" => Ok(Self::Apng),
            "mp4" | "m4v" => Ok(Self::Mp4),
            "html" | "htm" => Ok(Self::Html),
            _ => Err(Error::value(format!(
                "vizers writes animations as .gif, .mp4, .png and .html, not {name:?}"
            ))),
        }
    }

    /// The format that the name of a file ends in.
    pub fn of(path: &FilePath) -> Result<Self> {
        Self::named(path.extension().and_then(|e| e.to_str()).unwrap_or(""))
    }

    pub(crate) fn writer(self, setup: Setup) -> Result<Box<dyn Film>> {
        let (w, h) = setup.size;
        let paper = [setup.paper.r, setup.paper.g, setup.paper.b];
        Ok(match self {
            Self::Gif if setup.fps > 50.0 => {
                return Err(Error::value(
                    "a GIF plays at most 50 frames a second: take fewer, or an .mp4",
                ));
            }
            Self::Gif => Box::new(GifWriter::new(w, h, paper, setup.repeat)?),
            Self::Apng => Box::new(ApngWriter::new(w, h, setup.dpi, setup.repeat)),
            Self::Html => Box::new(HtmlWriter::new((w, h), setup.dpi, setup.repeat)),
            Self::Mp4 => Box::new(Mp4Writer::new(w, h, paper, setup.fps)?),
        })
    }
}
