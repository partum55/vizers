"""Which style new figures take."""

from contextlib import contextmanager

from . import _figure, _vizers

available = list(_vizers.STYLES)


def use(style):
    """Takes a style for all new figures: a name, or a dict such as `{"base": "dark", "bar_width": 0.8}`."""
    _vizers.check_style(style)
    _figure._style = style


@contextmanager
def context(style):
    """Takes a style for the figures made inside a `with` block."""
    before = _figure._style
    use(style)
    try:
        yield
    finally:
        _figure._style = before
