"""Arguments as the core takes them."""

import math

import numers as nm

from . import _vizers


def values(data):
    """Numbers as an array of float64, or names as a list of strings."""
    if isinstance(data, str):
        raise TypeError("data is a sequence of numbers or of names, not one string")
    if not hasattr(data, "dtype"):
        if not hasattr(data, "__len__"):
            data = list(data) if hasattr(data, "__iter__") else [data]
        if hasattr(data, "values") and not callable(data.values):  # a pandas Series of names
            data = data.values
        else:
            data = list(data)
            if data and all(isinstance(v, str) for v in data):
                return data
            if any(v is None for v in data):
                data = [math.nan if v is None else v for v in data]
    kind = getattr(getattr(data, "dtype", None), "kind", "")
    if kind in ("U", "S", "O", "T"):
        items = data.tolist()
        if all(isinstance(v, str) for v in items):
            return items
        data = [math.nan if v is None else float(v) for v in items]
    elif kind in ("M", "m"):
        raise NotImplementedError("vizers has no axes of dates yet: pass the dates as strings")
    elif kind == "c":
        raise TypeError("complex numbers have no place on an axis")
    return nm.ascontiguousarray(nm.asarray(data, dtype=nm.float64))


def numbers(data):
    """One number or many, as a flat array."""
    data = values(data)
    if isinstance(data, list):
        raise TypeError("this takes numbers, not names")
    return data.reshape(-1)


def many(value):
    """Whether this is several things: colours, sizes, ..."""
    return not isinstance(value, str) and hasattr(value, "__len__") or hasattr(value, "dtype") and bool(value.shape)


def colors(value):
    """Whether it is one colour (as the core takes it) or one for each mark (a list of them)."""
    if isinstance(value, str) or value is None:
        return value, None
    if isinstance(value, (int, float)):
        raise TypeError("a number is not a colour; a grey is a string, such as '0.5'")
    if hasattr(value, "tolist"):
        value = value.tolist()
    value = list(value)
    if value and all(isinstance(v, (int, float)) for v in value):
        if len(value) in (3, 4):
            return tuple(float(v) for v in value), None
        raise ValueError(f"{len(value)} numbers are not a colour, and not one number for each mark")
    return None, [v if isinstance(v, str) else tuple(float(p) for p in v) for v in value]


def are_numbers(c, n):
    """Whether these are `n` numbers, one for each mark, that stand for colours."""
    if c is None or isinstance(c, str) or not many(c):
        return False
    if not hasattr(c, "dtype") and any(isinstance(v, str) or many(v) for v in c):
        return False
    c = values(c)
    return not isinstance(c, list) and c.size == n and (c.ndim == 1 or n > 4)


def flat(data):
    """Numbers or names in one row. One number or name is a row of one."""
    data = values([data] if isinstance(data, str) else data)
    return data if isinstance(data, list) else data.reshape(-1)


def parse_format(text):
    """matplotlib's short formats: 'r--o' is a red dashed line with circles."""
    found = zip(("color", "linestyle", "marker"), _vizers.split_format(text))
    return {key: value for key, value in found if value is not None}
