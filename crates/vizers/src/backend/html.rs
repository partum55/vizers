//! A page that plays an animation by itself: a picture for each frame, buttons, and a slider to go through them.

use std::fmt::Write as _;

use super::base64::base64;
use super::film::Film;
use super::raster::{Image, write_png};
use crate::error::Result;

/// What the page does. `frames` are the pictures, `order` is which of them each frame shows and for how many milliseconds.
const SCRIPT: &str = include_str!("player.js");

const LOOK: &str = include_str!("player.css");

/// Collects frames and writes them as one piece of HTML, which needs nothing from the network.
pub struct HtmlWriter {
    dpi: f64,
    repeat: bool,
    size: (u32, u32),
    pictures: Vec<String>,
    /// Which picture each frame shows, and for how many seconds.
    order: Vec<(usize, f64)>,
    last: Option<Image>,
}

impl HtmlWriter {
    pub fn new(size: (u32, u32), dpi: f64, repeat: bool) -> Self {
        Self {
            dpi,
            repeat,
            size,
            pictures: Vec::new(),
            order: Vec::new(),
            last: None,
        }
    }
}

impl Film for HtmlWriter {
    fn push(&mut self, image: &Image, seconds: f64) -> Result<()> {
        if self.last.as_ref() != Some(image) {
            self.pictures.push(base64(&write_png(image, self.dpi)?));
            self.last = Some(image.clone());
        }
        self.order.push((self.pictures.len() - 1, seconds));
        Ok(())
    }

    fn finish(self: Box<Self>) -> Result<Vec<u8>> {
        let (w, h) = self.size;
        // A name that is the same for the same film, so that two of them on a page do not meet.
        let name = self
            .pictures
            .iter()
            .flat_map(|p| p.bytes())
            .fold(0xcbf2_9ce4_8422_2325_u64, |all, b| {
                (all ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
            });
        let order: Vec<String> = self
            .order
            .iter()
            .map(|(i, seconds)| format!("[{i},{}]", (seconds * 1000.0).round()))
            .collect();
        // As many inches as the figure has, and less where there is less room.
        let wide = f64::from(w) * 96.0 / self.dpi;
        let mut out = format!(
            "<div class=\"vizers-player\" id=\"v{name:x}\" style=\"max-width:{wide:.0}px\">\n\
             <style>{LOOK}</style>\n\
             <img alt=\"\" width=\"{w}\" height=\"{h}\">\n\
             <div>\n\
             <button type=\"button\" aria-label=\"play\">\u{25b6}</button>\n\
             <input type=\"range\" min=\"0\" max=\"{}\" value=\"0\" aria-label=\"frame\">\n\
             <label><input type=\"checkbox\"{}>\u{21bb}</label>\n\
             </div>\n\
             <script>\n{SCRIPT}(document.querySelectorAll(\"#v{name:x}:not([data-on])\"), [{}], [",
            self.order.len() - 1,
            if self.repeat { " checked" } else { "" },
            order.join(","),
        );
        for (i, picture) in self.pictures.iter().enumerate() {
            let _ = write!(out, "{}\"{picture}\"", if i > 0 { ",\n" } else { "" });
        }
        out.push_str("]);\n</script>\n</div>\n");
        Ok(out.into_bytes())
    }
}
