"""Charts that move: matplotlib's `FuncAnimation`, and `Transition` between states of a chart.

A `.gif` plays in PowerPoint, Keynote and Google Slides, and may be transparent. An `.mp4` is smoother and never transparent.
An animated `.png` is for web pages: PowerPoint shows it as a still picture. vizers writes all three itself.
"""

import os
import pathlib

from . import _vizers
from ._artist import only
from ._figure import Figure

__all__ = ["ArtistAnimation", "FuncAnimation", "Transition"]

# Names of matplotlib's writers. vizers needs none of them, so that they change nothing.
_WRITERS = (None, "pillow", "ffmpeg", "imagemagick", "ffmpeg_file", "imagemagick_file")


class _Animation:
    _repeat = True

    def _save(self, film, filename, writer, dpi, transparent, facecolor, format):
        if not (writer is None or isinstance(writer, str) and writer in _WRITERS):
            raise TypeError("vizers writes animations itself: leave `writer` out")
        named = isinstance(filename, (str, os.PathLike))
        suffix = pathlib.PurePath(filename).suffix if named else ""
        kind = (format or suffix.lstrip(".") or "gif").lower()
        background = facecolor if facecolor is not None else "paper" if transparent is False else None
        if kind in ("mp4", "m4v") and transparent:
            raise ValueError("an .mp4 can't be transparent: take a .gif, or leave `transparent` out")
        data = film().write(kind, self._repeat, None if dpi in (None, "figure") else float(dpi), background)
        if not named:
            filename.write(data)
            return
        path = pathlib.Path(filename)
        (path if path.suffix else path.with_suffix("." + kind)).write_bytes(data)


class FuncAnimation(_Animation):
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
        if frames is None and save_count is None:
            raise ValueError("say how many frames there are: frames=100")
        if not interval > 0:
            raise ValueError("the interval is a number of milliseconds over zero")
        self._fig, self._func, self._frames, self._init = fig, func, frames, init_func
        self._args, self._count, self._interval = tuple(fargs or ()), save_count, interval
        self._repeat, self._rest = bool(repeat), (repeat_delay or 0) / 1000
        self._drawn = None

    def _values(self):
        frames = self._frames
        if frames is None:
            return range(self._count)
        if callable(frames):
            frames = frames()
        return range(int(frames)) if hasattr(frames, "__index__") else frames

    def _draw(self):
        # `func` is called once for each frame, however many files are saved: it may count on that.
        if self._drawn is None:
            if self._init is not None:
                self._init()
            drawn = []
            for value in self._values():
                if self._count is not None and len(drawn) >= self._count:
                    break
                self._func(value, *self._args)
                drawn.append(self._fig._core.snapshot())
            if not drawn:
                raise ValueError("an animation needs at least one frame")
            self._drawn = drawn
        return self._drawn

    def save(
        self,
        filename,
        writer=None,
        fps=None,
        dpi=None,
        *,
        style=None,
        transparent=None,
        facecolor=None,
        format=None,
        **rest,
    ):
        """Writes a `.gif`, an `.mp4` or an animated `.png`.

        It is transparent unless `facecolor` is given, `transparent=False`, or it is a video. `fps` is 1000 / `interval` unless
        given. `style` draws this one file in another style. `writer` changes nothing: vizers writes the file itself.
        """
        only("save", rest)
        fps = 1000 / self._interval if fps is None else float(fps)
        film = lambda: _vizers.Film.of_frames(self._draw(), fps, self._rest, style)
        self._save(film, filename, writer, dpi, transparent, facecolor, format)


class ArtistAnimation(FuncAnimation):
    """Shows the artists of one frame after those of another: `artists` has a list of them for each frame.

    What is in no frame is there all the time. The other arguments are those of `FuncAnimation`.
    """

    def __init__(self, fig, artists, *, interval=200, repeat_delay=0, repeat=True, blit=False):
        whole = lambda a: getattr(a, "_bars", a)  # a bar comes and goes with those of its call
        frames = [[a] if hasattr(a, "_keys") else [whole(one) for one in a] for a in artists]
        every = {id(a): a for frame in frames for a in frame}

        def show(frame):
            shown = {id(a) for a in frame}
            for i, artist in every.items():
                artist.set_visible(i in shown)

        super().__init__(fig, show, frames, interval=interval, repeat_delay=repeat_delay, repeat=repeat, blit=blit)


class Transition(_Animation):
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
        self._states = [fig._core.snapshot()]
        for change in changes:
            if isinstance(change, Figure):
                fig = change
            elif callable(change):
                change()
            else:
                raise TypeError("a state is a function that changes the figure, or another figure")
            self._states.append(fig._core.snapshot())
        self._timing = float(seconds), float(hold), easing, float(fps)
        self._repeat = bool(repeat)

    def save(
        self, filename, writer=None, dpi=None, *, style=None, transparent=None, facecolor=None, format=None, **rest
    ):
        """Writes a `.gif`, an `.mp4` or an animated `.png`, with the arguments of `FuncAnimation.save`."""
        only("save", rest)
        film = lambda: _vizers.Film.of_states(self._states, *self._timing, style)
        self._save(film, filename, writer, dpi, transparent, facecolor, format)
