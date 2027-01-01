//! From shapes to files. Each format of a picture is one function of a [`Scene`]; those of moving pictures take images one
//! after another: see [`film`].

mod apng;
mod delta;
pub(crate) mod film;
mod gif;
#[cfg(feature = "mp4")]
mod mp4;
#[cfg(feature = "mp4")]
mod mux;
mod palette;
mod raster;
mod svg;

use std::path::Path as FilePath;

pub use film::Format;
pub use raster::Image;

use crate::error::{Error, Result};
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
        svg::draw(self)
    }

    /// Writes a file of the kind that its name ends in: `.png` or `.svg`.
    pub fn save(&self, path: impl AsRef<FilePath>, dpi: f64) -> Result<()> {
        let path = path.as_ref();
        let kind = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        let bytes = match kind.as_str() {
            "png" => self.to_png(dpi)?,
            "svg" => self.to_svg().into_bytes(),
            _ => {
                return Err(Error::value(format!(
                    "vizers writes .png and .svg, not {:?}",
                    path.display().to_string()
                )));
            }
        };
        Ok(std::fs::write(path, bytes)?)
    }
}
