"""Spectra of signals, and how alike signals are."""

import numers as nm

from . import _vizers
from ._artist import Line2D, take
from ._data import numbers, values
from ._fields import AxesImage
from ._stats import StemContainer

_WAYS = {"detrend_none": "none", "detrend_mean": "mean", "detrend_linear": "linear"}


def _signal(x):
    if getattr(getattr(x, "dtype", None), "kind", "") == "c":
        raise NotImplementedError("vizers has spectra of real signals only")
    x = values(x)
    if isinstance(x, list) or x.ndim != 1:
        raise TypeError("a signal is one row of numbers")
    return x


def _detrend(detrend):
    """The name of what is taken out of a signal. The functions of matplotlib's mlab have names of their own."""
    if detrend is None:
        return "none"
    if callable(detrend):
        name = _WAYS.get(getattr(detrend, "__name__", ""))
        if name is None:
            raise NotImplementedError("detrend is 'none', 'mean' or 'linear', and no function of your own")
        return name
    return detrend


def _how(NFFT, Fs, detrend, window, noverlap, pad_to, sides, scale_by_freq, mode="psd"):
    """What the core needs to know."""
    n = 256 if NFFT is None else int(NFFT)
    if callable(window):
        window = None if getattr(window, "__name__", "") == "window_hanning" else window(nm.ones(n))
    if sides not in (None, "default", "onesided", "twosided"):
        raise ValueError("sides is 'default', 'onesided' or 'twosided'")
    return (
        n,
        int(noverlap or 0),
        None if pad_to is None else int(pad_to),
        float(2 if Fs is None else Fs),
        _detrend(detrend),
        None if window is None else numbers(window),
        sides == "twosided",
        scale_by_freq is None or bool(scale_by_freq),
        mode,
    )


class Signals:
    """The methods of `Axes` for signals."""

    def _spectrum(self, name, found, Fc, reading, given, sizes=None):
        """Draws values at frequencies. Gives the values, the frequencies and the line."""
        look = take(name, given, Line2D._keys)
        frequencies, powers = numbers(found[0]) + float(Fc or 0), found[1]
        index = self.figure._core.spectrum(self._index, frequencies, powers if sizes is None else sizes, reading)
        line = self._add(Line2D, index, look)
        return numbers(powers) if sizes is None else powers, frequencies, line

    def psd(
        self,
        x,
        NFFT=None,
        Fs=None,
        Fc=None,
        detrend=None,
        window=None,
        noverlap=None,
        pad_to=None,
        sides=None,
        scale_by_freq=None,
        return_line=None,
        **given,
    ):
        """The power of a signal at each frequency, in decibels: the mean over pieces of `NFFT` samples.

        Gives the powers and the frequencies, and with `return_line` the line.
        """
        how = _how(NFFT, Fs, detrend, window, noverlap, pad_to, sides, scale_by_freq)
        reading = "power" if scale_by_freq in (None, True) else "power in all"
        found = self._spectrum("psd", _vizers.mean_spectrum(_signal(x), how), Fc, reading, given)
        return found if return_line else found[:2]

    def csd(
        self,
        x,
        y,
        NFFT=None,
        Fs=None,
        Fc=None,
        detrend=None,
        window=None,
        noverlap=None,
        pad_to=None,
        sides=None,
        scale_by_freq=None,
        return_line=None,
        **given,
    ):
        """The power that two signals have together at each frequency. It is complex; the line is its size in decibels."""
        how = _how(NFFT, Fs, detrend, window, noverlap, pad_to, sides, scale_by_freq)
        frequencies, both = _vizers.cross_spectrum(_signal(x), _signal(y), how)
        both = nm.asarray([complex(*v) for v in both])
        found = self._spectrum("csd", (frequencies, both), Fc, "cross", given, numbers(abs(both)))
        return found if return_line else found[:2]

    def cohere(
        self,
        x,
        y,
        NFFT=256,
        Fs=2,
        Fc=0,
        detrend=None,
        window=None,
        noverlap=0,
        pad_to=None,
        sides="default",
        scale_by_freq=None,
        **given,
    ):
        """How alike two signals are at each frequency, from 0 to 1."""
        how = _how(NFFT, Fs, detrend, window, noverlap, pad_to, sides, scale_by_freq)
        found = _vizers.coherence(_signal(x), _signal(y), how)
        return self._spectrum("cohere", found, Fc, "coherence", given)[:2]

    def _whole(self, mode, x, Fs, Fc, window, pad_to, sides, reading, given):
        x = _signal(x)
        how = _how(len(x), Fs, None, window, 0, pad_to, sides, None, mode)
        return self._spectrum(f"{mode}_spectrum", _vizers.mean_spectrum(x, how), Fc, reading, given)

    def magnitude_spectrum(self, x, Fs=None, Fc=None, window=None, pad_to=None, sides=None, scale=None, **given):
        """How much of each frequency is in a signal. Gives the magnitudes, the frequencies and the line."""
        if scale not in (None, "default", "linear", "dB"):
            raise ValueError("scale is 'linear' or 'dB'")
        reading = "magnitude dB" if scale == "dB" else "magnitude"
        return self._whole("magnitude", x, Fs, Fc, window, pad_to, sides, reading, given)

    def angle_spectrum(self, x, Fs=None, Fc=None, window=None, pad_to=None, sides=None, **given):
        """Where in its turn each frequency starts, from -pi to pi."""
        return self._whole("angle", x, Fs, Fc, window, pad_to, sides, "angle", given)

    def phase_spectrum(self, x, Fs=None, Fc=None, window=None, pad_to=None, sides=None, **given):
        """The angles of `angle_spectrum` without jumps of a whole turn."""
        return self._whole("phase", x, Fs, Fc, window, pad_to, sides, "phase", given)

    def specgram(
        self,
        x,
        NFFT=None,
        Fs=None,
        Fc=None,
        detrend=None,
        window=None,
        noverlap=None,
        cmap=None,
        xextent=None,
        pad_to=None,
        sides=None,
        scale_by_freq=None,
        mode=None,
        scale=None,
        vmin=None,
        vmax=None,
        **given,
    ):
        """The spectrum of a signal over time, as colours. Gives the spectra, the frequencies, the times and the picture."""
        mode = "psd" if mode in (None, "default") else mode
        if mode == "complex":
            raise ValueError("a complex spectrum has no colours")
        turns = mode in ("angle", "phase")
        scale = ("linear" if turns else "dB") if scale in (None, "default") else scale
        if scale not in ("linear", "dB") or turns and scale == "dB":
            raise ValueError("scale is 'linear', or 'dB' for powers and magnitudes")
        look = take("specgram", given | {"cmap": cmap, "vmin": vmin, "vmax": vmax}, AxesImage._keys)
        how = _how(NFFT, Fs, detrend, window, 128 if noverlap is None else noverlap, pad_to, sides, scale_by_freq, mode)
        frequencies, times, pieces = _vizers.spectra(_signal(x), how)
        frequencies = numbers(frequencies) + float(Fc or 0)
        half = (how[0] - how[1]) / how[3] / 2
        ends = [times[0] - half, times[-1] + half] if xextent is None else [float(v) for v in xextent]
        decibels = None if scale == "linear" else 10.0 if mode == "psd" else 20.0
        index = self.figure._core.specgram(self._index, frequencies, pieces, decibels, ends)
        spectra = nm.asarray(pieces, dtype=nm.float64).T
        return spectra, frequencies, numbers(times), self._add(AxesImage, index, look)

    def xcorr(self, x, y, normed=True, detrend=None, usevlines=True, maxlags=10, **given):
        """How alike two signals are where one is moved by up to `maxlags` samples, as lines from zero.

        Gives the lags, the values, the lines and `None`; with `usevlines=False` points in place of lines.
        """
        most = None if maxlags is None else int(maxlags)
        found = _vizers.correlate(_signal(x), _signal(y), most, bool(normed), _detrend(detrend))
        lags, products = map(numbers, found)
        if usevlines:
            index = self.figure._core.lags(self._index, lags, products)
            artist = self._add(StemContainer, index, take("xcorr", given, StemContainer._keys))
        else:
            artist = self.plot(lags, products, **{"marker": "o", "linestyle": "none"} | given)[0]
        return lags, products, artist, None

    def acorr(self, x, **given):
        """How alike a signal is to itself where it is moved. See `xcorr`."""
        return self.xcorr(x, x, **given)


MIXINS = [Signals]
PYPLOT = [
    "acorr", "angle_spectrum", "cohere", "csd", "magnitude_spectrum", "phase_spectrum", "psd", "specgram", "xcorr",
]  # fmt: skip
