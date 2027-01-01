"""Kinds of charts beyond the basic ones.

Each is a module with a class whose methods become those of `Axes`, and a list `PYPLOT` of the names that `vizers.pyplot`
should have too. To add a module, name it here.
"""

from . import _stats

_modules = [_stats]

MIXINS = [cls for module in _modules for cls in module.MIXINS]
PYPLOT = [name for module in _modules for name in module.PYPLOT]
