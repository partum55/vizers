//! Windows with figures, by winit and softbuffer: X11, Wayland, macOS and Windows, in Rust and without a graphics card.

use std::cell::RefCell;
use std::num::NonZeroU32;
use std::panic::{self, AssertUnwindSafe};
use std::rc::Rc;
use std::time::{Duration, Instant};

use softbuffer::{Context, Surface};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition};
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, OwnedDisplayHandle};
use winit::keyboard::{Key as Pressed, ModifiersState, NamedKey};
use winit::platform::pump_events::EventLoopExtPumpEvents;
use winit::window::{CursorIcon, Fullscreen, Window, WindowId};

use super::viewer::{Act, Button, Did, Event, Key, Viewer};
use crate::animation::{Animation, Frame, Transition};
use crate::error::{Error, Result};
use crate::figure::{Figure, Output};

/// Pixels per inch of a figure on a screen of the usual kind. One with smaller pixels has as many times more.
const DPI: f64 = 100.0;

/// One window.
struct Open {
    /// The number by which the program knows it.
    number: usize,
    title: String,
    window: Rc<Window>,
    surface: Surface<OwnedDisplayHandle, Rc<Window>>,
    viewer: Viewer,
    since: Instant,
}

/// A window that was asked for, and has to wait for the system.
struct Wanted {
    number: usize,
    title: String,
    viewer: Viewer,
}

#[derive(Default)]
struct App {
    context: Option<Context<OwnedDisplayHandle>>,
    open: Vec<Open>,
    wanted: Vec<Wanted>,
    /// Windows that were closed, with the figures as they were looked at.
    closed: Vec<(usize, Figure)>,
    keys: ModifiersState,
    wrong: Option<String>,
}

/// The windows of a program, all in one place: systems have no second one. See [`Screen::with`].
///
/// ```no_run
/// # use std::time::Duration;
/// # fn main() -> vizers::Result<()> {
/// # let figures = [vizers::Figure::new(), vizers::Figure::new()];
/// vizers::Screen::with(|screen| {
///     for (i, figure) in figures.iter().enumerate() {
///         screen.show(i, format!("Figure {i}"), figure);
///     }
///     screen.run()
/// })
/// # }
/// ```
pub struct Screen {
    events: EventLoop<()>,
    app: App,
}

fn wrong(e: impl std::fmt::Display) -> Error {
    Error::value(format!("no window can be opened: {e}"))
}

impl Screen {
    fn new() -> Result<Self> {
        let mut builder = EventLoop::builder();
        // Where the system does not mind, a program may open its windows from any thread.
        #[cfg(target_os = "windows")]
        winit::platform::windows::EventLoopBuilderExtWindows::with_any_thread(&mut builder, true);
        #[cfg(all(unix, not(target_vendor = "apple")))]
        {
            winit::platform::x11::EventLoopBuilderExtX11::with_any_thread(&mut builder, true);
            winit::platform::wayland::EventLoopBuilderExtWayland::with_any_thread(
                &mut builder,
                true,
            );
        }
        // Without the keyboard's library winit does not return, and what is missing is not our user's fault.
        let built = panic::catch_unwind(AssertUnwindSafe(|| builder.build()));
        let missing =
            |_| wrong("a library of the system is missing, on Linux it is libxkbcommon-x11");
        let events = built.map_err(missing)?.map_err(wrong)?;
        let context = Context::new(events.owned_display_handle()).map_err(wrong)?;
        Ok(Self {
            events,
            app: App {
                context: Some(context),
                ..App::default()
            },
        })
    }

    /// Opens a window, or gives the open one with this number another figure to look at as before.
    pub fn show(&mut self, number: usize, title: impl Into<String>, figure: &Figure) {
        if let Some(open) = self.app.open.iter_mut().find(|o| o.number == number) {
            open.viewer.update(figure.clone());
            open.window.request_redraw();
            return;
        }
        self.open(number, title, Viewer::new(figure.clone(), DPI));
    }

    /// Opens a window for what a viewer shows, such as [`Viewer::film`]. An open one with this number shows it instead.
    pub fn open(&mut self, number: usize, title: impl Into<String>, viewer: Viewer) {
        if let Some(open) = self.app.open.iter_mut().find(|o| o.number == number) {
            let (size, dpi) = (open.window.inner_size(), DPI * open.window.scale_factor());
            open.viewer = viewer;
            open.viewer.resize((size.width, size.height), dpi);
            open.window.request_redraw();
            return;
        }
        self.app.wanted.retain(|w| w.number != number);
        self.app.wanted.push(Wanted {
            number,
            title: title.into(),
            viewer,
        });
    }

    /// Whether a window with this number is open, or will be as soon as the system comes to it.
    pub fn is_open(&self, number: usize) -> bool {
        self.app.open.iter().any(|o| o.number == number)
            || self.app.wanted.iter().any(|w| w.number == number)
    }

    /// Closes a window.
    pub fn close(&mut self, number: usize) {
        self.app.open.retain(|o| o.number != number);
        self.app.wanted.retain(|w| w.number != number);
    }

    /// Lets the windows do what was asked of them for so long. Returns whether any is open still.
    pub fn run_for(&mut self, time: Duration) -> Result<bool> {
        let end = Instant::now() + time;
        loop {
            let left = end.saturating_duration_since(Instant::now());
            self.events.pump_app_events(Some(left), &mut self.app);
            if let Some(words) = self.app.wrong.take() {
                self.app.open.clear();
                self.app.wanted.clear();
                return Err(wrong(words));
            }
            let busy = !self.app.open.is_empty() || !self.app.wanted.is_empty();
            if !busy || Instant::now() >= end {
                return Ok(busy);
            }
        }
    }

    /// Waits until all windows are closed.
    pub fn run(&mut self) -> Result<()> {
        while self.run_for(Duration::from_millis(500))? {}
        Ok(())
    }

    /// The windows that were closed since this was asked last, with their figures as they were looked at in the end.
    pub fn take_closed(&mut self) -> Vec<(usize, Figure)> {
        std::mem::take(&mut self.app.closed)
    }

    /// Keeps what is done in an open window, or no longer.
    pub fn listen(&mut self, number: usize, on: bool) {
        let wanted = self
            .app
            .wanted
            .iter_mut()
            .map(|w| (w.number, &mut w.viewer));
        let open = self.app.open.iter_mut().map(|o| (o.number, &mut o.viewer));
        for (_, viewer) in wanted.chain(open).filter(|w| w.0 == number) {
            viewer.listen(on);
        }
    }

    /// What was done since this was asked last in the windows that are listened to, each with the number of its window.
    pub fn take_events(&mut self) -> Vec<(usize, Event)> {
        let open = self.app.open.iter_mut();
        let all = open.flat_map(|o| {
            let number = o.number;
            o.viewer.take_events().into_iter().map(move |e| (number, e))
        });
        all.collect()
    }

    /// Stops what plays in a window, or lets it go on.
    pub fn play(&mut self, number: usize, on: bool) {
        for open in self.app.open.iter_mut().filter(|o| o.number == number) {
            open.viewer.play(on);
            open.window.request_redraw();
        }
    }

    /// The figure of an open window as it is looked at now.
    pub fn figure(&self, number: usize) -> Option<Figure> {
        let open = self.app.open.iter().find(|o| o.number == number)?;
        Some(open.viewer.figure())
    }
}

impl App {
    fn make(&self, events: &ActiveEventLoop, wanted: &Wanted) -> Result<Open> {
        let (w, h) = wanted.viewer.size();
        let attributes = Window::default_attributes()
            .with_title(&wanted.title)
            .with_inner_size(LogicalSize::new(w, h))
            .with_min_inner_size(LogicalSize::new(160, 120));
        let window = Rc::new(events.create_window(attributes).map_err(wrong)?);
        let context = self.context.as_ref().ok_or_else(|| wrong("no screen"))?;
        let surface = Surface::new(context, Rc::clone(&window)).map_err(wrong)?;
        let mut viewer = wanted.viewer.clone();
        let size = window.inner_size();
        viewer.resize((size.width, size.height), DPI * window.scale_factor());
        window.request_redraw();
        Ok(Open {
            number: wanted.number,
            title: wanted.title.clone(),
            window,
            surface,
            viewer,
            since: Instant::now(),
        })
    }

    fn close(&mut self, i: usize) {
        let open = self.open.remove(i);
        self.closed.push((open.number, open.viewer.figure()));
    }
}

impl Open {
    fn draw(&mut self) -> Result<()> {
        let size = self.window.inner_size();
        let (Some(w), Some(h)) = (NonZeroU32::new(size.width), NonZeroU32::new(size.height)) else {
            return Ok(()); // it is small for now
        };
        self.viewer
            .resize((w.get(), h.get()), DPI * self.window.scale_factor());
        let image = self.viewer.image()?;
        self.surface.resize(w, h).map_err(wrong)?;
        let mut buffer = self.surface.buffer_mut().map_err(wrong)?;
        let pixels = image.pixels.as_chunks::<4>().0;
        for (to, [r, g, b, _]) in buffer.iter_mut().zip(pixels) {
            *to = u32::from_be_bytes([0, *r, *g, *b]);
        }
        self.window.pre_present_notify();
        buffer.present().map_err(wrong)
    }

    /// Writes the figure as it is looked at to the folder that the program runs in.
    fn save(&mut self) {
        let name = self
            .title
            .to_lowercase()
            .replace(|c: char| !c.is_alphanumeric() && c != '-' && c != '_', "-");
        let free = |i: usize| match i {
            0 => format!("{name}.png"),
            i => format!("{name}-{i}.png"),
        };
        let taken = |file: &String| std::path::Path::new(file).exists();
        let file = (0..).map(free).find(|f| !taken(f)).unwrap_or_default();
        let figure = self.viewer.figure();
        self.viewer
            .say(match figure.save_as(&file, &Output::new()) {
                Ok(()) => format!("saved {file}"),
                Err(e) => e.to_string(),
            });
    }
}

/// The name that matplotlib has for a key.
fn name(key: &Pressed, keys: ModifiersState) -> Option<String> {
    let name = match key {
        Pressed::Character(c) => c.to_string(),
        Pressed::Named(NamedKey::Space) => " ".into(),
        Pressed::Named(named) => {
            let name = format!("{named:?}").to_lowercase();
            name.strip_prefix("arrow").unwrap_or(&name).to_owned()
        }
        _ => return None,
    };
    let held = [
        ("control", "ctrl+", keys.control_key()),
        ("alt", "alt+", keys.alt_key()),
        ("super", "super+", keys.super_key()),
    ];
    let held = held.into_iter().filter(|(own, _, on)| *on && *own != name);
    Some(held.map(|h| h.1).chain([name.as_str()]).collect())
}

/// What a key means here.
fn meaning(key: &Pressed, keys: ModifiersState) -> Option<Key> {
    if keys.control_key() || keys.super_key() {
        return match key {
            Pressed::Character(c) if c == "w" || c == "q" => Some(Key::Close),
            Pressed::Character(c) if c == "s" => Some(Key::Save),
            _ => None,
        };
    }
    match key {
        Pressed::Character(c) => Key::named(c),
        Pressed::Named(NamedKey::Space) => Some(Key::Play),
        Pressed::Named(name) => Key::named(&format!("{name:?}")),
        _ => None,
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, _: &ActiveEventLoop) {}

    fn window_event(&mut self, _: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let Some(i) = self.open.iter().position(|o| o.window.id() == id) else {
            return;
        };
        let keys = self.keys;
        let open = &mut self.open[i];
        let viewer = &mut open.viewer;
        match event {
            WindowEvent::CloseRequested | WindowEvent::Destroyed => return self.close(i),
            WindowEvent::RedrawRequested => {
                if let Err(e) = open.draw() {
                    self.wrong = Some(e.to_string());
                }
                return;
            }
            WindowEvent::ModifiersChanged(now) => {
                self.keys = now.state();
                return;
            }
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {}
            WindowEvent::CursorMoved { position, .. } => {
                let PhysicalPosition { x, y } = position;
                viewer.pointer_moved(x, y);
                viewer.did(Did::Move);
            }
            WindowEvent::CursorLeft { .. } => viewer.pointer_left(),
            WindowEvent::MouseInput { state, button, .. } => {
                let down = state == ElementState::Pressed;
                let number = match button {
                    MouseButton::Left => 1,
                    MouseButton::Middle => 2,
                    MouseButton::Right => 3,
                    _ => return,
                };
                viewer.did(if down {
                    Did::Press(number)
                } else {
                    Did::Release(number)
                });
                let button = match button {
                    MouseButton::Left => Button::Left,
                    MouseButton::Right => Button::Right,
                    _ => return,
                };
                match down {
                    true => viewer.pressed(button),
                    false => viewer.released(),
                }
                open.window.set_cursor(match (down, button) {
                    (true, Button::Left) => CursorIcon::Grabbing,
                    (true, Button::Right) => CursorIcon::Crosshair,
                    _ => CursorIcon::Default,
                });
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let steps = match delta {
                    MouseScrollDelta::LineDelta(_, y) => f64::from(y),
                    MouseScrollDelta::PixelDelta(p) => p.y / 50.0,
                };
                viewer.did(Did::Scroll(steps));
                viewer.scrolled(steps);
            }
            WindowEvent::KeyboardInput { event, .. } if !event.state.is_pressed() => {
                if let Some(name) = name(&event.logical_key, keys) {
                    viewer.did(Did::KeyUp(name));
                }
                return;
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if let Some(name) = name(&event.logical_key, keys) {
                    viewer.did(Did::KeyDown(name));
                }
                let Some(key) = meaning(&event.logical_key, keys) else {
                    return;
                };
                // Escape leaves the full screen first.
                let full = open.window.fullscreen().is_some();
                let leave = full && event.logical_key == Pressed::Named(NamedKey::Escape);
                match viewer.key(key) {
                    Act::Nothing => {}
                    Act::Save => open.save(),
                    Act::Close if !leave => return self.close(i),
                    Act::Close | Act::Fullscreen => {
                        let wanted = (!full).then_some(Fullscreen::Borderless(None));
                        open.window.set_fullscreen(wanted);
                    }
                }
            }
            _ => return,
        }
        if let Some(open) = self.open.get(i) {
            open.window.request_redraw();
        }
    }

    fn about_to_wait(&mut self, events: &ActiveEventLoop) {
        for wanted in std::mem::take(&mut self.wanted) {
            match self.make(events, &wanted) {
                Ok(open) => self.open.push(open),
                Err(e) => self.wrong = Some(e.to_string()),
            }
        }
        let now = Instant::now();
        let mut next: Option<Instant> = None;
        for open in &mut self.open {
            let by = now.duration_since(open.since).as_secs_f64();
            open.since = now;
            if open.viewer.tick(by) {
                open.window.request_redraw();
            }
            if let Some(seconds) = open.viewer.next_in() {
                // Not so often that nothing else gets its turn.
                let at = now + Duration::from_secs_f64(seconds.clamp(0.002, 3600.0));
                next = Some(next.map_or(at, |n| n.min(at)));
            }
        }
        events.set_control_flow(next.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
    }
}

thread_local! {
    /// The screen once it was met.
    static SHARED: RefCell<Option<Screen>> = const { RefCell::new(None) };
}

impl Screen {
    /// Does something with the windows of this program. It is an error if there is no screen, or if windows were opened in
    /// another thread before; macOS wants them in the main one.
    pub fn with<T>(f: impl FnOnce(&mut Self) -> Result<T>) -> Result<T> {
        SHARED.with(|shared| {
            let mut shared = shared
                .try_borrow_mut()
                .map_err(|_| wrong("the windows are in use"))?;
            let screen = match &mut *shared {
                Some(screen) => screen,
                None => shared.insert(Self::new()?),
            };
            f(screen)
        })
    }
}

fn show(title: &str, viewer: Viewer) -> Result<()> {
    Screen::with(|screen| {
        let free = (0..).find(|i| !screen.is_open(*i)).unwrap_or_default();
        screen.open(free, title, viewer);
        screen.run()
    })
}

impl Figure {
    /// Shows the figure in a window, where it can be moved, zoomed and turned, and waits until that is closed. For several at
    /// once, see [`Screen`].
    pub fn show(&self) -> Result<()> {
        show("Figure 1", Viewer::new(self.clone(), DPI))
    }
}

impl<F: Fn(&mut Figure, Frame) -> Result<()>> Animation<F> {
    /// Plays the animation in a window, and waits until that is closed.
    pub fn show(&self) -> Result<()> {
        show("Animation", Viewer::film(self.timed()?, true, DPI)?)
    }
}

impl Transition {
    /// Plays the transition in a window, and waits until that is closed.
    pub fn show(&self) -> Result<()> {
        show("Transition", Viewer::film(self.timed()?, true, DPI)?)
    }
}
