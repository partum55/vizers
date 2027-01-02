//! Looking at figures on a screen. What a viewer does is in `viewer.rs`, which knows nothing of any system; the windows are in
//! `screen.rs`, which the feature `window` adds.

#[cfg(feature = "window")]
mod screen;
mod viewer;

#[cfg(feature = "window")]
pub use screen::Screen;
pub use viewer::{Act, Button, Did, Event, Key, Viewer};
