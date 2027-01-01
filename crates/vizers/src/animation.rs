//! A figure as a function of time.

use std::path::Path as FilePath;

use crate::backend::write_png;
use crate::error::{Error, Result};
use crate::figure::Figure;
use crate::layout;
use crate::scene::Scene;

/// A moment of an animation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    /// From 0.
    pub index: usize,
    /// How many frames there are.
    pub count: usize,
    /// 0 in the first frame and 1 in the last.
    pub progress: f64,
    /// Since the first frame.
    pub seconds: f64,
}

/// A figure and how it changes. Every frame starts from the same figure, so each can be drawn without the ones before it.
pub struct Animation<F> {
    figure: Figure,
    frames: usize,
    fps: f64,
    change: F,
}

impl<F: Fn(&mut Figure, Frame) -> Result<()>> Animation<F> {
    /// An animation of `frames` frames, `fps` of them in a second. `change` makes the figure what it is at a frame.
    pub fn new(figure: Figure, frames: usize, fps: f64, change: F) -> Result<Self> {
        if frames == 0 || !(fps.is_finite() && fps > 0.0) {
            return Err(Error::value(
                "an animation needs at least one frame and more than no frames per second",
            ));
        }
        Ok(Self {
            figure,
            frames,
            fps,
            change,
        })
    }

    /// The figure as it is at frame `index`.
    pub fn figure(&self, index: usize) -> Result<Figure> {
        let mut figure = self.figure.clone();
        let progress = if self.frames > 1 {
            index as f64 / (self.frames - 1) as f64
        } else {
            0.0
        };
        (self.change)(
            &mut figure,
            Frame {
                index,
                count: self.frames,
                progress,
                seconds: index as f64 / self.fps,
            },
        )?;
        Ok(figure)
    }

    /// All frames as shapes, with axes that stand still: see [`frames`].
    pub fn scenes(&self) -> Result<Vec<Scene>> {
        Ok(frames(
            &(0..self.frames)
                .map(|i| self.figure(i))
                .collect::<Result<Vec<_>>>()?,
        ))
    }

    /// Writes an animated PNG, which browsers play.
    pub fn save(&self, path: impl AsRef<FilePath>) -> Result<()> {
        let dpi = self.figure.dpi;
        let images = self
            .scenes()?
            .iter()
            .map(|scene| scene.to_image(dpi))
            .collect::<Result<Vec<_>>>()?;
        Ok(std::fs::write(
            path,
            write_png(&images, dpi, Some(1.0 / self.fps))?,
        )?)
    }
}

/// Figures that follow each other, as shapes in the style of the first. The axes hold the data of all of them and have the same
/// place on every page, so they stand still while the data moves. Limits that were set are each figure's own.
pub fn frames(figures: &[Figure]) -> Vec<Scene> {
    let Some(style) = figures.first().map(|f| &f.style) else {
        return Vec::new();
    };
    let limits = layout::limits_of_all(figures, style);
    let pages: Vec<_> = figures
        .iter()
        .zip(&limits)
        .map(|(figure, limits)| (figure, &limits[..]))
        .collect();
    layout::scenes(&pages, style)
}
