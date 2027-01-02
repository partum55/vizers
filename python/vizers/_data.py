"""Arguments as the core takes them."""

import math

import numers as nm

from . import _moments, _vizers


def values(data):
    """Numbers as an array of float64, dates as `Dates`, or names as a list of strings."""
    if isinstance(data, _moments.Dates):
        return data
    if isinstance(data, str):
        raise TypeError("data is a sequence of numbers or of names, not one string")
    if type(getattr(data, "dtype", None)).__name__ == "PeriodDtype":  # of pandas
        data = getattr(data, "dt", data).to_timestamp()
    if is_masked(data):
        return _without_hidden(data)
    if hasattr(data, "dtype") and not hasattr(data.dtype, "kind") and hasattr(data, "to_list"):  # a column of polars
        data = data.to_numpy() if data.dtype.is_numeric() and not data.has_nulls() else data.to_list()
    if not hasattr(data, "dtype"):
        if _moments.is_date(data) or _moments.is_length(data) or not hasattr(data, "__len__"):
            data = list(data) if hasattr(data, "__iter__") else [data]
        if hasattr(data, "values") and not callable(data.values):  # a pandas Series of names
            data = data.values
        else:
            data = list(data)
            if data and all(isinstance(v, str) for v in data):
                return data
            found = _listed(data)
            if found is not None:
                return found
            gaps = [kind for kind in {type(v) for v in data} if kind is type(None) or kind.__name__ == "MaskedConstant"]
            if gaps:
                data = [math.nan if type(v) in gaps else v for v in data]
    kind = getattr(getattr(data, "dtype", None), "kind", "")
    if kind in ("U", "S", "O", "T"):
        items = data.tolist()
        if all(isinstance(v, str) for v in items):
            return items
        found = _listed(items)
        if found is not None:
            return found
        data = [math.nan if v is None else float(v) for v in items]
    elif kind in ("M", "m"):
        return _moments.from_array(data)
    elif kind == "b" and type(data).__module__.startswith("pandas"):  # some may be neither true nor false
        data = data.to_numpy("float64", na_value=math.nan)
    elif kind == "c":
        raise TypeError("complex numbers have no place on an axis")
    return nm.ascontiguousarray(nm.asarray(data, dtype=nm.float64))


def is_masked(data):
    """Whether some of these values may be hidden by a mask, as in `numers.ma` and `numpy.ma`."""
    return hasattr(data, "mask") and hasattr(data, "filled")


def _without_hidden(data):
    """Values of which those that the mask hides are gaps. Of names, a hidden one has no name."""
    found = data.data  # what is under the mask
    kind = getattr(found.dtype, "kind", "")
    hidden = nm.broadcast_to(nm.asarray(data.mask, dtype=bool), found.shape)
    if kind in ("U", "S", "O", "T"):
        rows = [None if h else v for v, h in zip(found.reshape(-1).tolist(), hidden.reshape(-1).tolist(), strict=True)]
        if any(isinstance(v, str) for v in rows):
            return ["" if v is None else v for v in rows]
        found = values(rows)
        return found if isinstance(found, _moments.Dates) else found.reshape(hidden.shape)
    found = values(found)
    if isinstance(found, _moments.Dates):
        days = nm.where(hidden, math.nan, nm.asarray(found))
        return _moments.Dates(days, found.tz)
    return nm.ascontiguousarray(nm.where(hidden, math.nan, found))


def _listed(data):
    """A list of dates, or of lengths of time in days. `None` if it is neither."""
    first = next((v for v in data if v is not None), None)
    if _moments.is_date(first):
        return _moments.from_list(data)
    if _moments.is_length(first):
        return nm.asarray([math.nan if v is None else v.total_seconds() / 86400 for v in data], dtype=nm.float64)
    if getattr(getattr(first, "dtype", None), "kind", "") in ("M", "m"):  # a list of datetime64
        parts = [values(v.reshape(1) if hasattr(v, "reshape") else [v]) for v in data]
        days = [float(p[0]) for p in parts]
        return _moments.Dates(days) if isinstance(parts[0], _moments.Dates) else nm.asarray(days)
    return None


def numbers(data):
    """One number or many, as a flat array."""
    data = values(data)
    if isinstance(data, list):
        raise TypeError("this takes numbers, not names")
    return data.reshape(-1)


def number(value):
    """One number. A date is its days since 1970, and a length of time is in days."""
    return float(value) if isinstance(value, (int, float)) else float(numbers([value])[0])


def many(value):
    """Whether this is several things: colours, sizes, ..."""
    return not isinstance(value, str) and hasattr(value, "__len__") or hasattr(value, "dtype") and bool(value.shape)


def colors(value):
    """Whether it is one colour (as the core takes it) or one for each mark (a list of them)."""
    if isinstance(value, str) or value is None:
        return value, None
    if _with_alpha(value):
        return _made_one(value), None
    if isinstance(value, (int, float)):
        raise TypeError("a number is not a colour; a grey is a string, such as '0.5'")
    if hasattr(value, "tolist"):
        value = value.tolist()
    value = list(value)
    if value and all(isinstance(v, (int, float)) for v in value):
        if len(value) in (3, 4):
            return tuple(float(v) for v in value), None
        raise ValueError(f"{len(value)} numbers are not a colour, and not one number for each mark")
    return None, [
        v if isinstance(v, str) else _made_one(v) if _with_alpha(v) else tuple(float(p) for p in v) for v in value
    ]


def _with_alpha(value):
    """Whether it is one colour with how opaque it is: `("green", 0.3)`."""
    return (
        isinstance(value, tuple)
        and len(value) == 2
        and many(value[0]) | isinstance(value[0], str)
        and is_number(value[1])
    )


def is_number(value):
    return isinstance(value, (int, float)) or hasattr(value, "dtype") and not value.shape


def _made_one(value):
    from .colors import to_rgba

    return to_rgba(value)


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
