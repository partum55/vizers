"""Kinds of charts beyond the basic ones.

Each is a module with a class whose methods become those of `Axes`, and a list `PYPLOT` of the names that `vizers.pyplot`
should have too. To add a module, name it here.
"""

from . import _fields

_modules = [_fields]

MIXINS = [cls for module in _modules for cls in module.MIXINS]
FIGURE_MIXINS = [cls for module in _modules for cls in getattr(module, "FIGURE_MIXINS", [])]
PYPLOT = [name for module in _modules for name in module.PYPLOT]
