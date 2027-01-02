"""Kinds of charts beyond the basic ones.

Each is a module with a class whose methods become those of `Axes`, and a list `PYPLOT` of the names that `vizers.pyplot`
should have too. A module may also have `PROJECTIONS`: classes for axes that `projection="..."` asks for. To add a module, name
it here.
"""

from . import (
    _axis,
    _bins,
    _bodies,
    _fields,
    _globe,
    _ground,
    _layout,
    _marks,
    _projected,
    _signals,
    _space,
    _state,
    _stats,
    _text,
    _triangles,
)

_modules = [
    _axis,
    _bins,
    _bodies,
    _stats,
    _fields,
    _signals,
    _triangles,
    _space,
    _text,
    _marks,
    _layout,
    _ground,
    _projected,
    _state,
    _globe,
]

MIXINS = [cls for module in _modules for cls in module.MIXINS]
FIGURE_MIXINS = [cls for module in _modules for cls in getattr(module, "FIGURE_MIXINS", [])]
PYPLOT = [name for module in _modules for name in module.PYPLOT]
PROJECTIONS = {k: cls for module in _modules for k, cls in getattr(module, "PROJECTIONS", {}).items()}
