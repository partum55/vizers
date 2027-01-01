"""Code written for matplotlib, run unchanged on both: only the import differs.

`BOTH` is ordinary code of the kinds of charts that vizers has. `NOT_YET` is what people also write, and what vizers refuses:
if one of these starts to work, move it up.
"""

import importlib
import io

import matplotlib
import numpy as np
import pytest

matplotlib.use("Agg")

BOTH = {
    "a line": "plt.plot([1, 2, 3], [4, 5, 6])",
    "only y": "plt.plot([4, 5, 6])",
    "formats": "plt.plot(x, x, 'r--', x, x**2, 'bs', x, x**3, 'g^')",
    "a look": "plt.plot(x, np.sin(x), color='tab:orange', linewidth=2, linestyle=':', marker='o', markersize=4, label='sin')",
    "short names": "plt.plot(x, x, c='C2', lw=3, ls='-.', alpha=.5)",
    "columns": "assert len(plt.plot(x, np.column_stack([x, 2 * x, 3 * x]))) == 3",
    "labels": "plt.plot(x, x); plt.title('T'); plt.xlabel('x'); plt.ylabel('y'); plt.grid(True); plt.legend(['one'])",
    "limits": "plt.plot(x, x); plt.xlim(0, 2); plt.ylim((0, 1)); assert tuple(plt.xlim()) == (0, 2)",
    "ticks": "plt.plot(x, x); plt.xticks([0, 1, 2], ['a', 'b', 'c'], rotation=45); plt.yticks([0, 5])",
    "scatter": "plt.scatter(x, x**2, s=40, c='red', marker='s', alpha=0.5, edgecolors='k', linewidths=0.5)",
    "sizes and colours": "plt.scatter([1, 2, 3], [1, 2, 3], s=[10, 50, 100], c=['r', 'g', '#0000ff'])",
    "bars": "plt.bar(['a', 'b', 'c'], [3, 1, 2], color=['C0', 'C1', 'C2'], width=0.6)",
    "stacked": "plt.bar(x, x, label='low'); plt.bar(x, x, bottom=x, label='high'); plt.legend(loc='upper left')",
    "grouped": """
w = 0.35
fig, ax = plt.subplots()
ax.bar(x - w / 2, x, w, label='men')
ax.bar(x + w / 2, x, w, label='women')
ax.set_xticks(x)
ax.set_xticklabels([str(v) for v in x])
ax.legend()
fig.tight_layout()
""",
    "histogram": """
n, bins, patches = plt.hist(noise, bins=20, density=True, color='steelblue', edgecolor='white', alpha=0.7)
assert np.allclose(np.asarray(n), np.histogram(noise, 20, density=True)[0])
assert np.allclose(np.asarray(bins), np.histogram(noise, 20)[1])
""",
    "two histograms": "plt.hist(noise, bins=np.arange(-3, 3, .5), label='a'); plt.hist(noise + 1, 15, alpha=.5, label='b'); plt.legend()",
    "subplots": """
fig, axes = plt.subplots(2, 3, figsize=(9, 6), sharex=True, sharey='row')
for i, ax in enumerate(axes.flat):
    ax.plot(x, x * i)
    ax.set_title(f'chart {i}')
axes[1, 0].set_xlabel('x')
axes[0][2].set(ylabel='y', ylim=(0, 3))
assert axes.shape == (2, 3)
for row in axes:
    for ax in row:
        ax.grid(alpha=None) if False else ax.grid(True)
fig.suptitle('All')
""",
    "one row": "fig, (a, b) = plt.subplots(1, 2); a.plot(x, x); b.scatter(x, x)",
    "subplot": "plt.subplot(2, 1, 1); plt.plot(x, x); plt.subplot(212); plt.plot(x, -x); plt.subplot(2, 1, 1); plt.title('first')",
    "one object": """
fig = plt.figure(figsize=(8, 4), dpi=100)
ax = fig.add_subplot(1, 1, 1)
line, = ax.plot(x, x, label='before')
line.set_label('after')
line.set_data(x, x + 1)
line.set_color('k')
ax.spines[['top', 'right']].set_visible(False)
ax.spines['left'].set_visible(False)
ax.invert_yaxis()
ax.tick_params(axis='x', rotation=45)
handles, labels = ax.get_legend_handles_labels()
assert labels == ['after']
ax.legend(handles, ['named'])
""",
    "no axes": "plt.plot(x, x); plt.axis('off')",
    "axis": "plt.plot(x, x); plt.axis([0, 4, 0, 4]); plt.gca().set_aspect('equal')",
    "gaps": "plt.plot([1, 2, None, 4], [1, float('nan'), 2, 3])",
    "a matrix": "plt.imshow(np.eye(3)); plt.colorbar(); plt.xticks(range(3), ['a', 'b', 'c'])",
    "a picture": "plt.imshow(np.random.default_rng(0).integers(0, 255, (8, 9, 3), np.uint8)); plt.axis('off')",
    "a confusion matrix": """
fig, ax = plt.subplots()
im = ax.imshow(np.diag(x), cmap='Blues', vmin=0, vmax=5, origin='lower', extent=[0, 1, 0, 1], aspect='auto')
fig.colorbar(im, ax=ax, label='n', shrink=0.8, fraction=0.046, pad=0.04, ticks=[0, 5])
""",
    "a smooth matrix": "plt.imshow(np.outer(x, x), interpolation='bilinear', cmap=plt.cm.viridis, alpha=.9); plt.matshow(np.eye(2))",
    "cells": "m = plt.pcolormesh(x, x, np.outer(x, x), shading='auto', cmap='RdBu_r', norm='linear'); plt.colorbar(m)",
    "cells with lines": "plt.pcolormesh(np.eye(4), edgecolors='k', linewidths=1)",
    "contours": """
X, Y = np.meshgrid(np.linspace(-2, 2, 30), np.linspace(-1, 1, 20))
c = plt.contour(X, Y, X**2 - Y**2, levels=[-1, 0, 1, 2], colors='k', linewidths=1)
plt.clabel(c, fmt='%.1f', fontsize=8)
f = plt.contourf(X, Y, X**2 - Y**2, 10, cmap='magma', extend='both')
plt.colorbar(f)
""",
    "arrows": """
X, Y = np.meshgrid(x, x)
q = plt.quiver(X, Y, -Y, X, np.hypot(X, Y), cmap='viridis', angles='xy', scale_units='xy', scale=2, pivot='mid', width=.005)
plt.colorbar(q)
plt.quiver(x, x, x, x, color='r')
""",
    "no data": "plt.plot([], []); plt.scatter([], [])",
    "figures": "a = plt.figure(1); plt.figure(2); plt.figure(1); assert plt.gcf() is a; plt.close(2); assert plt.get_fignums() == [1]",
    "a band": "plt.fill_between(x, x, 2 * x)",
    "bars across": "plt.barh(['a'], [1])",
    "error bars": "plt.errorbar(x, x, yerr=.1)",
    "a pie": "plt.pie([1, 2])",
    "a box": "plt.boxplot([x])",
    "pandas": """
pd = __import__('pytest').importorskip('pandas')
t = pd.DataFrame({'city': ['Львів', 'Київ'], 'n': [1, 2]})
plt.bar(t['city'], t['n'])
plt.plot(t.n)
plt.scatter(t.index, t.n)
plt.imshow(t[['n']])
""",
    "a surface": """
fig = plt.figure(figsize=(8, 6))
ax = fig.add_subplot(111, projection='3d')
X, Y = np.meshgrid(np.arange(-5, 5, 0.25), np.arange(-5, 5, 0.25))
Z = np.sin(np.sqrt(X**2 + Y**2))
surf = ax.plot_surface(X, Y, Z, cmap='viridis', linewidth=0, antialiased=False, vmin=-1, vmax=1)
ax.set_zlim(-1.01, 1.01)
ax.set_xlabel('X'); ax.set_ylabel('Y'); ax.set_zlabel('Z')
ax.view_init(elev=20, azim=45)
assert (ax.elev, ax.azim) == (20, 45)
assert tuple(ax.get_zlim()) == (-1.01, 1.01)
""",
    "a wireframe": """
fig, ax = plt.subplots(subplot_kw={'projection': '3d'})
X, Y = np.meshgrid(x, x)
ax.plot_wireframe(X, Y, X * Y, rstride=2, cstride=2, color='k', linewidth=0.5)
ax.set_box_aspect((1, 1, 1))
""",
    "lines and points in space": """
ax = plt.axes(projection='3d')
t = np.linspace(0, 10, 50)
ax.plot(np.cos(t), np.sin(t), t, 'r--', lw=1, label='curve')
ax.plot(t, t, zs=0)
ax.scatter(np.cos(t), np.sin(t), t, c=t, cmap='plasma', marker='^', s=20, label='points')
ax.scatter(0, 0, 5, color='red')
ax.set_title('3D'); ax.legend(); ax.set_proj_type('ortho')
plt.xlabel('x')
""",
    "bars in space": """
ax = plt.figure().add_subplot(projection='3d')
X, Y = (v.ravel() for v in np.meshgrid(np.arange(4), np.arange(3)))
ax.bar3d(X, Y, np.zeros_like(X), 0.8, 0.8, X + Y + 1, shade=True, color='steelblue')
ax.set_xticks([0, 1, 2, 3], ['a', 'b', 'c', 'd'])
ax.set_zticks([0, 2, 4])
""",
    "colours by numbers": """
s = plt.scatter(x, x, c=x, cmap='viridis', s=20, vmin=0, vmax=4, edgecolors='none')
plt.colorbar(s, label='n')
plt.scatter(x, x, c=x + 1, norm='log')
""",
    "histograms": """
n, bins, patches = plt.hist([noise, noise + 1], bins=8, label=['a', 'b'], color=['r', 'g'])
assert len(n) == 2 and len(patches) == 2
plt.hist(noise, bins='auto', histtype='step', cumulative=True, density=True, label='step', linewidth=2)
plt.hist([noise, noise], stacked=True, histtype='stepfilled', orientation='vertical')
plt.hist(noise, weights=np.ones_like(noise) / len(noise), rwidth=0.8, align='left')
plt.hist(['a', 'b', 'a'])
""",
    "counts of pairs": """
h, xs, ys, im = plt.hist2d(noise, noise[::-1], bins=(10, 12), cmin=1, cmap='Blues')
assert np.asarray(h).shape == (10, 12)
plt.colorbar(im)
hb = plt.hexbin(noise, noise[::-1], gridsize=20, cmap='inferno', bins='log', mincnt=1)
plt.hexbin(noise, noise, C=noise, reduce_C_function=np.std, gridsize=(5, 3), linewidths=0.2, extent=(-3, 3, -3, 3))
plt.colorbar(hb, label='log10(N)')
""",
    "stairs": "plt.stairs([1, 3, 2]); plt.stairs([1, 2], [0, 2, 3], fill=True, baseline=[0.5, 1], color='r', label='s')",
    "events": """
plt.eventplot([[1, 2, 3], [2, 4]], colors=['C0', 'C1'], lineoffsets=[1, 3], linelengths=[1, 0.5], linewidths=2)
plt.eventplot([1, 2, 4], orientation='vertical', lineoffsets=8)
""",
    "shares": "plt.ecdf(noise, label='a'); plt.ecdf(noise, complementary=True, orientation='horizontal', color='k')",
    "bars in groups": """
plt.gca().grouped_bar([[1, 2, 3], [3, 2, 1]], tick_labels=['a', 'b', 'c'], labels=['x', 'y'], colors=['r', 'b'])
plt.legend()
""",
    "zeros": "plt.spy(np.eye(9)); plt.figure(); plt.spy(np.eye(9), marker='o', markersize=3)",
    "wind": """
X, Y = np.meshgrid(x, x)
plt.barbs(X, Y, X * 10, Y * -9, length=6, pivot='middle')
plt.barbs(x, x, x, x, x, cmap='viridis', flip_barb=True, sizes=dict(emptybarb=0.25, spacing=0.2, height=0.3))
plt.barbs(x, x, flagcolor='r', barbcolor=['b', 'g'][0], barb_increments=dict(half=10, full=20, flag=100))
""",
    "jet": "plt.imshow(np.eye(3), cmap='jet')",
    "gouraud": "plt.pcolormesh(x, x, np.eye(5), shading='gouraud')",
    "streamplot": """
Y, X = np.mgrid[-3:3:100j, -3:3:100j]
U, V = -1 - X**2 + Y, 1 + X - Y**2
speed = np.sqrt(U**2 + V**2)
fig, axs = plt.subplots(1, 2)
strm = axs[0].streamplot(X, Y, U, V, color=U, linewidth=2, cmap='autumn')
fig.colorbar(strm.lines)
axs[1].streamplot(X, Y, U, V, density=0.6, color='k', linewidth=5 * speed / speed.max())
""",
    "triangles": """
r, angles = np.meshgrid(np.linspace(0.3, 1, 6), np.linspace(0, 2 * np.pi, 24, endpoint=False))
px, py = (r * np.cos(angles)).flatten(), (r * np.sin(angles)).flatten()
plt.gca().set_aspect('equal')
tcf = plt.tricontourf(px, py, px * py, levels=7)
plt.colorbar(tcf)
plt.tricontour(px, py, px * py, colors='k', levels=7)
plt.triplot(px, py, 'bo-', lw=1)
plt.tripcolor(px, py, px * py, shading='gouraud')
""",
    "signals": """
dt = 0.01
t = np.arange(0, 10, dt)
s = 0.1 * np.sin(2 * np.pi * t) + np.random.default_rng(1).normal(size=t.size)
fig, axs = plt.subplots(2, 3)
axs[0, 0].psd(s, NFFT=512, Fs=1 / dt)
axs[0, 1].magnitude_spectrum(s, Fs=1 / dt, scale='dB', color='C1')
Pxx, freqs, bins, im = axs[0, 2].specgram(s, NFFT=256, Fs=1 / dt)
axs[1, 0].xcorr(s, s, usevlines=True, maxlags=50, normed=True, lw=2)
axs[1, 1].cohere(s, t, NFFT=256, Fs=1 / dt)
axs[1, 2].csd(s, t, NFFT=256, Fs=1 / dt)
assert Pxx.shape == (129, len(bins))
""",
    "a bar below": "plt.colorbar(plt.imshow(np.eye(3)), orientation='horizontal', label='units')",
    "a bar of its own": "fig, ax = plt.subplots(1, 2); fig.colorbar(ax[0].imshow(np.eye(3)), cax=ax[1], orientation='vertical')",
    "a shared bar": """
fig, axs = plt.subplots(2, 2)
for ax in axs.flat:
    pcm = ax.pcolormesh(np.random.default_rng(1).random((20, 20)), cmap='RdBu_r')
fig.colorbar(pcm, ax=axs[1, :], location='bottom', shrink=0.6)
fig.colorbar(pcm, ax=axs, extend='both').set_ticks([0, 0.5, 1], labels=['low', 'middle', 'high'])
""",
    "a bar of nothing": """
import importlib
cm, colors = (importlib.import_module(plt.__name__.replace('pyplot', m)) for m in ('cm', 'colors'))
fig, ax = plt.subplots(layout='constrained') if 'matplotlib' in plt.__name__ else plt.subplots()
fig.colorbar(cm.ScalarMappable(norm=colors.Normalize(vmin=5, vmax=10), cmap='cool'), ax=ax, orientation='horizontal', label='Some Units')
bar = fig.colorbar(cm.ScalarMappable(colors.BoundaryNorm([1, 2, 4, 8], 256), 'viridis'), ax=ax, spacing='proportional', drawedges=True)
bar.ax.set_ylabel('steps')
""",
    "a surface with a bar": """
X, Y = np.meshgrid(x, x)
fig = plt.figure()
surf = fig.add_subplot(projection='3d').plot_surface(X, Y, X * Y, cmap='coolwarm', linewidth=0, antialiased=False)
fig.colorbar(surf, shrink=0.5, aspect=5)
""",
}  # fmt: skip

NOT_YET = {
    "axhline": "plt.axhline(1)",
    "text": "plt.text(1, 1, 'here')",
    "annotate": "plt.annotate('here', (1, 1))",
    "hatches": "plt.contourf(np.outer(x, x), hatches=['/', None])",
    "log scale": "plt.plot(x, x); plt.yscale('log')",
    "twinx": "fig, ax = plt.subplots(); ax.twinx()",
    "dates": "plt.plot(np.array(['2026-01-01', '2026-01-02'], dtype='datetime64[D]'), [1, 2])",
    "polar": "plt.figure().add_subplot(projection='polar')",
    "contours in space": "plt.figure().add_subplot(projection='3d').contour(*np.meshgrid(x, x), np.eye(5))",
    "rcParams": "plt.rcParams['font.size'] = 12",
    "font size": "plt.title('T', fontsize=20)",
    "error bars of bars": "plt.bar(x, x, yerr=.1)",
    "pdf": "plt.plot(x, x); plt.savefig(io.BytesIO(), format='pdf')",
}


def run(module, code):
    plt = importlib.import_module(module)
    plt.close("all")
    names = {"plt": plt, "np": np, "io": io, "x": np.arange(5), "noise": np.random.default_rng(0).normal(size=300)}
    exec(code, names)
    out = io.BytesIO()
    plt.savefig(out)
    plt.close("all")
    return out.getvalue()


@pytest.mark.parametrize("module", ["matplotlib.pyplot", "vizers.pyplot"])
@pytest.mark.parametrize("name", BOTH)
def test_runs_on_both(name, module):
    if name == "pandas":
        pytest.importorskip("pandas")
    assert run(module, BOTH[name]).startswith(b"\x89PNG")


@pytest.mark.parametrize("name", NOT_YET)
def test_is_refused_and_not_drawn_wrong(name):
    run("matplotlib.pyplot", NOT_YET[name])
    with pytest.raises((AttributeError, TypeError, ValueError, NotImplementedError)):
        run("vizers.pyplot", NOT_YET[name])
