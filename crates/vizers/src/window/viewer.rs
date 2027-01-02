//! A figure that can be moved, zoomed and turned. It gets what the mouse and the keys do and gives pictures, so that any window
//! can have it, and tests need none.

use crate::axes::Axes;
use crate::backend::Image;
use crate::color::Color;
use crate::error::{Error, Result};
use crate::figure::Figure;
use crate::geom::{Path, Point, Rect};
use crate::layout::{self, Limits};
use crate::scene::{Scene, Shape, Stroke};
use crate::space::{Camera, View};
use crate::text::{self, Weight};
use crate::ticks::dates;

/// How much nearer one step of the wheel comes.
const STEP: f64 = 0.85;
/// How far from a chart, in points, its numbers still take the wheel.
const BESIDE: f64 = 45.0;
/// What the keys and the mouse do.
const HELP: &str = "drag: move or turn    wheel: zoom    right drag: zoom to a box    backspace: back    h: as it was\n\
    g: grid    s: save    f: full screen    space: stop or play    q: close    F1: this help";

/// Which button of the mouse.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Left,
    Right,
}

/// A key that does something. They are those of matplotlib's windows where it has them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    /// `h`, `r` or Home: everything as the figure has it.
    Home,
    /// `c`, the left arrow or Backspace: the view before this one.
    Back,
    /// `v` or the right arrow: what was taken back.
    Forward,
    /// `g`: lines behind the chart under the pointer, or none.
    Grid,
    /// `s`: writes a file.
    Save,
    /// `f`.
    Fullscreen,
    /// Space: stops an animation, or lets it go on.
    Play,
    /// `q`, Ctrl+W or Escape.
    Close,
    /// F1 or `?`.
    Help,
}

impl Key {
    /// By its letter, or by the name that the key has: `"Escape"`, `"ArrowLeft"`, `"Backspace"`, `"Home"`, `"F1"`.
    pub fn named(name: &str) -> Option<Self> {
        Some(match name {
            "h" | "r" | "Home" => Self::Home,
            "c" | "ArrowLeft" | "Backspace" => Self::Back,
            "v" | "ArrowRight" => Self::Forward,
            "g" => Self::Grid,
            "s" => Self::Save,
            "f" => Self::Fullscreen,
            " " | "Space" => Self::Play,
            "q" | "Escape" => Self::Close,
            "F1" | "?" => Self::Help,
            _ => return None,
        })
    }
}

/// What the window has to do itself after a key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Nothing,
    Save,
    Fullscreen,
    Close,
}

/// Something that a person did in a window.
#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    pub what: Did,
    /// Where the pointer was, in points from the left lower corner of the page.
    pub at: Option<(f64, f64)>,
    /// The chart that it was in, and the values of its axes there.
    pub on: Option<(usize, f64, f64)>,
}

/// See [`Event`].
#[derive(Clone, Debug, PartialEq)]
pub enum Did {
    /// 1 is the left button, 2 the middle one and 3 the right one.
    Press(u8),
    Release(u8),
    Move,
    /// So many steps, up if they are over zero.
    Scroll(f64),
    /// A key by its name, such as `a`, `enter` or `ctrl+left`.
    KeyDown(String),
    KeyUp(String),
}

/// What was changed in one chart by looking at it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Look {
    ends: [Option<(f64, f64)>; 3],
    camera: Option<Camera>,
    grid: Option<bool>,
}

/// What the mouse does while a button is down.
#[derive(Clone, Debug)]
struct Drag {
    button: Button,
    chart: usize,
    /// Along which axes.
    axes: [bool; 2],
    from: Point,
    rect: Rect,
    /// Of the charts that it moves: several where they lie over each other.
    limits: Vec<(usize, Rect, Limits)>,
    camera: Option<Camera>,
    moved: bool,
}

/// What is known once the figure is laid out.
#[derive(Clone, Debug)]
struct Laid {
    scenes: Vec<Scene>,
    places: Vec<Rect>,
    limits: Vec<Limits>,
}

/// A figure on a screen, or the frames of one that moves, and how it is looked at.
///
/// Places are in pixels from the left top corner of the window.
#[derive(Clone, Debug)]
pub struct Viewer {
    frames: Vec<Figure>,
    /// How long each frame is shown.
    seconds: Vec<f64>,
    repeat: bool,
    frame: usize,
    /// How long the frame is shown by now.
    shown: f64,
    playing: bool,
    size: (u32, u32),
    /// Pixels per inch.
    dpi: f64,
    looks: Vec<Look>,
    past: Vec<Vec<Look>>,
    future: Vec<Vec<Look>>,
    /// The chart that the wheel turned over last, so that many steps are one to go back.
    wheel: Option<usize>,
    pointer: Option<Point>,
    drag: Option<Drag>,
    laid: Option<Laid>,
    /// The frame as pixels, without what the pointer says.
    picture: Option<Image>,
    help: bool,
    note: Option<String>,
    /// What was done since it was asked for last, if anybody wants to know.
    events: Option<Vec<Event>>,
}

impl Viewer {
    /// A view of a figure as it is, with so many pixels per inch of the screen. Its window is as large as the figure.
    pub fn new(figure: Figure, dpi: f64) -> Self {
        let (w, h) = figure.size;
        let pixels = |inches: f64| (inches * dpi).round().clamp(1.0, 16_000.0) as u32;
        Self {
            looks: vec![Look::default(); figure.axes.len()],
            frames: vec![figure],
            seconds: vec![0.0],
            repeat: false,
            frame: 0,
            shown: 0.0,
            playing: false,
            size: (pixels(w), pixels(h)),
            dpi,
            past: Vec::new(),
            future: Vec::new(),
            wheel: None,
            pointer: None,
            drag: None,
            laid: None,
            picture: None,
            help: false,
            note: None,
            events: None,
        }
    }

    /// A view of figures that follow each other, each for its seconds.
    pub fn film(frames: Vec<(Figure, f64)>, repeat: bool, dpi: f64) -> Result<Self> {
        let first = frames
            .first()
            .ok_or_else(|| Error::value("an animation needs at least one frame"))?;
        let mut viewer = Self::new(first.0.clone(), dpi);
        viewer.looks =
            vec![Look::default(); frames.iter().map(|f| f.0.axes.len()).max().unwrap_or(0)];
        (viewer.frames, viewer.seconds) = frames.into_iter().unzip();
        viewer.repeat = repeat;
        viewer.playing = viewer.frames.len() > 1;
        Ok(viewer)
    }

    /// Takes the figure as it is now, and looks at it as before.
    pub fn update(&mut self, figure: Figure) {
        self.looks.resize(figure.axes.len(), Look::default());
        self.past.clear();
        self.future.clear();
        self.frames = vec![figure];
        self.seconds = vec![0.0];
        (self.frame, self.shown, self.playing) = (0, 0.0, false);
        self.changed();
    }

    /// The figure with what was changed by looking at it: the limits, the cameras and the grids.
    pub fn figure(&self) -> Figure {
        self.looked(self.frame)
    }

    /// The size of the window in pixels.
    pub fn size(&self) -> (u32, u32) {
        self.size
    }

    /// The window has another size: the figure is laid out anew, with letters as large as before.
    pub fn resize(&mut self, size: (u32, u32), dpi: f64) {
        let size = (size.0.max(1), size.1.max(1));
        if (self.size, self.dpi) != (size, dpi) {
            (self.size, self.dpi) = (size, dpi);
            self.changed();
        }
    }

    /// Keeps what is done in the window for [`take_events`](Self::take_events), or no longer.
    pub fn listen(&mut self, on: bool) {
        match on {
            true => drop(self.events.get_or_insert_default()),
            false => self.events = None,
        }
    }

    /// What was done since this was asked last.
    pub fn take_events(&mut self) -> Vec<Event> {
        self.events.as_mut().map(std::mem::take).unwrap_or_default()
    }

    /// Something was done where the pointer is.
    pub fn did(&mut self, what: Did) {
        // Of many moves in a row only the last one matters.
        match self.events.as_mut() {
            None => return,
            Some(all) if what == Did::Move && all.last().is_some_and(|e| e.what == Did::Move) => {
                all.pop();
            }
            Some(_) => {}
        }
        let high = f64::from(self.size.1) * 72.0 / self.dpi;
        let on = self.pointer.and_then(|p| {
            let (charts, [true, true]) = self.hit(p)? else {
                return None;
            };
            let chart = *charts.first()?;
            let laid = self.laid();
            let r = laid.places[chart];
            let (x, y) = ((p.x - r.x) / r.w, (r.bottom() - p.y) / r.h);
            let value = |axis, unit| laid.limits[chart].value(axis, unit);
            Some((chart, value(0, x), value(1, y)))
        });
        let at = self.pointer.map(|p| (p.x, high - p.y));
        if let Some(all) = &mut self.events {
            all.push(Event { what, at, on });
        }
    }

    fn changed(&mut self) {
        self.laid = None;
        self.picture = None;
    }

    /// A frame as it is looked at, as large as the window.
    fn looked(&self, frame: usize) -> Figure {
        let mut figure = self.frames[frame].clone();
        for (ax, look) in figure.axes.iter_mut().zip(&self.looks) {
            for (i, ends) in look.ends.iter().enumerate() {
                if let Some((a, b)) = *ends {
                    ax.axis_mut(i).set_limits(Some(a), Some(b));
                }
            }
            if let Some(camera) = look.camera {
                ax.view = View::Orbit(camera);
            }
            if let Some(grid) = look.grid {
                (ax.x.grid, ax.y.grid, ax.z.grid) = (Some(grid), Some(grid), Some(grid));
            }
        }
        figure
    }

    fn laid(&mut self) -> &Laid {
        if self.laid.is_none() {
            let inches = |pixels: u32| f64::from(pixels) / self.dpi;
            let figures: Vec<Figure> = (0..self.frames.len())
                .map(|i| Figure {
                    size: (inches(self.size.0), inches(self.size.1)),
                    ..self.looked(i)
                })
                .collect();
            let style = &figures[0].style;
            let limits = layout::limits_of_all(&figures, style);
            let pages: Vec<_> = figures
                .iter()
                .zip(&limits)
                .map(|(f, l)| (f, &l[..]))
                .collect();
            self.laid = Some(Laid {
                scenes: layout::scenes(&pages, style),
                places: layout::places(&figures[0], &limits[0], style),
                limits: limits[0].clone(),
            });
        }
        self.laid.as_ref().expect("it was just made")
    }

    fn point(&self, (x, y): (f64, f64)) -> Point {
        Point::new(x * 72.0 / self.dpi, y * 72.0 / self.dpi)
    }

    /// The chart at a point of the page, and which of its axes the point is about: both inside, and one beside its numbers.
    ///
    /// Inside there may be several that don't lie over each other on purpose. The one on top is first, and the others follow as
    /// far as what the pointer does goes on to them.
    fn hit(&mut self, p: Point) -> Option<(Vec<usize>, [bool; 2])> {
        let places = self.laid().places.clone();
        let shown = |i: &usize| {
            let ax: &Axes = &self.frames[0].axes[*i];
            !ax.hidden && !ax.still
        };
        let (mut inside, mut beside) = (Vec::new(), None);
        for i in (0..places.len().min(self.frames[0].axes.len())).filter(shown) {
            let r = places[i];
            let (across, down) = (
                p.x >= r.x && p.x <= r.right(),
                p.y >= r.y && p.y <= r.bottom(),
            );
            if across && down {
                inside.push(i);
            } else if down && self.beside(i, p.x) {
                beside = Some((vec![i], [false, true]));
            } else if across && p.y > r.bottom() && p.y < r.bottom() + BESIDE {
                beside = Some((vec![i], [true, false]));
            }
        }
        if inside.is_empty() {
            return beside;
        }
        let figure = &self.frames[0];
        inside.sort_by(|a, b| figure.axes[*a].zorder.total_cmp(&figure.axes[*b].zorder));
        let mut charts: Vec<usize> = Vec::new();
        for base in inside.into_iter().rev().map(|i| figure.base(i)) {
            let ax = &figure.axes[base];
            if charts.contains(&base) {
                continue;
            }
            if charts.is_empty() || ax.view == View::Flat {
                charts.push(base);
            }
            if ax.view != View::Flat || !ax.forwards.unwrap_or(ax.see_through) {
                break;
            }
        }
        Some((charts, [true, true]))
    }

    /// Whether `x` is where the numbers along `y` of a chart are: at the left, or at the right of one that lies over another.
    fn beside(&self, chart: usize, x: f64) -> bool {
        let Some(r) = self.laid.as_ref().map(|laid| laid.places[chart]) else {
            return false;
        };
        if self.frames[0].axes[chart].over.is_some() {
            x > r.right() && x < r.right() + BESIDE
        } else {
            x < r.x && x > r.x - BESIDE
        }
    }

    /// The charts that move with this one: inside it all that lie over each other, and beside it only the one that the numbers
    /// there belong to. What only shows other units follows by itself.
    fn stack(&self, charts: &[usize], axes: [bool; 2]) -> Vec<usize> {
        if axes != [true; 2] {
            return charts.to_vec();
        }
        let figure = &self.frames[0];
        let own = |i: &usize| {
            let over = &figure.axes[*i].over;
            charts.contains(&figure.base(*i))
                && !figure.axes[*i].still
                && over.as_ref().is_none_or(|o| o.warp.is_none())
        };
        (0..figure.axes.len()).filter(own).collect()
    }

    /// The chart whose limits chart `i` has along an axis.
    fn owner(&self, mut i: usize, axis: usize) -> usize {
        let charts = &self.frames[0].axes;
        for _ in 0..charts.len() {
            match charts[i].share.get(axis).copied().flatten() {
                Some(of) if of < charts.len() => i = of,
                _ => break,
            }
        }
        i
    }

    fn set_ends(&mut self, chart: usize, axis: usize, ends: (f64, f64)) {
        let far = ends.0.is_finite() && ends.1.is_finite();
        // Nearer than that there are no numbers between the ends.
        let apart = (ends.1 - ends.0).abs() > 1e-12 * ends.0.abs().max(ends.1.abs()).max(1e-290);
        if far && apart {
            let owner = self.owner(chart, axis);
            self.looks[owner].ends[axis] = Some(ends);
            self.changed();
        }
    }

    fn remember(&mut self) {
        self.past.push(self.looks.clone());
        self.future.clear();
    }

    /// The pointer went to another place. Returns whether there is something new to draw.
    pub fn pointer_moved(&mut self, x: f64, y: f64) -> bool {
        let p = self.point((x, y));
        self.pointer = Some(p);
        let Some(drag) = self.drag.clone() else {
            return true;
        };
        let by = |r: Rect| ((p.x - drag.from.x) / r.w, (p.y - drag.from.y) / r.h);
        let (dx, dy) = by(drag.rect);
        if !drag.moved {
            if (p.x - drag.from.x).hypot(p.y - drag.from.y) < 2.0 {
                return true;
            }
            self.remember();
            self.wheel = None;
            if let Some(drag) = &mut self.drag {
                drag.moved = true;
            }
        }
        match (drag.button, drag.camera) {
            (Button::Left, Some(camera)) => {
                self.looks[drag.chart].camera = Some(Camera {
                    azimuth: (camera.azimuth - 180.0 * dx + 180.0).rem_euclid(360.0) - 180.0,
                    elevation: (camera.elevation + 180.0 * dy).clamp(-90.0, 90.0),
                    ..camera
                });
                self.changed();
            }
            (Button::Left, None) => {
                for (chart, rect, limits) in &drag.limits {
                    let (dx, dy) = by(*rect);
                    for (axis, by) in [(0, -dx), (1, dy)] {
                        if drag.axes[axis] {
                            let at = |unit| limits.value(axis, unit);
                            self.set_ends(*chart, axis, (at(by), at(1.0 + by)));
                        }
                    }
                }
            }
            (Button::Right, _) => {}
        }
        true
    }

    /// The pointer left the window.
    pub fn pointer_left(&mut self) {
        self.pointer = None;
    }

    pub fn pressed(&mut self, button: Button) {
        self.note = None;
        let Some(from) = self.pointer else {
            return;
        };
        let Some((charts, axes)) = self.hit(from) else {
            return;
        };
        let chart = charts[0];
        let laid = self.laid();
        let (places, all) = (laid.places.clone(), laid.limits.clone());
        let rect = places[chart];
        let moved = self.stack(&charts, axes).into_iter();
        let limits = moved.map(|i| (i, places[i], all[i].clone())).collect();
        let camera = match self.figure().axes[chart].view {
            View::Flat => None,
            View::Orbit(camera) => Some(camera),
            View::Polar(_) => return,
        };
        if button == Button::Right && camera.is_some() {
            return;
        }
        self.drag = Some(Drag {
            button,
            chart,
            axes,
            from,
            rect,
            limits,
            camera,
            moved: false,
        });
    }

    /// The button is up again. A box that was drawn becomes all that the chart shows.
    pub fn released(&mut self) {
        let Some(drag) = self.drag.take() else {
            return;
        };
        let (Button::Right, true, Some(to)) = (drag.button, drag.moved, self.pointer) else {
            return;
        };
        let a = drag.from;
        for (chart, r, limits) in &drag.limits {
            let across = |x: f64| ((x - r.x) / r.w).clamp(0.0, 1.0);
            let up = |y: f64| ((r.bottom() - y) / r.h).clamp(0.0, 1.0);
            let sides = [(across(a.x), across(to.x)), (up(a.y), up(to.y))];
            for (axis, (u, v)) in sides.into_iter().enumerate() {
                if drag.axes[axis] && (u - v).abs() > 0.01 {
                    let at = |unit| limits.value(axis, unit);
                    self.set_ends(*chart, axis, (at(u.min(v)), at(u.max(v))));
                }
            }
        }
    }

    /// The wheel was turned by so many steps: up comes nearer to what is under the pointer.
    pub fn scrolled(&mut self, steps: f64) {
        let Some(p) = self.pointer.filter(|_| steps != 0.0 && steps.is_finite()) else {
            return;
        };
        let Some((charts, axes)) = self.hit(p) else {
            return;
        };
        let chart = charts[0];
        if self.wheel != Some(chart) {
            self.remember();
            self.wheel = Some(chart);
        }
        let laid = self.laid();
        let (places, limits) = (laid.places.clone(), laid.limits.clone());
        let part = STEP.powf(steps.clamp(-10.0, 10.0));
        let view = self.frames[0].axes[chart].view;
        let flat = view == View::Flat;
        let round = matches!(view, View::Polar(_));
        let at = |r: Rect| {
            if round {
                [0.0; 3] // the middle stays in the middle
            } else if flat {
                [(p.x - r.x) / r.w, (r.bottom() - p.y) / r.h, 0.5]
            } else {
                [0.5; 3]
            }
        };
        let wanted = if round {
            [false, true, false]
        } else {
            [axes[0] || !flat, axes[1] || !flat, !flat]
        };
        for chart in self.stack(&charts, axes) {
            let at = at(places[chart]);
            for axis in (0..3).filter(|i| wanted[*i]) {
                let end =
                    |unit: f64| limits[chart].value(axis, at[axis] + (unit - at[axis]) * part);
                self.set_ends(chart, axis, (end(0.0), end(1.0)));
            }
        }
    }

    /// A key was pressed. Returns what is left for the window to do.
    pub fn key(&mut self, key: Key) -> Act {
        self.wheel = None;
        self.note = None;
        match key {
            Key::Home => {
                let plain = vec![Look::default(); self.looks.len()];
                if self.looks != plain {
                    self.remember();
                    self.looks = plain;
                    self.changed();
                }
            }
            Key::Back => {
                if let Some(looks) = self.past.pop() {
                    self.future.push(std::mem::replace(&mut self.looks, looks));
                    self.changed();
                }
            }
            Key::Forward => {
                if let Some(looks) = self.future.pop() {
                    self.past.push(std::mem::replace(&mut self.looks, looks));
                    self.changed();
                }
            }
            Key::Grid => {
                let hit = self.pointer.and_then(|p| self.hit(p));
                let hit = hit.map(|(charts, axes)| (charts[0], axes));
                if let Some((chart, _)) = hit.or((self.looks.len() == 1).then_some((0, [true; 2])))
                {
                    self.remember();
                    let ax = &self.frames[0].axes[chart];
                    let usual = ax.x.grid.unwrap_or(self.frames[0].style.grid.is_some());
                    let now = self.looks[chart].grid.unwrap_or(usual);
                    self.looks[chart].grid = Some(!now);
                    self.changed();
                }
            }
            Key::Play => self.playing = self.frames.len() > 1 && !self.playing,
            Key::Help => self.help = !self.help,
            Key::Save => return Act::Save,
            Key::Fullscreen => return Act::Fullscreen,
            Key::Close => return Act::Close,
        }
        Act::Nothing
    }

    /// Writes something in a corner until the next key or press.
    pub fn say(&mut self, words: impl Into<String>) {
        self.note = Some(words.into());
    }

    /// Stops the frames, or lets them go on.
    pub fn play(&mut self, on: bool) {
        self.playing = on && self.frames.len() > 1;
    }

    /// The seconds until the next frame, or `None` if nothing moves by itself.
    pub fn next_in(&self) -> Option<f64> {
        let last = self.frame + 1 == self.frames.len() && !self.repeat;
        (self.playing && !last).then(|| (self.seconds[self.frame] - self.shown).max(0.0))
    }

    /// So many seconds went by. Returns whether another frame is there.
    pub fn tick(&mut self, seconds: f64) -> bool {
        let before = self.frame;
        self.shown += seconds.max(0.0);
        // A slow computer leaves frames out, and never more than all of them.
        for _ in 0..self.frames.len() {
            let Some(0.0) = self.next_in() else {
                break;
            };
            self.shown = (self.shown - self.seconds[self.frame]).max(0.0);
            self.frame = (self.frame + 1) % self.frames.len();
        }
        if self.frame != before {
            self.picture = None;
        }
        self.frame != before
    }

    /// What the window shows, without transparent pixels.
    pub fn image(&mut self) -> Result<Image> {
        if self.picture.is_none() {
            let (frame, dpi) = (self.frame, self.dpi);
            let mut scene = self.laid().scenes[frame].clone();
            scene.background = Some(
                scene
                    .background
                    .map_or(scene.paper, |c| c.over(scene.paper)),
            );
            self.picture = Some(scene.to_image(dpi)?);
        }
        let over = self.over().to_image(self.dpi)?;
        let mut image = self.picture.clone().expect("it was just made");
        let (pixels, _) = image.pixels.as_chunks_mut::<4>();
        for (under, [r, g, b, a]) in pixels.iter_mut().zip(over.pixels.as_chunks::<4>().0) {
            if *a > 0 {
                let [ur, ug, ub, _] = *under;
                let below = Color {
                    r: ur,
                    g: ug,
                    b: ub,
                    a: 255,
                };
                let (r, g, b, a) = (*r, *g, *b, *a);
                let c = Color { r, g, b, a }.over(below);
                *under = [c.r, c.g, c.b, 255];
            }
        }
        Ok(image)
    }

    /// What the pointer is at, in words.
    fn place(&mut self) -> Option<String> {
        let p = self.pointer?;
        let (charts, axes) = self.hit(p)?;
        let chart = charts[0];
        if let View::Orbit(camera) = self.figure().axes[chart].view {
            let (up, round) = (camera.elevation, camera.azimuth);
            return Some(format!("elev = {up:.0}°    azim = {round:.0}°").replace('-', "\u{2212}"));
        }
        if matches!(self.figure().axes[chart].view, View::Polar(_)) {
            return None;
        }
        let ax = &self.frames[self.frame].axes[chart];
        let names = [ax.x.names.clone(), ax.y.names.clone()];
        let laid = self.laid();
        let (r, limits) = (laid.places[chart], laid.limits[chart].clone());
        let units = [(p.x - r.x) / r.w, (r.bottom() - p.y) / r.h];
        let word = |i: usize| {
            let (v, near) = (
                limits.value(i, units[i]),
                limits.value(i, units[i] + 1.0 / 400.0),
            );
            if let Some(calendar) = limits.dates(i) {
                let (lo, hi) = limits.ends[i];
                return dates::one(v, (hi - lo).abs(), calendar);
            }
            let name = names[i].get(v.round().max(0.0) as usize);
            name.cloned().unwrap_or_else(|| number(v, (near - v).abs()))
        };
        let parts = [("x", 0), ("y", 1)];
        let parts = parts.iter().filter(|(_, i)| axes[*i]);
        Some(
            parts
                .map(|(name, i)| format!("{name} = {}", word(*i)))
                .collect::<Vec<_>>()
                .join("    "),
        )
    }

    /// What is drawn over the figure: the box that is being drawn, and words in the right upper corner, where figures have the fewest.
    fn over(&mut self) -> Scene {
        let words = match (&self.note, self.help) {
            (_, true) => Some(HELP.to_string()),
            (Some(note), _) => Some(note.clone()),
            _ => self.place(),
        };
        let style = self.frames[0].style.clone();
        let (w, h) = self.size;
        let page = self.point((f64::from(w), f64::from(h)));
        let mut scene = Scene {
            width: page.x,
            height: page.y,
            ..Scene::default()
        };
        if let (Some(drag), Some(to)) = (self.drag.clone(), self.pointer)
            && drag.button == Button::Right
            && drag.moved
        {
            let r = drag.rect;
            let inside = |p: Point| (p.x.clamp(r.x, r.right()), p.y.clamp(r.y, r.bottom()));
            let ((x0, y0), (x1, y1)) = (inside(drag.from), inside(to));
            let (x0, x1) = if drag.axes[0] {
                (x0, x1)
            } else {
                (r.x, r.right())
            };
            let (y0, y1) = if drag.axes[1] {
                (y0, y1)
            } else {
                (r.y, r.bottom())
            };
            let area = Rect::new(x0.min(x1), y0.min(y1), (x1 - x0).abs(), (y1 - y0).abs());
            scene.shapes.push(Shape {
                stroke: Some(Stroke::solid(style.ink.fade(0.7), 1.0)),
                ..Shape::filled(Path::rect(area), style.ink.fade(0.08))
            });
        }
        let Some(words) = words else {
            return scene;
        };
        let size = 9.5;
        let lines: Vec<text::Line> = words
            .split('\n')
            .map(|l| text::line(l, size, Weight::Regular))
            .collect();
        let wide = lines.iter().map(|l| l.width).fold(0.0, f64::max);
        let high = 1.5 * size * lines.len() as f64;
        let plate = Rect::new(page.x - wide - 14.0, 4.0, wide + 10.0, high + 4.0);
        let face = style.paper.fade(0.9);
        scene.shapes.push(Shape::filled(Path::rect(plate), face));
        for (i, line) in lines.iter().enumerate() {
            let base = plate.y + 2.0 + 1.5 * size * (i as f64 + 0.72);
            let at = Point::new(plate.x + 5.0, base);
            scene
                .shapes
                .push(Shape::filled(line.path.clone(), style.muted).moved(1.0, 0.0, at));
        }
        scene
    }
}

/// A number with as many digits as tell two pixels apart.
fn number(v: f64, step: f64) -> String {
    let digits = (-step.max(1e-300).log10().floor()).clamp(0.0, 12.0) as usize;
    if v.abs() >= 1e7 || (v != 0.0 && v.abs() < 1e-4) {
        return format!("{v:.3e}").replace('-', "\u{2212}");
    }
    format!("{v:.digits$}").replace('-', "\u{2212}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::axes::Site;

    fn flat() -> Viewer {
        let mut figure = Figure::subplots(1, 1);
        figure.ax(0).plot([0.0, 10.0], [0.0, 100.0]).unwrap();
        figure.ax(0).set_xlim(0.0, 10.0).set_ylim(0.0, 100.0);
        Viewer::new(figure, 100.0)
    }

    fn ends(viewer: &Viewer, axis: usize) -> (f64, f64) {
        viewer.figure().ends()[0][axis]
    }

    /// The pixel at a place of the chart, in parts of it from its left lower corner.
    fn at(viewer: &mut Viewer, chart: usize, x: f64, y: f64) -> (f64, f64) {
        let r = viewer.laid().places[chart];
        (
            (r.x + x * r.w) * 100.0 / 72.0,
            (r.bottom() - y * r.h) * 100.0 / 72.0,
        )
    }

    fn near(a: (f64, f64), b: (f64, f64)) -> bool {
        (a.0 - b.0).abs() < 1e-6 && (a.1 - b.1).abs() < 1e-6
    }

    #[test]
    fn a_drag_moves_the_chart() {
        let mut v = flat();
        let (from, to) = (at(&mut v, 0, 0.5, 0.5), at(&mut v, 0, 0.3, 0.75));
        v.pointer_moved(from.0, from.1);
        v.pressed(Button::Left);
        v.pointer_moved(to.0, to.1);
        v.released();
        assert!(near(ends(&v, 0), (2.0, 12.0)), "{:?}", ends(&v, 0));
        assert!(near(ends(&v, 1), (-25.0, 75.0)), "{:?}", ends(&v, 1));
        v.key(Key::Back);
        assert!(near(ends(&v, 0), (0.0, 10.0)));
        v.key(Key::Forward);
        assert!(near(ends(&v, 0), (2.0, 12.0)));
        v.key(Key::Home);
        assert!(near(ends(&v, 1), (0.0, 100.0)));
    }

    #[test]
    fn the_wheel_comes_nearer_to_the_pointer() {
        let mut v = flat();
        let p = at(&mut v, 0, 0.25, 0.5);
        v.pointer_moved(p.0, p.1);
        v.scrolled(1.0);
        let (a, b) = ends(&v, 0);
        // What was under the pointer still is.
        assert!((a + 0.25 * (b - a) - 2.5).abs() < 1e-9);
        v.scrolled(1.0);
        let (a, b) = ends(&v, 0);
        assert!((b - a - 10.0 * STEP * STEP).abs() < 1e-9);
        v.key(Key::Back);
        assert!(
            near(ends(&v, 0), (0.0, 10.0)),
            "many steps are one to go back"
        );
        // Beside the numbers of an axis it is only about that axis.
        v.pointer_moved(p.0, p.1 + 1000.0);
        v.scrolled(1.0);
        assert!(near(ends(&v, 0), (0.0, 10.0)));
        let p = at(&mut v, 0, -0.02, 0.5);
        v.pointer_moved(p.0, p.1);
        v.scrolled(1.0);
        assert!(near(ends(&v, 0), (0.0, 10.0)) && !near(ends(&v, 1), (0.0, 100.0)));
    }

    #[test]
    fn a_logarithmic_axis_moves_by_its_powers() {
        let mut figure = Figure::subplots(1, 1);
        figure.ax(0).plot([1.0, 1000.0], [0.0, 1.0]).unwrap();
        figure.ax(0).x.log();
        figure.ax(0).set_xlim(1.0, 1000.0);
        let twin = figure.twin_x(0).unwrap();
        figure.ax(twin).set_ylim(0.0, 10.0);
        figure.ax(0).set_ylim(0.0, 1.0);
        let mut v = Viewer::new(figure, 100.0);
        let (from, to) = (at(&mut v, 0, 0.9, 0.5), at(&mut v, 0, 0.9 - 1.0 / 3.0, 0.6));
        v.pointer_moved(from.0, from.1);
        v.pressed(Button::Left);
        v.pointer_moved(to.0, to.1);
        v.released();
        let (a, b) = ends(&v, 0);
        assert!((a - 10.0).abs() < 1e-6 && (b - 1e4).abs() < 1e-3, "{a} {b}");
        // The chart over it goes along.
        let y = v.figure().ends()[1][1];
        assert!(near(y, (-1.0, 9.0)), "{y:?}");
        // Beside its numbers only that one moves.
        let p = at(&mut v, 0, 1.02, 0.5);
        v.pointer_moved(p.0, p.1);
        v.scrolled(1.0);
        assert!(near(ends(&v, 1), (-0.1, 0.9)));
        assert!(!near(v.figure().ends()[1][1], (-1.0, 9.0)));
    }

    #[test]
    fn a_box_is_all_that_is_shown() {
        let mut v = flat();
        let (from, to) = (at(&mut v, 0, 0.2, 0.9), at(&mut v, 0, 0.6, 0.1));
        v.pointer_moved(from.0, from.1);
        v.pressed(Button::Right);
        v.pointer_moved(to.0, to.1);
        let drawn = v.image().unwrap();
        v.released();
        assert!(near(ends(&v, 0), (2.0, 6.0)) && near(ends(&v, 1), (10.0, 90.0)));
        assert!(v.image().unwrap() != drawn);
        // A click is no box.
        v.pressed(Button::Right);
        v.released();
        assert!(near(ends(&v, 0), (2.0, 6.0)));
    }

    #[test]
    fn charts_with_one_axis_move_together() {
        let mut figure = Figure::subplots(1, 2);
        figure.ax(0).plot([0.0, 1.0], [0.0, 1.0]).unwrap();
        figure.sharex(crate::Share::All);
        let mut v = Viewer::new(figure, 100.0);
        let p = at(&mut v, 1, 0.5, 0.5);
        v.pointer_moved(p.0, p.1);
        v.scrolled(2.0);
        let all = v.figure().ends();
        assert_eq!(all[0][0], all[1][0]);
        assert_ne!(all[0][1], all[1][1]);
    }

    #[test]
    fn a_chart_in_space_turns() {
        let mut figure = Figure::subplots(1, 1);
        figure.ax(0).camera();
        figure
            .ax(0)
            .plot3(vec![0.0, 1.0], vec![0.0, 1.0], vec![0.0, 1.0])
            .unwrap();
        let mut v = Viewer::new(figure, 100.0);
        let before = v.image().unwrap();
        let (from, to) = (at(&mut v, 0, 0.5, 0.5), at(&mut v, 0, 0.75, 0.4));
        v.pointer_moved(from.0, from.1);
        v.pressed(Button::Left);
        v.pointer_moved(to.0, to.1);
        v.released();
        let View::Orbit(camera) = v.figure().axes[0].view else {
            panic!("it is flat");
        };
        assert!((camera.azimuth + 105.0).abs() < 1e-6, "{}", camera.azimuth);
        assert!(
            (camera.elevation - 48.0).abs() < 1e-6,
            "{}",
            camera.elevation
        );
        assert!(v.image().unwrap() != before);
        let high = v.figure().ends()[0][2];
        v.scrolled(1.0);
        let higher = v.figure().ends()[0][2];
        assert!(higher.1 - higher.0 < high.1 - high.0);
    }

    #[test]
    fn a_window_of_another_size_lays_the_figure_out_anew() {
        let mut v = flat();
        assert_eq!(v.size(), (640, 400));
        v.resize((300, 500), 100.0);
        let image = v.image().unwrap();
        assert_eq!((image.width, image.height), (300, 500));
        assert!(image.pixels.as_chunks::<4>().0.iter().all(|p| p[3] == 255));
        v.resize((1, 1), 100.0);
        assert!(v.image().is_ok());
    }

    #[test]
    fn frames_follow_each_other_by_their_time() {
        let frame = |y: f64| {
            let mut figure = Figure::subplots(1, 1);
            figure.ax(0).plot([0.0, 1.0], [0.0, y]).unwrap();
            (figure, 0.1)
        };
        let frames = || (1..=3).map(|i| frame(f64::from(i))).collect::<Vec<_>>();
        let mut v = Viewer::film(frames(), true, 50.0).unwrap();
        assert!((v.next_in().unwrap() - 0.1).abs() < 1e-9);
        let first = v.image().unwrap();
        assert!(!v.tick(0.05) && v.tick(0.06));
        assert!(v.image().unwrap() != first);
        v.tick(0.2);
        assert_eq!(v.frame, 0, "after the last comes the first");
        v.key(Key::Play);
        assert_eq!(v.next_in(), None);
        assert!(!v.tick(1.0));
        let mut once = Viewer::film(frames(), false, 50.0).unwrap();
        once.tick(5.0);
        assert_eq!((once.frame, once.next_in()), (2, None));
        assert!(Viewer::film(Vec::new(), true, 50.0).is_err());
    }

    #[test]
    fn the_pointer_says_where_it_is() {
        let mut v = flat();
        let p = at(&mut v, 0, 0.5, 0.25);
        v.pointer_moved(p.0, p.1);
        assert_eq!(v.place().unwrap(), "x = 5.00    y = 25.0");
        v.pointer_left();
        assert_eq!(v.place(), None);
        assert_eq!(number(-0.00001, 1e-7), "\u{2212}1.000e\u{2212}5");
        assert_eq!(v.key(Key::named("s").unwrap()), Act::Save);
        assert_eq!(v.key(Key::Close), Act::Close);
        assert_eq!(Key::named("z"), None);
    }

    #[test]
    fn an_update_keeps_the_view() {
        let mut v = flat();
        let p = at(&mut v, 0, 0.5, 0.5);
        v.pointer_moved(p.0, p.1);
        v.scrolled(1.0);
        let before = ends(&v, 0);
        let mut figure = Figure::subplots(1, 1);
        figure.ax(0).plot([0.0, 50.0], [0.0, 1.0]).unwrap();
        v.update(figure);
        assert!(near(ends(&v, 0), before));
        v.key(Key::Home);
        assert!(ends(&v, 0).1 > 49.0);
    }

    /// A chart as large as the page and a small one over its left lower corner.
    fn two() -> Figure {
        let mut figure = Figure::subplots(1, 1);
        figure.ax(0).set_xlim(0.0, 10.0).set_ylim(0.0, 10.0);
        let small = figure.add_axes(Site::At(Rect::new(0.2, 0.5, 0.3, 0.3)));
        small.set_xlim(0.0, 1.0).set_ylim(0.0, 1.0);
        figure
    }

    /// Which of them a drag in the middle of the small one moves.
    fn moved(figure: Figure) -> [bool; 2] {
        let mut viewer = Viewer::new(figure, 100.0);
        let before = viewer.figure().ends();
        let (x, y) = at(&mut viewer, 1, 0.5, 0.5);
        viewer.pointer_moved(x, y);
        viewer.pressed(Button::Left);
        viewer.pointer_moved(x + 20.0, y);
        viewer.released();
        let after = viewer.figure().ends();
        [0, 1].map(|i| before[i] != after[i])
    }

    #[test]
    fn the_chart_on_top_keeps_the_pointer_unless_it_lets_go() {
        assert_eq!(moved(two()), [false, true]);
        let mut figure = two();
        figure.ax(1).see_through = true;
        assert_eq!(moved(figure.clone()), [true, true]);
        figure.ax(1).forwards = Some(false);
        assert_eq!(moved(figure), [false, true]);
        let mut figure = two();
        figure.ax(1).still = true;
        assert_eq!(moved(figure), [true, false]);
    }

    #[test]
    fn charts_that_move_together_move_by_as_much_of_the_page() {
        let mut figure = two();
        figure.ax(1).forwards = Some(true);
        let mut viewer = Viewer::new(figure, 100.0);
        let (x, y) = at(&mut viewer, 1, 0.5, 0.5);
        let wide = [0, 1].map(|i| viewer.laid().places[i].w * 100.0 / 72.0);
        viewer.pointer_moved(x, y);
        viewer.pressed(Button::Left);
        viewer.pointer_moved(x - 30.0, y);
        viewer.released();
        let ends = viewer.figure().ends();
        assert!((ends[0][0].0 - 10.0 * 30.0 / wide[0]).abs() < 1e-6);
        assert!((ends[1][0].0 - 30.0 / wide[1]).abs() < 1e-6);
    }
}
