//! From shapes to files. Each format of a picture is one function of a [`Scene`]; those of moving pictures take images one
//! after another: see [`film`].

mod apng;
mod delta;
mod file;
pub(crate) mod film;
mod gif;
#[cfg(feature = "mp4")]
mod mp4;
#[cfg(feature = "mp4")]
mod mux;
mod palette;
mod pdf;
mod postscript;
mod raster;
mod svg;

use std::path::Path as FilePath;

pub use file::{FileFormat, Output};
pub use film::Format;
pub use pdf::pdf;
pub use raster::Image;

use crate::error::Result;
use crate::scene::Scene;

use raster::write_png;

impl Scene {
    /// The page as pixels.
    pub fn to_image(&self, dpi: f64) -> Result<Image> {
        raster::draw(self, dpi)
    }

    /// The page as the bytes of a PNG, which knows its size in inches.
    pub fn to_png(&self, dpi: f64) -> Result<Vec<u8>> {
        write_png(&self.to_image(dpi)?, dpi)
    }

    /// The page as an SVG. Its text is outlines, so it needs no fonts.
    pub fn to_svg(&self) -> String {
        // Without words about itself there is nothing that can be wrong.
        svg::draw(self, &[]).unwrap_or_default()
    }

    /// Writes a file of the kind that its name ends in: see [`FileFormat`]. What needs a background gets a white one; for
    /// another, set [`Scene::background`], or write what [`to_bytes`](Self::to_bytes) gives.
    pub fn save(&self, path: impl AsRef<FilePath>, dpi: f64) -> Result<()> {
        let path = path.as_ref();
        let output = Output {
            dpi,
            ..Output::default()
        };
        let bytes = self.to_bytes(FileFormat::of(path)?, &output)?;
        Ok(std::fs::write(path, bytes)?)
    }
}
