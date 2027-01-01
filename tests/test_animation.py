"""Animations, read back with Pillow, which knows nothing of vizers."""

import base64
import importlib
import io
import re

import numers as nm
import numpy as np
import pytest
from PIL import Image, ImageSequence

import vizers.pyplot as plt
from vizers.animation import ArtistAnimation, FuncAnimation, PillowWriter, Transition, writers


@pytest.fixture(autouse=True)
def no_open_figures():
    yield
    plt.close("all")


def play(animation, kind="gif", **options):
    """The full picture of every frame, and how long each is shown in milliseconds."""
    file = io.BytesIO()
    animation.save(file, format=kind, **options)
    file.seek(0)
    image = Image.open(file)
    frames = [(f.convert("RGBA"), f.info.get("duration", 0)) for f in ImageSequence.Iterator(image)]
    return image, frames


def small(**options):
    return plt.subplots(figsize=(3, 2), dpi=60, **options)


def waves(**options):
    fig, ax = small()
    x = nm.linspace(0, 6, 40)
    (line,) = ax.plot([], [])
    ax.set_ylim(-1, 1)

    def draw(i):
        line.set_data(x, nm.sin(x + i))

    return FuncAnimation(fig, draw, frames=6, interval=40, **options)


def test_a_gif_has_every_frame_and_a_clear_background():
    image, frames = play(waves())
    assert image.size == (180, 120) and image.info["loop"] == 0
    assert [ms for _, ms in frames] == [40] * 6
    for frame, _ in frames:
        assert frame.getpixel((179, 119))[3] == 0
        assert (0x2A, 0x78, 0xD6, 255) in frame.get_flattened_data()
    assert len({frame.tobytes() for frame, _ in frames}) == 6


@pytest.mark.parametrize("style", plt.style.available)
def test_axes_stand_still(style):
    _, frames = play(waves(), style=style)
    # Left of the chart and under it are only the words of the axes.
    for box in [(0, 0, 22, 120), (0, 105, 180, 120)]:
        parts = {frame.crop(box).tobytes() for frame, _ in frames}
        assert len(parts) == 1 or style == "minimal"  # there the numbers are on the line, and move with it


def test_a_moving_picture_png_keeps_half_transparent_pixels():
    image, frames = play(waves(), "png")
    assert image.is_animated and len(frames) == 6
    alphas = {p[3] for p in frames[3][0].get_flattened_data()}
    assert 0 in alphas and 255 in alphas and len(alphas) > 20


def test_an_mp4_is_opaque():
    file = io.BytesIO()
    waves().save(file, format="mp4")
    assert file.getvalue()[4:8] == b"ftyp" and b"avcC" in file.getvalue()
    with pytest.raises(ValueError, match="transparent"):
        waves().save(io.BytesIO(), format="mp4", transparent=True)


def test_an_mp4_shows_what_was_drawn():
    """Decoded by FFmpeg. Everything that an encoder has is in it: what stands, moves, comes, fades and is new."""
    av = pytest.importorskip("av")
    fig, (left, right) = plt.subplots(1, 2, figsize=(5, 3), dpi=65)
    points = left.scatter(nm.arange(8), nm.arange(8), c=[f"C{i}" for i in range(8)], s=90)
    noise = np.random.default_rng(0).random((12, 12))
    image = right.imshow(noise)

    def draw(i):
        points.set_offsets(np.column_stack([np.arange(8), (np.arange(8) * (i + 1)) % 9]))
        image.set_data(np.roll(noise, i, 1) if i < 8 else noise.T)

    animation = FuncAnimation(fig, draw, 14, interval=200)
    _, drawn = play(animation, "png", transparent=False)
    file = io.BytesIO()
    animation.save(file, format="mp4")
    file.seek(0)
    frames = [f.to_ndarray(format="rgb24") for f in av.open(file).decode(video=0)]
    assert len(frames) == len(drawn) == 14
    for frame, (wanted, _) in zip(frames, drawn):
        wanted = np.asarray(wanted.convert("RGB")).astype(float)
        off = (frame[: wanted.shape[0], : wanted.shape[1]] - wanted) ** 2
        # Half of the pixels have no colour of their own in a video, so that edges differ.
        assert 10 * np.log10(255**2 / off.mean()) > 33


def test_repeat_delay_and_once():
    _, frames = play(waves(repeat_delay=1000, repeat=False))
    image, _ = play(waves(repeat=False))
    assert frames[-1][1] == 1040 and "loop" not in image.info


def test_func_is_called_once_for_each_frame():
    fig, ax = small()
    calls = []
    (line,) = ax.plot([0, 1], [0, 1])

    def draw(value, factor):
        calls.append(value)
        line.set_ydata([0, value * factor])

    def values():
        yield from (3, 5, 8, 13)

    animation = FuncAnimation(fig, draw, values, init_func=lambda: calls.append("init"), fargs=(2,), save_count=3)
    play(animation)
    play(animation, fps=10)
    assert calls == ["init", 3, 5, 8]


def test_limits_hold_all_frames_unless_func_moves_them():
    def first_and_last(window):
        fig, ax = small()
        (line,) = ax.plot([], [])

        def draw(i):
            line.set_data(range(10 * i + 1), range(10 * i + 1))
            if window:
                ax.set_xlim(10 * i, 10 * i + 5)

        _, frames = play(FuncAnimation(fig, draw, 3))
        under = (0, 105, 180, 120)
        return frames[0][0].crop(under).tobytes(), frames[-1][0].crop(under).tobytes()

    still, moving = first_and_last(False), first_and_last(True)
    assert still[0] == still[1] and moving[0] != moving[1]


def test_a_transition_goes_from_state_to_state():
    fig, ax = small()
    bars = ax.bar(["Київ", "Львів"], [1, 4])

    def after():
        bars.set_heights([4, 1])
        ax.set_title("після")

    _, frames = play(Transition(fig, after, seconds=0.2, hold=0.5))
    assert [ms for _, ms in frames] == [500, 40, 40, 40, 40, 500]
    blue = (0x2A, 0x78, 0xD6, 255)

    def area(frame, left, right):
        return sum(frame.getpixel((x, y)) == blue for x in range(left, right) for y in range(120))

    left = [area(frame, 20, 100) for frame, _ in frames]
    right = [area(frame, 100, 180) for frame, _ in frames]
    assert left == sorted(left) and right == sorted(right, reverse=True) and left[0] < left[-1]
    assert list(bars.get_heights()) == [4, 1]


def test_points_and_other_figures_in_a_transition():
    fig, ax = small()
    points = ax.scatter([0, 1], [0, 1], s=[9, 25])
    other, other_ax = small()
    other_ax.plot([0, 1], [1, 0])
    _, frames = play(Transition(fig, lambda: points.set_offsets([[1, 0], [0, 1]]), other, seconds=0.12, hold=0))
    assert len(frames) == 7


def test_one_bar_at_a_time_as_in_matplotlib():
    _, ax = small()
    bars = ax.bar([1, 2, 3], [1, 2, 3])
    for bar, height in zip(bars, [3, 2, 1]):
        bar.set_height(height)
    assert [bar.get_height() for bar in bars] == [3, 2, 1] and len(bars) == 3


@pytest.mark.parametrize("package", ["matplotlib", "vizers"])
def test_ordinary_code_runs_on_both(package, tmp_path):
    plt = importlib.import_module(package + ".pyplot")
    if package == "matplotlib":
        plt.switch_backend("Agg")
    animation = importlib.import_module(package + ".animation")
    x = np.linspace(0, 2 * np.pi, 50)
    fig, axes = plt.subplots(1, 3, figsize=(4, 2), dpi=50)
    (line,) = axes[0].plot([], [], lw=2)
    points = axes[1].scatter(x, np.sin(x))
    bars = axes[2].bar(range(3), [1, 2, 3])
    axes[0].set_xlim(0, 2 * np.pi)
    axes[0].set_ylim(-1, 1)

    def init():
        line.set_data([], [])
        return (line,)

    def animate(i):
        line.set_data(x, np.sin(x + i / 10))
        points.set_offsets(np.column_stack([x, np.sin(x + i / 10)]))
        for bar, height in zip(bars, [3, 2, 1]):
            bar.set_height(height * i)
        return (line,)

    ani = animation.FuncAnimation(fig, animate, init_func=init, frames=4, interval=50, blit=False, repeat=True)
    ani.save(tmp_path / "a.gif", writer="pillow", fps=20, dpi=50)
    plt.close("all")
    with Image.open(tmp_path / "a.gif") as image:
        assert image.size == (200, 100) and image.n_frames == 4 and image.info["duration"] == 50


def test_what_is_wrong_is_said(tmp_path):
    fig, ax = small()
    bars = ax.bar([1, 2], [1, 2])
    with pytest.raises(ValueError, match="at least one frame"):
        FuncAnimation(fig, print, 0).save(tmp_path / "a.gif")
    with pytest.raises(ValueError, match=r"not \"webp\""):
        waves().save(tmp_path / "a.webp")
    with pytest.raises(TypeError, match="'quality'"):
        waves().save(tmp_path / "a.mp4", quality=5)
    with pytest.raises(NotImplementedError, match="extra_args"):
        waves().save(tmp_path / "a.mp4", extra_args=["-crf", "10"])
    with pytest.raises(ValueError, match="no writer"):
        waves().save(tmp_path / "a.mp4", writer="avconv")
    with pytest.raises(ValueError, match="50 frames"):
        waves().save(tmp_path / "a.gif", fps=60)
    with pytest.raises(ValueError, match="easing"):
        Transition(fig, print, easing="bounce")
    with pytest.raises(ValueError, match="heights"):
        bars.set_heights([1, 2, 3])
    with pytest.raises(ValueError, match="needs something"):
        Transition(fig)
    assert not list(tmp_path.iterdir())


X, Y = np.meshgrid(np.linspace(-3, 3, 12), np.linspace(-3, 3, 12))
WAVE = np.sin(X) * np.cos(Y)


def test_a_colour_is_the_same_number_in_every_frame():
    fig, ax = small()
    image = ax.imshow(WAVE * 0.1)
    fig.colorbar(image)
    _, frames = play(FuncAnimation(fig, lambda i: image.set_data(WAVE * (i + 1) / 4), frames=4))
    # The picture gets stronger, and the bar with its numbers stands still.
    assert len({f.tobytes() for f, _ in frames}) == 4
    right = {f.crop((122, 0, 180, 120)).tobytes() for f, _ in frames}
    assert len(right) == 1


@pytest.mark.parametrize(
    "draw",
    [
        lambda ax, i: ax.contourf(X, Y, WAVE + i),
        lambda ax, i: ax.quiver(X, Y, WAVE + i, X),
        lambda ax, i: ax.boxplot([[1, 2, 3 + i], [2, 3, 9]], tick_labels=["a", "b"]),
        lambda ax, i: ax.violinplot([[1, 2, 3 + i], [2, 3, 9]]),
        lambda ax, i: ax.pie([1, 2 + i, 3], labels=["a", "b", "c"]),
        lambda ax, i: ax.fill_between([0, 1], [0, 1], [2, 3 + i]),
        lambda ax, i: ax.errorbar([0, 1], [0, 1 + i], yerr=0.5),
    ],
    ids=["contourf", "quiver", "boxplot", "violinplot", "pie", "band", "errorbar"],
)
def test_every_kind_of_chart_moves(draw):
    fig, ax = small()

    def frame(i):
        ax.cla()
        draw(ax, i)

    assert len({f.tobytes() for f, _ in play(FuncAnimation(fig, frame, frames=3))[1]}) == 3
    frame(0)
    way = Transition(fig, lambda: frame(2), seconds=0.2, hold=0.1)
    assert len({f.tobytes() for f, _ in play(way)[1]}) >= 4


def test_a_camera_moves():
    fig = plt.figure(figsize=(3, 2), dpi=60)
    ax = fig.add_subplot(projection="3d")
    ax.plot_surface(X, Y, WAVE, cmap="viridis")
    turn = FuncAnimation(fig, lambda i: ax.view_init(30, 40 * i), frames=5)
    assert len({f.tobytes() for f, _ in play(turn)[1]}) == 5
    way = Transition(fig, lambda: ax.view_init(60, 120), seconds=0.2, hold=0.1)
    assert len({f.tobytes() for f, _ in play(way)[1]}) >= 5


def pictures(page):
    """The frames inside a page, by the order in which it shows them, and for how long."""
    order, images = re.search(r'not\(\[data-on\]\)"\), \[(.*?)\], \[(.*)\]\);', page, re.DOTALL).groups()
    images = [Image.open(io.BytesIO(base64.b64decode(i))) for i in re.findall(r'"([^"]+)"', images)]
    return [(images[int(i)], int(ms)) for i, ms in re.findall(r"\[(\d+),(\d+)\]", order)]


def test_a_page_plays_by_itself(tmp_path):
    animation = waves()
    page = animation.to_jshtml()
    frames = pictures(page)
    assert [ms for _, ms in frames] == [40] * 6 and frames[0][0].size == (180, 120)
    assert frames[0][0].getpixel((0, 0)) == (255, 255, 255, 255)  # notebooks are light or dark
    assert "http" not in page and 'checkbox" checked' in page
    assert 'checkbox" checked' not in animation.to_jshtml(default_mode="once")
    assert pictures(animation.to_jshtml(fps=10))[0][1] == 100
    animation.save(tmp_path / "a.html")
    assert pictures((tmp_path / "a.html").read_text("utf-8"))[0][0].getpixel((0, 0))[3] == 0
    bars = plt.bar([1], [1])
    still = Transition(plt.gcf(), lambda: bars.set_heights([2]), fps=10).to_jshtml()
    assert pictures(still)[0][1] == 1000


def test_a_video_in_a_page():
    video = waves().to_html5_video()
    data = base64.b64decode(re.search('base64,([^"]+)', video)[1])
    assert video.startswith('<video width="288" height="192" controls') and " loop>" in video and data[4:8] == b"ftyp"
    with pytest.raises(ValueError, match="embed_limit"):
        waves().to_html5_video(embed_limit=0.001)


def test_a_notebook_shows_what_the_settings_say():
    animation = waves()
    assert animation._repr_html_() is None
    with plt.rc_context({"animation.html": "jshtml"}):
        assert "vizers-player" in animation._repr_html_()
    with plt.rc_context({"animation.html": "html5"}):
        assert "<video" in animation._repr_html_()


def test_artists_take_turns():
    fig, ax = small()
    ax.plot([0, 3], [0, 0], color="black")
    frames = [[*ax.plot([0, 3], [i, i], color=c)] for i, c in enumerate(["#ff0000", "#00ff00", "#0000ff"], 1)]
    frames[1].append(ax.scatter([1], [1], color="#ffff00"))
    _, drawn = play(ArtistAnimation(fig, frames, interval=100, repeat=False))
    colors = [{c[:3] for c in frame.get_flattened_data() if c[3] == 255} for frame, _ in drawn]
    red, green, blue, yellow = (255, 0, 0), (0, 255, 0), (0, 0, 255), (255, 255, 0)
    assert len(drawn) == 3 and all((0, 0, 0) in c for c in colors)
    assert red in colors[0] and not {green, blue, yellow} & colors[0]
    assert {green, yellow} <= colors[1] and red not in colors[1] and blue in colors[2]
    out = io.BytesIO()
    fig.savefig(out)
    assert red in {c[:3] for c in Image.open(out).get_flattened_data()}  # the figure stays as the first frame


def test_writers_of_matplotlib(tmp_path):
    waves().save(tmp_path / "a.gif", writer=PillowWriter(fps=10, bitrate=1800, metadata={"artist": "me"}))
    with Image.open(tmp_path / "a.gif") as image:
        assert image.info["duration"] == 100
    fig, ax = small()
    (line,) = ax.plot([1, 2, 3])
    with writers["ffmpeg"](fps=5).saving(fig, tmp_path / "b.mp4", dpi=60) as writer:
        for i in range(3):
            line.set_ydata([i, 2, 3])
            writer.grab_frame()
    assert (tmp_path / "b.mp4").read_bytes()[4:8] == b"ftyp" and writers.is_available("ffmpeg")
