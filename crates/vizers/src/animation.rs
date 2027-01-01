//! A figure as a function of time, and its way into a file.

use std::borrow::Cow;
use std::collections::HashMap;
use std::path::Path as FilePath;

use rayon::prelude::*;

use crate::backend::film::Setup;
use crate::backend::{Format, base64};
use crate::color::Color;
use crate::easing::Easing;
use crate::error::{Error, Result};
use crate::figure::Figure;
use crate::layout::{self, Limits};
use crate::scene::Scene;
use crate::space::View;
use crate::tween::{Passage, mix};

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
        if frames == 0 {
            return Err(Error::value("an animation needs at least one frame"));
        }
        check_fps(fps)?;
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

    fn figures(&self) -> Result<Vec<Figure>> {
        (0..self.frames).map(|i| self.figure(i)).collect()
    }

    /// All frames as figures, each with the seconds that it is shown. They are for a [`Viewer`](crate::Viewer).
    pub fn timed(&self) -> Result<Vec<(Figure, f64)>> {
        let figures = self.figures()?.into_iter();
        Ok(figures.map(|f| (f, 1.0 / self.fps)).collect())
    }

    /// All frames as shapes, with axes that stand still: see [`frames`].
    pub fn scenes(&self) -> Result<Vec<Scene>> {
        Ok(frames(&self.figures()?))
    }

    /// The same, with what a file needs to know.
    pub fn film(&self) -> Result<Film> {
        Film::new(&self.figures()?, self.fps)
    }

    /// Writes a file of the kind that its name ends in: see [`Format`].
    pub fn save(&self, path: impl AsRef<FilePath>) -> Result<()> {
        self.film()?.save(path)
    }
}

/// States of a figure that go over into each other. Data, colours, limits and the camera move; words change half way.
///
/// The artists of a chart are matched by their order. One that is of another kind in the next state, or is not there, fades.
#[derive(Clone, Debug)]
pub struct Transition {
    pub states: Vec<Figure>,
    /// How long it takes from one state to the next.
    pub seconds: f64,
    /// How long each state stands still.
    pub hold: f64,
    pub easing: Easing,
    pub fps: f64,
}

impl Transition {
    /// 0.8 seconds from one state to the next and one second in each, 25 frames a second.
    pub fn new(states: Vec<Figure>) -> Self {
        Self {
            states,
            seconds: 0.8,
            hold: 1.0,
            easing: Easing::default(),
            fps: 25.0,
        }
    }

    /// All frames with the limits of their charts and the seconds that they are shown.
    fn shots(&self) -> Result<Vec<(Figure, Vec<Limits>, f64)>> {
        check_fps(self.fps)?;
        for (what, v) in [("seconds", self.seconds), ("hold", self.hold)] {
            if !(v.is_finite() && v >= 0.0) {
                return Err(Error::value(format!(
                    "{what} is a number that is not negative"
                )));
            }
        }
        let states = with_same_shades(&self.states);
        let first = states
            .first()
            .ok_or_else(|| Error::value("a transition needs at least one state"))?;
        let style = &first.style;
        // Everything in between is between the states, so their limits hold for it too.
        let limits = layout::limits_of_all(&states, style);
        let steps = (self.seconds * self.fps).round().max(1.0) as usize;

        let mut shots: Vec<(Figure, Vec<Limits>, f64)> = Vec::new();
        for (i, state) in states.iter().enumerate() {
            if i > 0 {
                let way = Passage::new(&states[i - 1], state);
                shots.par_extend((1..steps).into_par_iter().map(|k| {
                    let t = self.easing.at(k as f64 / steps as f64);
                    let limits = between(&limits[i - 1], &limits[i], t);
                    (way.at(t, style), limits, 1.0 / self.fps)
                }));
            }
            let still = self.hold.max(1.0 / self.fps);
            shots.push((state.clone(), limits[i].clone(), still));
        }
        Ok(shots)
    }

    /// All frames as figures, each with the seconds that it is shown. They are for a [`Viewer`](crate::Viewer).
    pub fn timed(&self) -> Result<Vec<(Figure, f64)>> {
        let shots = self.shots()?.into_iter();
        Ok(shots
            .map(|(mut figure, limits, seconds)| {
                for (ax, limits) in figure.axes.iter_mut().zip(limits) {
                    for (i, (a, b)) in limits.ends.into_iter().enumerate() {
                        if i < 2 || ax.view != View::Flat {
                            ax.axis_mut(i).set_limits(Some(a), Some(b));
                        }
                    }
                }
                (figure, seconds)
            })
            .collect())
    }

    /// Its frames.
    pub fn film(&self) -> Result<Film> {
        let shots = self.shots()?;
        let first = &self.states[0];
        let style = &first.style;
        let pages: Vec<_> = shots.iter().map(|s| (&s.0, &s.1[..])).collect();
        let scenes = layout::scenes(&pages, style);
        Ok(Film {
            shots: scenes.into_iter().zip(shots.iter().map(|s| s.2)).collect(),
            fps: self.fps,
            dpi: first.dpi,
            paper: style.paper,
            repeat: true,
        })
    }

    /// Writes a file of the kind that its name ends in: see [`Format`].
    pub fn save(&self, path: impl AsRef<FilePath>) -> Result<()> {
        self.film()?.save(path)
    }
}

/// The limits of every chart on their way. A chart that is only on one side has its own.
fn between(a: &[Limits], b: &[Limits], t: f64) -> Vec<Limits> {
    let longer = if a.len() > b.len() { a } else { b };
    let mut all = longer.to_vec();
    for (limits, (a, b)) in all.iter_mut().zip(a.iter().zip(b)) {
        for (end, (a, b)) in limits.ends.iter_mut().zip(a.ends.iter().zip(b.ends)) {
            if *a != b {
                *end = (mix(a.0, b.0, t), mix(a.1, b.1, t));
            }
        }
    }
    all
}

fn check_fps(fps: f64) -> Result<()> {
    if fps.is_finite() && (0.01..=1000.0).contains(&fps) {
        return Ok(());
    }
    Err(Error::value(
        "the frames per second are a number from 0.01 to 1000",
    ))
}

/// Scenes that follow each other, each for its time, and how to write them.
#[derive(Clone, Debug)]
pub struct Film {
    /// Each with the seconds that it is shown.
    pub shots: Vec<(Scene, f64)>,
    /// The beat of a video, and a limit for a GIF.
    pub fps: f64,
    /// Pixels per inch.
    pub dpi: f64,
    /// The colour of the slide. A video has it for a background, since it can't be transparent. A GIF blends smooth edges with
    /// it, since its pixels are transparent or not.
    pub paper: Color,
    /// Whether it starts again at the end. Of the videos it is the player that decides.
    pub repeat: bool,
}

impl Film {
    /// Figures that follow each other, `fps` of them in a second, with axes that stand still.
    pub fn new(figures: &[Figure], fps: f64) -> Result<Self> {
        check_fps(fps)?;
        let first = figures
            .first()
            .ok_or_else(|| Error::value("an animation needs at least one frame"))?;
        Ok(Self {
            shots: frames(figures)
                .into_iter()
                .map(|scene| (scene, 1.0 / fps))
                .collect(),
            fps,
            dpi: first.dpi,
            paper: first.style.paper,
            repeat: true,
        })
    }

    /// Gives every frame this background in place of a transparent one.
    pub fn background(&mut self, color: Color) -> &mut Self {
        self.paper = color;
        for (scene, _) in &mut self.shots {
            scene.background = Some(color);
        }
        self
    }

    /// Shows the last frame for so many seconds more.
    pub fn rest(&mut self, seconds: f64) -> &mut Self {
        if let Some(last) = self.shots.last_mut() {
            last.1 += seconds.max(0.0);
        }
        self
    }

    /// The bytes of a file.
    pub fn to_bytes(&self, format: Format) -> Result<Vec<u8>> {
        let mut writer = None;
        // As many pictures at once as there are processors, so that a long film does not fill the memory.
        for shots in self.shots.chunks(2 * rayon::current_num_threads()) {
            let images = shots
                .par_iter()
                .map(|(scene, _)| scene.to_image(self.dpi))
                .collect::<Result<Vec<_>>>()?;
            for (image, (_, seconds)) in images.iter().zip(shots) {
                let writer = match &mut writer {
                    Some(writer) => writer,
                    None => writer.insert(format.writer(Setup {
                        size: (image.width, image.height),
                        dpi: self.dpi,
                        fps: self.fps,
                        repeat: self.repeat,
                        paper: self.paper,
                    })?),
                };
                writer.push(image, *seconds)?;
            }
        }
        writer
            .ok_or_else(|| Error::value("there are no frames"))?
            .finish()
    }

    /// Writes a file of the kind that its name ends in: see [`Format`].
    pub fn save(&self, path: impl AsRef<FilePath>) -> Result<()> {
        let path = path.as_ref();
        Ok(std::fs::write(path, self.to_bytes(Format::of(path)?)?)?)
    }
}

impl Film {
    /// A piece of HTML with an `.mp4` in it, for a page that has the buttons of the browser.
    pub fn to_html5_video(&self) -> Result<String> {
        let (w, h) = self
            .shots
            .first()
            .map_or((0.0, 0.0), |(s, _)| (s.width, s.height));
        let css = |points: f64| (points * 96.0 / 72.0).round();
        Ok(format!(
            "<video width=\"{}\" height=\"{}\" controls autoplay muted playsinline{}>\n\
             <source type=\"video/mp4\" src=\"data:video/mp4;base64,{}\">\n</video>\n",
            css(w),
            css(h),
            if self.repeat { " loop" } else { "" },
            base64(&self.to_bytes(Format::Mp4)?),
        ))
    }
}

/// Figures whose colours for numbers hold the data of all of them, as their axes do: a colour is the same number in each.
fn with_same_shades(figures: &[Figure]) -> Cow<'_, [Figure]> {
    let mut all: HashMap<(usize, usize), (f64, f64)> = HashMap::new();
    let mut differ = false;
    for figure in figures {
        for (i, ax) in figure.axes.iter().enumerate() {
            for (k, artist) in ax.artists.iter().enumerate() {
                let Some(own) = artist.shades_end() else {
                    continue;
                };
                let ends = all.entry((i, k)).or_insert(own);
                differ |= *ends != own;
                *ends = (ends.0.min(own.0), ends.1.max(own.1));
            }
        }
    }
    if !differ {
        return Cow::Borrowed(figures);
    }
    let mut figures = figures.to_vec();
    for figure in &mut figures {
        for (i, ax) in figure.axes.iter_mut().enumerate() {
            for (k, artist) in ax.artists.iter_mut().enumerate() {
                if let (Some(_), Some(ends)) = (artist.shades_end(), all.get(&(i, k))) {
                    artist.end_shades(*ends);
                }
            }
        }
    }
    Cow::Owned(figures)
}

/// Figures that follow each other, as shapes in the style of the first. The axes hold the data of all of them and have the same
/// place on every page, so they stand still while the data moves, and colours for numbers hold all data too. Limits that were set
/// are each figure's own.
pub fn frames(figures: &[Figure]) -> Vec<Scene> {
    let figures = &with_same_shades(figures)[..];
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::artists::Shaded;
    use crate::matrix::Matrix;
    use crate::norm::Norm;
    use crate::style::Style;

    const STYLES: [&str; 4] = ["simple", "dark", "mono", "minimal"];

    /// The words on a page with the place of each.
    fn words(scene: &Scene) -> Vec<(String, String)> {
        let written = scene.shapes.iter().filter_map(|s| {
            let text = s.text.clone()?;
            Some((text, format!("{:?}", s.path.0.first())))
        });
        written.collect()
    }

    #[test]
    fn axes_stand_still_in_every_style() {
        for style in STYLES {
            let mut figure = Figure::subplots(1, 2);
            figure.style = Style::named(style).unwrap();
            let names = ["перший", "другий", "третій"];
            figure.ax(0).bar(names, [0.0; 3]).unwrap();
            figure.ax(0).title = "Зростання".into();
            figure.ax(0).y.label = "гривень".into();
            figure
                .ax(1)
                .plot(Vec::<f64>::new(), Vec::<f64>::new())
                .unwrap()
                .label("шлях");
            figure.ax(1).legend();
            let film = Animation::new(figure, 9, 25.0, |figure, frame| {
                let p = frame.progress;
                let bars: &mut crate::Bars = figure.ax(0).artist(0).unwrap();
                bars.height = vec![900.0 * p, 12000.0 * p, -40.0 * p];
                let n = frame.index * 3;
                let x: Vec<f64> = (0..n).map(|i| i as f64).collect();
                let y = x.iter().map(|v| v * v).collect();
                figure
                    .ax(1)
                    .artist::<crate::Line>(0)
                    .unwrap()
                    .set_data(x, y)
            })
            .unwrap()
            .film()
            .unwrap();

            // Words that are on all pages are in one place on all of them, and in `simple` those are all words.
            let pages: Vec<_> = film.shots.iter().map(|(scene, _)| words(scene)).collect();
            for (word, place) in &pages[0] {
                // Values on the chart move with it.
                if word.chars().next().is_some_and(char::is_numeric) && style == "minimal" {
                    continue;
                }
                for page in &pages {
                    assert!(
                        page.contains(&(word.clone(), place.clone())),
                        "{style}: {word} moved"
                    );
                }
            }
            if style != "minimal" {
                assert!(pages.iter().all(|p| p == &pages[0]), "{style}");
            }
        }
    }

    #[test]
    fn a_transition_holds_moves_and_holds() {
        let state = |heights: [i32; 2]| {
            let mut f = Figure::subplots(1, 1);
            f.style = Style::named("minimal").unwrap();
            f.ax(0).bar(["a", "b"], heights).unwrap();
            f
        };
        let film = Transition {
            seconds: 0.4,
            hold: 1.5,
            ..Transition::new(vec![state([10, 40]), state([30, 20]), state([35, 45])])
        }
        .film()
        .unwrap();
        assert_eq!(film.shots.len(), 3 + 2 * 9);
        let times: Vec<f64> = film.shots.iter().map(|s| s.1).collect();
        assert_eq!((times[0], times[1], times[10]), (1.5, 0.04, 1.5));
        // Numbers on the way between whole ones are whole.
        for (scene, _) in &film.shots {
            for (word, _) in words(scene) {
                assert!(
                    word.parse::<i32>().is_ok() || word == "a" || word == "b",
                    "{word}"
                );
            }
        }
    }

    #[test]
    fn a_colour_is_the_same_number_in_every_frame() {
        let figure = |high: f64, max: Option<f64>| {
            let mut f = Figure::subplots(1, 2);
            let z = Matrix::new(2, 2, vec![0.0, high, 1.0, 2.0]).unwrap();
            let heat = f.ax(0).imshow(z.clone()).unwrap();
            heat.set_norm(Norm::linear(None, max)).unwrap();
            f.ax(1).contourf(&[0.0, 1.0], &[0.0, 1.0], z).unwrap();
            f
        };
        let ends = |f: &Figure| {
            let of = |i: usize| f.axes[i].artists[0].shades_end();
            (of(0), of(1).unwrap().1)
        };
        let all = [figure(3.0, None), figure(9.0, None)];
        for f in with_same_shades(&all).iter() {
            assert_eq!(ends(f).0, Some((0.0, 9.0)));
            assert!(ends(f).1 >= 9.0);
        }
        // What was asked for stays.
        let all = [figure(3.0, Some(5.0)), figure(9.0, Some(5.0))];
        for f in with_same_shades(&all).iter() {
            assert_eq!(ends(f).0, Some((0.0, 5.0)));
        }
    }

    #[test]
    fn names_are_as_small_in_every_frame() {
        let figure = |last: &str| {
            let mut f = Figure::subplots(1, 1);
            f.size = (4.6, 3.0);
            let names = ["перший рік", "другий рік", "третій рік", last];
            f.ax(0).bar(names, [1.0, 2.0, 3.0, 4.0]).unwrap();
            f
        };
        let wide = |scene: &Scene| {
            let name = |s: &&crate::Shape| s.text.as_deref() == Some("другий рік");
            let shape = scene.shapes.iter().find(name).unwrap();
            shape.path.bounds().unwrap().w
        };
        let (short, long) = (figure("четвертий"), figure("четвертий рік"));
        let alone = |f: &Figure| wide(&frames(std::slice::from_ref(f))[0]);
        assert!(alone(&long) < alone(&short));
        for page in &frames(&[short, long.clone()]) {
            assert!((wide(page) - alone(&long)).abs() < 1e-9);
        }
    }

    #[test]
    fn limits_that_were_set_glide() {
        let state = |top: f64| {
            let mut f = Figure::subplots(1, 1);
            f.ax(0).plot([0, 1], [0, 1]).unwrap();
            f.ax(0).y.limits = (Some(0.0), Some(top));
            f
        };
        let a = layout::limits_of_all(&[state(10.0), state(30.0)], &Style::simple());
        assert_eq!(between(&a[0], &a[1], 0.5)[0].ends[1], (0.0, 20.0));
    }

    #[test]
    fn files_are_what_their_names_say() {
        let mut figure = Figure::subplots(1, 1);
        figure.size = (1.0, 1.0);
        figure.dpi = 50.0;
        figure.ax(0).bar([1, 2], [1, 2]).unwrap();
        let film = Film::new(&[figure.clone(), figure.clone()], 25.0).unwrap();
        assert!(film.to_bytes(Format::Gif).unwrap().starts_with(b"GIF89a"));
        assert!(film.to_bytes(Format::Apng).unwrap().starts_with(b"\x89PNG"));
        assert!(
            film.to_bytes(Format::Mp4)
                .unwrap()
                .starts_with(b"\0\0\0\x20ftyp")
        );
        assert!(Format::of("a.webp".as_ref()).is_err());
        assert!(Film::new(&[], 25.0).is_err());
        assert!(Film::new(&[figure.clone()], f64::NAN).is_err());
        let fast = Film::new(&[figure], 60.0).unwrap();
        assert!(
            fast.to_bytes(Format::Gif)
                .unwrap_err()
                .to_string()
                .contains("50")
        );
        assert!(Transition::new(Vec::new()).film().is_err());
    }
}
