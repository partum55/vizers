"""Charts that move: matplotlib's `FuncAnimation` and `ArtistAnimation`, and `Transition` between states of a chart.

A `.gif` plays in PowerPoint, Keynote and Google Slides, and may be transparent. An `.mp4` is smoother and never transparent.
An animated `.png` is for web pages: PowerPoint shows it as a still picture. An `.html` plays by itself and has a slider.
vizers writes all of them itself.
"""

import os
import pathlib

from . import _vizers
from ._artist import only
from ._figure import Figure
from ._settings import rcParams

__all__ = [
    "ArtistAnimation", "FFMpegWriter", "FuncAnimation", "HTMLWriter", "ImageMagickWriter", "PillowWriter", "Transition", "writers",
]  # fmt: skip


class _Writer:
    """What matplotlib has a program for, and vizers does itself: only `fps` changes something.

    It also takes frames one by one:

        with PillowWriter(fps=10).saving(fig, "file.gif") as writer:
            for i in range(5):
                line.set_ydata(x * i)
                writer.grab_frame()
    """

    _kind = None

    def __init__(self, fps=5, codec=None, bitrate=None, extra_args=None, metadata=None, **rest):
        only(type(self).__name__, [k for k in rest if k not in ("embed_frames", "default_mode", "embed_limit")])
        if extra_args:
            raise NotImplementedError(
                "there is no other program that could take extra_args: vizers writes the file itself"
            )
        self.fps, self._frames = fps, None

    @classmethod
    def isAvailable(cls):
        return True

    def setup(self, fig, outfile, dpi=None):
        self._fig, self._file, self._dpi, self._frames = fig, outfile, dpi, []

    def grab_frame(self, **how):
        """Adds the figure as it is now."""
        only("grab_frame", [k for k in how if k not in ("facecolor", "transparent")])
        self._how = how
        self._frames.append(self._fig._ready().snapshot())

    def finish(self):
        frames, self._frames = self._frames, None
        if frames:
            animation = Animation()
            film = _vizers.Film.of_frames(frames, float(self.fps), 0.0, None)
            animation._save(film, self._file, self, self._dpi, **{"transparent": None, "facecolor": None} | self._how)

    def saving(self, fig, outfile, dpi=None, *_, **__):
        self.setup(fig, outfile, dpi)
        return self

    def __enter__(self):
        return self

    def __exit__(self, kind, *_):
        if kind is None:
            self.finish()


class PillowWriter(_Writer):
    _kind = "gif"


class ImageMagickWriter(_Writer):
    _kind = "gif"


class FFMpegWriter(_Writer):
    _kind = "mp4"


class HTMLWriter(_Writer):
    _kind = "html"


class _Writers(dict):
    """The writers by their names. All of them are there, since none needs a program."""

    def is_available(self, name):
        return name in self

    def list(self):
        return [*self]


writers = _Writers(
    pillow=PillowWriter,
    ffmpeg=FFMpegWriter,
    ffmpeg_file=FFMpegWriter,
    imagemagick=ImageMagickWriter,
    imagemagick_file=ImageMagickWriter,
    html=HTMLWriter,
)


class Animation:
    """What all animations have."""

    _repeat, _playing = True, True

    def _film(self, style=None, fps=None):
        raise NotImplementedError

    def _save(self, film, filename, writer, dpi, transparent, facecolor, format=None):
        if isinstance(writer, str) and writer not in writers:
            raise ValueError(f"no writer {writer!r}: leave it out, since vizers writes the file itself")
        kind = getattr(writers.get(writer) if isinstance(writer, str) else writer, "_kind", None)
        if writer is not None and kind is None:
            raise TypeError(
                "a writer is one of vizers.animation.writers: leave it out, since vizers writes the file itself"
            )
        named = isinstance(filename, (str, os.PathLike))
        suffix = pathlib.PurePath(filename).suffix if named else ""
        kind = (format or suffix.lstrip(".") or kind or "gif").lower()
        background = facecolor if facecolor is not None else "paper" if transparent is False else None
        if kind in ("mp4", "m4v") and transparent:
            raise ValueError("an .mp4 can't be transparent: take a .gif, or leave `transparent` out")
        data = film.write(kind, self._repeat, None if dpi in (None, "figure") else float(dpi), background)
        if not named:
            filename.write(data)
            return
        path = pathlib.Path(filename)
        (path if path.suffix else path.with_suffix("." + kind)).write_bytes(data)

    def _page(self, kind, repeat, limit, fps=None):
        """The HTML that goes into a notebook. It brings its own slide, since notebooks are light or dark."""
        data = self._film(fps=fps).write(kind, repeat, None, "paper")
        limit = float(rcParams["animation.embed_limit"] if limit is None else limit)
        if len(data) > limit * 1e6:
            raise ValueError(
                f"the animation takes {len(data) / 1e6:.0f} MB, and rcParams['animation.embed_limit'] is {limit:.0f}: "
                "take a lower dpi or fewer frames, or save it to a file"
            )
        return data.decode()

    def to_jshtml(self, fps=None, embed_frames=True, default_mode=None):
        """A piece of HTML that plays by itself, with a button and a slider. `default_mode` is `"loop"` or `"once"`."""
        if not embed_frames:
            raise NotImplementedError(
                "vizers keeps the frames inside the page: save a .gif or an .mp4 for a file beside it"
            )
        if default_mode not in (None, "loop", "once"):
            raise NotImplementedError("the mode is 'loop' or 'once'")
        return self._page("html", self._repeat if default_mode is None else default_mode == "loop", None, fps)

    def to_html5_video(self, embed_limit=None):
        """A piece of HTML with a video in it, that has the buttons of the browser."""
        return self._page("html5", self._repeat, embed_limit)

    def _repr_html_(self):
        kind = rcParams["animation.html"]
        return {"html5": self.to_html5_video, "jshtml": self.to_jshtml}.get(kind, lambda: None)()

    def _timed(self):
        """The frames for a window, each with its seconds."""
        raise NotImplementedError

    def pause(self):
        """Stops a window where it is, until `resume` or the space bar. One that is not open yet waits at the first frame. Files
        always play."""
        self._playing = False

    def resume(self):
        self._playing = True


class _Frames(Animation):
    """An animation of figures that follow each other."""

    def __init__(self, fig, interval, repeat_delay, repeat):
        if not interval > 0:
            raise ValueError("the interval is a number of milliseconds over zero")
        self._fig, self._interval = fig, interval
        self._repeat, self._rest = bool(repeat), (repeat_delay or 0) / 1000
        self._drawn, fig._root._animation = None, self

    def _all(self):
        # Each frame is made once, however many files are saved: `func` may count on that.
        if self._drawn is None:
            self._drawn = self._draw()
            if not self._drawn:
                raise ValueError("an animation needs at least one frame")
        return self._drawn

    def _timed(self):
        frames = self._all()
        return [(f, self._interval / 1000 + self._rest * (i == len(frames) - 1)) for i, f in enumerate(frames)]

    def _film(self, style=None, fps=None):
        frames = self._all()
        fps = 1000 / self._interval if fps is None else float(fps)
        return _vizers.Film.of_frames(frames, fps, self._rest, style)

    def save(
        self,
        filename,
        writer=None,
        fps=None,
        dpi=None,
        codec=None,
        bitrate=None,
        extra_args=None,
        metadata=None,
        *,
        style=None,
        transparent=None,
        facecolor=None,
        format=None,
        savefig_kwargs=None,
        progress_callback=None,
        **rest,
    ):
        """Writes a `.gif`, an `.mp4`, an animated `.png` or an `.html`.

        It is transparent unless `facecolor` is given, `transparent=False`, or it is a video. `fps` is that of the writer, or
        1000 / `interval`, unless given. `style` draws this one file in another style. Of `writer` only its `fps` counts, and
        `codec`, `bitrate` and `metadata` change nothing: vizers writes the file itself.
        """
        only("save", rest)
        if extra_args:
            raise NotImplementedError(
                "there is no other program that could take extra_args: vizers writes the file itself"
            )
        how = {"transparent": transparent, "facecolor": facecolor} | dict(savefig_kwargs or {})
        only("savefig_kwargs", [k for k in how if k not in ("transparent", "facecolor")])
        film = self._film(style, getattr(writer, "fps", None) if fps is None else fps)
        if progress_callback is not None:
            for i in range(len(film)):
                progress_callback(i, len(film))
        self._save(film, filename, writer, dpi, how["transparent"], how["facecolor"], format)


class FuncAnimation(_Frames):
    """Calls `func` for each frame, which changes the figure, and keeps what it looks like.

    `frames` is a number of frames, the values that `func` gets one after another, or a function that yields them; `save_count`
    is the most that are taken. `interval` and `repeat_delay` are in milliseconds. `blit` and `cache_frame_data` change nothing.

    The axes hold the data of all frames and stand still. Limits that `func` sets move with it.
    """

    def __init__(
        self,
        fig,
        func,
        frames=None,
        init_func=None,
        fargs=None,
        save_count=None,
        *,
        interval=200,
        repeat_delay=0,
        repeat=True,
        blit=False,
        cache_frame_data=True,
    ):
        super().__init__(fig, interval, repeat_delay, repeat)
        self._func, self._frames, self._init = func, frames, init_func
        self._args, self._count = tuple(fargs or ()), save_count

    def _values(self):
        frames = self._frames
        if frames is None:
            return range(100 if self._count is None else self._count)
        if callable(frames):
            frames = frames()
        return range(int(frames)) if hasattr(frames, "__index__") else frames

    def _draw(self):
        if self._init is not None:
            self._init()
        drawn = []
        for value in self._values():
            if self._count is not None and len(drawn) >= self._count:
                break
            self._func(value, *self._args)
            drawn.append(self._fig._ready().snapshot())
        return drawn

    def new_frame_seq(self):
        return iter(self._values())


def _artists(frame):
    """All artists of a frame, which may be one, or lists of them in each other."""
    frame = getattr(frame, "_bars", frame)  # a bar comes and goes with those of its call
    if hasattr(frame, "set_visible"):
        yield frame
    else:
        for part in frame:
            yield from _artists(part)


class ArtistAnimation(_Frames):
    """Shows only some artists in each frame: `artists` is a list with those of each. What is in no frame is always there."""

    def __init__(self, fig, artists, *, interval=200, repeat_delay=0, repeat=True, blit=False):
        super().__init__(fig, interval, repeat_delay, repeat)
        self._each = [list(_artists(frame)) for frame in artists]

    def _draw(self):
        every = {id(a): a for frame in self._each for a in frame}
        for artist in every.values():
            artist.set_visible(False)
        drawn = []
        for frame in self._each:
            for artist in frame:
                artist.set_visible(True)
            drawn.append(self._fig._ready().snapshot())
            for artist in frame:
                artist.set_visible(False)
        # The figure stays as the first frame.
        for artist in self._each[0] if self._each else ():
            artist.set_visible(True)
        return drawn


class Transition(Animation):
    """States of a chart that go over into each other: bars grow, lines bend, points fly, and colours, limits and alpha change.

    The first state is the figure as it is. Each of `changes` is a function without arguments that changes the figure into its
    next state, or another figure that is the next state.

        bars = ax.bar(["Київ", "Львів"], [21, 29])
        Transition(fig, lambda: bars.set_heights([34, 41])).save("growth.gif")

    `seconds` is the time from one state to the next, and `hold` the time that each stands still. `easing` is `"linear"`,
    `"ease-in"`, `"ease-out"` or `"ease-in-out"`. Words, such as a title, change half way. matplotlib has nothing like it.
    """

    def __init__(self, fig, *changes, seconds=0.8, hold=1.0, easing="ease-in-out", fps=25, repeat=True):
        _vizers.check_easing(easing)
        if not changes:
            raise ValueError(
                "a transition needs something to go to: a function that changes the figure, or another figure"
            )
        first, self._states = fig._root, [fig._ready().snapshot()]
        for change in changes:
            if isinstance(change, Figure):
                fig = change
            elif callable(change):
                change()
            else:
                raise TypeError("a state is a function that changes the figure, or another figure")
            self._states.append(fig._ready().snapshot())
        self._timing = float(seconds), float(hold), easing, float(fps)
        self._repeat = bool(repeat)
        first._animation = self

    def _timed(self):
        return _vizers.transition_frames(self._states, *self._timing)

    def _film(self, style=None, fps=None):
        seconds, hold, easing, usual = self._timing
        return _vizers.Film.of_states(self._states, seconds, hold, easing, usual if fps is None else float(fps), style)

    def save(
        self, filename, writer=None, dpi=None, *, style=None, transparent=None, facecolor=None, format=None, **rest
    ):
        """Writes a `.gif`, an `.mp4`, an animated `.png` or an `.html`, with the arguments of `FuncAnimation.save`."""
        only("save", rest)
        self._save(self._film(style), filename, writer, dpi, transparent, facecolor, format)
