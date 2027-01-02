"""Checks docs/matplotlib.toml, the list of every public name of matplotlib: against matplotlib, against what vizers really has
in Python, and against the Rust sources. `python tests/test_compatibility.py` prints how much is there."""

import collections
import importlib
import inspect
import pathlib
import re
import tomllib

import matplotlib
import pytest

matplotlib.use("Agg")

import vizers
import vizers.pyplot
from vizers import _artist, _axis, _figure, _text

ROOT = pathlib.Path(__file__).parent.parent
NAMES = tomllib.loads((ROOT / "docs/matplotlib.toml").read_text("utf-8"))

# The parts of vizers that are still to be made, and who a name with "open" belongs to.
PARTS = {"axes", "charts", "core", "settings", "text"}

# What vizers has under each heading. A class that it does not have yet is `None`.
OURS = {
    "pyplot": vizers.pyplot,
    "Artist": _artist.Artist,
    "Axes": vizers.Axes,
    "Axes3D": _figure._KINDS["3d"],
    "Figure": vizers.Figure,
    "Line2D": _artist.Line2D,
    "Axis": _axis.XAxis,
    "Legend": _text.Legend,
    "Text": _text.Text,
    "Collection": _artist.PathCollection,
    "colors": vizers.colors,
    "animation": vizers.animation,
}

# Ways to say things in Python that a Rust program does not need: it holds its figures itself, and sets one thing after another.
ONLY_PYTHON = {
    "close", "draw", "fignum_exists", "findobj", "gca", "gcf", "gci", "get", "get_adjustable", "get_figlabels", "get_fignums", "get_figure",
    "getp", "ioff", "ion", "isinteractive", "number", "properties", "sca", "sci", "set", "set_adjustable", "setp", "switch_backend",
    "tight_layout", "update", "align_titles", "axes", "set_figure", "set_rasterized", "set_rasterization_zorder",
}  # fmt: skip


def theirs():
    """The names of matplotlib under each heading."""
    get = importlib.import_module
    artist = get("matplotlib.artist").Artist
    axes = get("matplotlib.axes").Axes
    classes = {
        "Axes": axes,
        "Figure": get("matplotlib.figure").Figure,
        "Line2D": get("matplotlib.lines").Line2D,
        "Axis": get("matplotlib.axis").XAxis,
        "Legend": get("matplotlib.legend").Legend,
        "Text": get("matplotlib.text").Text,
        "Collection": get("matplotlib.collections").PathCollection,
    }

    def own(cls, *bases):
        """Those that it does not have from a class that has a heading of its own."""
        inherited = lambda n: any(getattr(b, n, None) is getattr(cls, n) for b in bases)
        return {n for n in dir(cls) if not n.startswith("_") and not inherited(n)}

    def defined(module, kind):
        module = get(module)
        return {
            n
            for n, v in vars(module).items()
            if n[0] != "_" and kind(v) and getattr(v, "__module__", "") == module.__name__
        }

    return {
        "pyplot": defined("matplotlib.pyplot", inspect.isfunction),
        "Artist": own(artist),
        **{name: own(cls, artist) for name, cls in classes.items()},
        "Axes3D": own(get("mpl_toolkits.mplot3d").Axes3D, axes, artist),
        "colors": defined("matplotlib.colors", lambda v: True),
        "animation": defined("matplotlib.animation", inspect.isclass),
    }


def rust():
    """`Type::item` for the public functions and fields in the sources of the core."""
    found = set()
    for path in (ROOT / "crates/vizers/src").rglob("*.rs"):
        text = path.read_text("utf-8")
        blocks = r"^(?:pub )?(impl|struct|trait)(?:<[^{]*?>)? (?:dyn )?(\w+)(?:<[\w', ]*>)?(?:[:\s][^{;]*)?\{\n(.*?)^\}"
        for kind, name, body in re.findall(blocks, text, re.MULTILINE | re.DOTALL):
            items = re.findall(
                r"^ +(?:pub )?fn (\w+)" if kind == "trait" else r"^ +pub (?:const )?(?:fn )?(\w+)", body, re.MULTILINE
            )
            # The setters of each axis come from a macro.
            items += [n for line in re.findall(r"^ +[xyz] \d: ([\w ]+)", body, re.MULTILINE) for n in line.split()]
            found |= {f"{name}::{item}" for item in items}
    return found


def has(heading, name):
    thing = getattr(OURS[heading], name, None)
    # A chart that lies on a page has its name in space too, and refuses there.
    return thing is not None and not getattr(thing, "_refuses", False)


def test_the_list_has_every_name_of_matplotlib():
    assert matplotlib.__version__.startswith("3.11."), "the list is of 3.11: bring it up to date with the new version"
    assert list(NAMES) == list(OURS)
    for heading, names in theirs().items():
        assert set(NAMES[heading]) == names, heading


@pytest.mark.parametrize("heading", NAMES)
def test_the_list_says_what_is_there(heading):
    known, wrong = rust(), []
    for name, state in NAMES[heading].items():
        word, _, rest = state.partition(" ")
        if word == "yes":
            fine = has(heading, name) and (rest in known or rest == "-" and name in ONLY_PYTHON)
        elif word == "open":
            fine = rest in PARTS and not has(heading, name)
        else:
            fine = word == "no" and len(rest) > 10 and not has(heading, name)
        if not fine:
            wrong.append(f"{name} = {state!r}")
    assert not wrong, f"docs/matplotlib.toml, [{heading}]: these are not so"


if __name__ == "__main__":
    print(f"{'':12}{'yes':>6}{'open':>6}{'no':>6}")
    for heading, names in NAMES.items():
        count = collections.Counter(state.split()[0] for state in names.values())
        print(f"{heading:12}{count['yes']:6}{count['open']:6}{count['no']:6}")
