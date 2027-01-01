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
    "text": "plt.text(1, 1, 'here', ha='center', va='bottom', fontsize=12, color='r', rotation=30, bbox=dict(boxstyle='round', fc='w'))",
    "text in the chart": "ax = plt.gca(); ax.text(.05, .95, 'a', transform=ax.transAxes, weight='bold'); plt.figtext(.5, .01, 'source')",
    "annotate": """
plt.plot(x, x)
plt.annotate('here', xy=(2, 2), xytext=(1, 3), arrowprops=dict(arrowstyle='->', connectionstyle='arc3,rad=.2'))
plt.annotate('there', (3, 3), xytext=(10, -20), textcoords='offset points', arrowprops={'facecolor': 'k', 'shrink': .05})
""",
    "formulas": r"plt.title(r'$\alpha_i > \beta^2$ і $\frac{1}{\sqrt{x}}$'); plt.plot(x, x, label=r'$\sum_{i=0}^n x_i$'); plt.legend()",
    "fonts": """
plt.title('T', fontsize=20, fontweight='bold', color='navy', pad=10)
plt.xlabel('x', fontsize='large', fontstyle='italic', labelpad=8)
plt.ylabel('y', rotation=0)
plt.plot(x, x, label='a')
plt.legend(title='of', fontsize=8, ncols=2, loc='center left', bbox_to_anchor=(1, .5), frameon=False)
""",
    "guides": """
plt.axhline(1, color='r', ls='--', lw=1, label='limit')
plt.axvline(x=2, ymin=.1, ymax=.9)
plt.axhspan(1, 2, color='C1', alpha=.2)
plt.axvspan(0, 1, facecolor='g', alpha=.5, hatch='/')
plt.axline((0, 0), slope=1)
plt.axline((0, 0), (1, 2), color='k')
plt.hlines([1, 2], 0, [3, 4], colors=['r', 'g'], linestyles='dashed')
plt.vlines(x, 0, x ** 2, linewidth=3)
plt.legend()
""",
    "areas": "plt.fill([0, 1, 1], [0, 0, 1], 'b', [2, 3, 3], [0, 0, 1], 'r', alpha=.3); plt.broken_barh([(1, 2), (5, 1)], (0, 2), facecolors='C2')",
    "an arrow": "plt.arrow(0, 0, 1, 1, width=.05, head_width=.2, head_length=.1, length_includes_head=True, fc='k')",
    "labels on bars": """
bars = plt.bar(x, x + 1)
assert [t.get_text() for t in plt.bar_label(bars, fmt='%.1f', padding=3)] == ['1.0', '2.0', '3.0', '4.0', '5.0']
plt.bar_label(bars, labels=list('abcde'), label_type='center', color='white')
plt.bar_label(plt.barh(x, x + 1), fmt=lambda v: f'{v:.0f} km', rotation=45)
""",
    "errors of bars": "plt.bar(x, x, yerr=.1, capsize=3, ecolor='r', tick_label=list('abcde')); plt.barh(x, x, xerr=[x, x], error_kw={'elinewidth': 1})",
    "hatches": """
plt.bar(x, x, hatch='//', edgecolor='k')
plt.bar(x, -x, hatch=['/', '.', 'x', 'o', '*'])
plt.fill_between(x, x, hatch='+')
plt.contourf(np.outer(x, x), hatches=['/', None])
""",
    "a pie with a look": """
wedges, texts, autotexts = plt.pie([1, 2], labels=['a', 'b'], autopct='%d%%', textprops={'color': 'r'}, hatch=['/', 'o'])
for t in autotexts:
    t.set_color('white')
autotexts[0].set(size=8, weight="bold")
""",
    "words on a pie": "p = plt.pie([1, 2]); plt.gca().pie_label(p, '{absval:d}', distance=.5); plt.gca().pie_label(p, ['a', 'b'], distance=1.1)",
    "a table": """
plt.plot(x, x)
t = plt.table(cellText=[['1', '2'], ['3', '4']], rowLabels=['a', 'b'], colLabels=['c', 'd'], colColours=['C0', 'C1'], loc='bottom')
t.auto_set_font_size(False)
t.set_fontsize(9)
t.scale(1, 1.5)
t[1, 0].set_facecolor('yellow')
""",
    "a key of arrows": "q = plt.quiver(x, x, x, x); plt.quiverkey(q, .9, .95, 2, r'$2 \\frac{m}{s}$', labelpos='E', coordinates='figure')",
    "markers": """
plt.plot(x, x, 'o-', markerfacecolor='none', markeredgecolor='r', mew=2, markevery=2, drawstyle='steps-mid')
for i, m in enumerate('<>pPhH8Xd|_1234'):
    plt.plot(i, 0, m)
plt.plot(x, x, linestyle=(0, (5, 1, 2)), dash_capstyle='round')
""",
    "handles": """
import importlib
patches, lines = (importlib.import_module(plt.__name__.split('.')[0] + end) for end in ('.patches', '.lines'))
plt.legend(handles=[patches.Patch(color='r', label='a'), lines.Line2D([0], [0], color='C1', lw=2, label='b')])
""",
    "one legend": "fig, ax = plt.subplots(1, 2); line, = ax[0].plot(x, x, label='a'); fig.legend([line], ['one'], loc='upper right')",
    "a colour of another": "line, = plt.plot(x, x); plt.axhline(1, color=line.get_color())",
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
    "bars at all sides": "fig, ax = plt.subplots(2, 2); [fig.colorbar(a.imshow(np.eye(3)), location=s, label='L') for a, s in "
    "zip(ax.flat, ('left', 'right', 'top', 'bottom'))]",
    "a bar in its own axes": "fig, (a, c) = plt.subplots(1, 2, width_ratios=[20, 1]); bar = fig.colorbar(a.imshow(np.eye(3)), cax=c); "
    "bar.ax.set_ylabel('L', rotation=-90, va='bottom')",
    "a bar for several": "fig, ax = plt.subplots(2, 2); im = [a.pcolormesh(np.eye(4)) for a in ax.flat][-1]; "
    "fig.colorbar(im, ax=ax, shrink=.6); fig.colorbar(ax[0, 0].collections[0], ax=ax[0, :], location='top')",
    "a bar alone": "fig, ax = plt.subplots("
    "figsize=(6, 1)); fig.colorbar(plt.cm.ScalarMappable(plt.Normalize(5, 10), 'cool'), cax=ax, orientation='horizontal', label='Units')",
    "a mappable for lines": "fig, ax = plt.subplots(); norm = plt.Normalize(0, 4); [ax.plot(x, k * x, color=plt.cm.viridis("
    "norm(k))) for k in range(5)]; sm = plt.cm.ScalarMappable(norm=norm, cmap='viridis'); sm.set_array([]); fig.colorbar(sm, ax=ax)",
    "behind the data": "ax = plt.gca(); ax.set_facecolor('#ff0000'); assert ax.get_facecolor() == (1, 0, 0, 1)",
    "colours for kinds": "[plt.plot(x, x + k, color=plt.cm.tab10(k)) for k in range(10)]; assert len(plt.colormaps['Set2'].colors) == 8",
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
    "triangles in space": """
r, angles = np.linspace(0.125, 1.0, 8), np.linspace(0, 2 * np.pi, 36, endpoint=False)[..., np.newaxis]
px, py = np.append(0, (r * np.cos(angles)).flatten()), np.append(0, (r * np.sin(angles)).flatten())
ax = plt.figure().add_subplot(projection='3d')
ax.plot_trisurf(px, py, np.sin(-px * py), linewidth=0.2, antialiased=True)
ax.tricontour(px, py, np.sin(-px * py), cmap='coolwarm')
ax.view_init(elev=45.0)
""",
    "contours in space": """
X, Y = np.meshgrid(np.linspace(-30, 30, 30), np.linspace(-30, 30, 30))
Z = 90 * np.exp(-((X / 12) ** 2) - (Y / 12) ** 2)
ax = plt.figure().add_subplot(projection='3d')
ax.plot_surface(X, Y, Z, edgecolor='royalblue', lw=0.5, rstride=8, cstride=8, alpha=0.3)
ax.contourf(X, Y, Z, zdir='z', offset=-100, cmap='coolwarm')
ax.contour(X, Y, Z, zdir='x', offset=-40, cmap='coolwarm')
ax.contour(X, Y, Z, zdir='y', offset=40, cmap='coolwarm')
ax.contour(X, Y, Z, extend3d=True, cmap='coolwarm')
ax.set(xlim=(-40, 40), ylim=(-40, 40), zlim=(-100, 100), xlabel='X', ylabel='Y', zlabel='Z')
""",
    "arrows in space": """
X, Y, Z = np.meshgrid(np.arange(-0.8, 1, 0.4), np.arange(-0.8, 1, 0.4), np.arange(-0.8, 1, 0.8))
ax = plt.figure().add_subplot(projection='3d')
ax.quiver(X, Y, Z, np.sin(X), np.cos(Y), Z, length=0.1, normalize=True, arrow_length_ratio=0.5, color='r')
""",
    "voxels": """
i, j, k = np.indices((8, 8, 8))
cube1, cube2 = (i < 3) & (j < 3) & (k < 3), (i >= 5) & (j >= 5) & (k >= 5)
link = abs(i - j) + abs(j - k) + abs(k - i) <= 2
colors = np.empty(link.shape, dtype=object)
colors[link], colors[cube1], colors[cube2] = 'red', 'blue', 'green'
ax = plt.figure().add_subplot(projection='3d')
ax.voxels(cube1 | cube2 | link, facecolors=colors, edgecolor='k')
""",
    "stems and bars in space": """
theta = np.linspace(0, 2 * np.pi, 20)
fig, (ax, bx) = plt.subplots(1, 2, subplot_kw=dict(projection='3d'))
ax.stem(np.cos(theta), np.sin(theta), theta, linefmt='grey', markerfmt='D', bottom=np.pi, orientation='x')
for c, z in zip(['r', 'g'], [1, 0]):
    bx.bar(x, x + 1, zs=z, zdir='y', color=c, alpha=0.8)
bx.errorbar(x, x, x, zerr=0.2, yerr=0.1, errorevery=2, fmt='o', capsize=2)
bx.plot(x, x, zs=0, zdir='z', label='curve in (x, y)')
bx.scatter(x, x, zs=0, zdir='y', c='k', depthshade=False)
bx.legend()
bx.view_init(elev=20.0, azim=-35, roll=0)
""",
    "polygons in space": """
cols, art = lib('collections'), lib('mpl_toolkits.mplot3d.art3d', 'art3d')
ax = plt.figure().add_subplot(projection='3d')
verts = [[(0, 0), *zip(x, np.sin(x + k) + 2), (4, 0)] for k in range(4)]
ax.add_collection3d(cols.PolyCollection(verts, facecolors=['r', 'g', 'b', 'y'], alpha=0.7), zs=range(4), zdir='y')
ax.add_collection3d(art.Poly3DCollection([[(0, 0, 0), (1, 0, 0), (0, 1, 1)]], edgecolors='k', facecolors='c'))
ax.add_collection3d(art.Line3DCollection([[(0, 0, 0), (1, 0, 2)], [(0, 1, 0), (1, 1, 2)]], colors=['r', 'b']))
ax.fill_between(x, 0, np.sin(x), x, 1, np.cos(x), alpha=0.5, edgecolor='k')
ax.set(xlim=(0, 4), ylim=(0, 4), zlim=(0, 4))
""",
    "a line of many colours": """
t = np.linspace(0, 3 * np.pi, 200)
points = np.array([t, np.sin(t)]).T.reshape(-1, 1, 2)
segments = np.concatenate([points[:-1], points[1:]], axis=1)
fig, ax = plt.subplots()
lc = lib('collections').LineCollection(segments, cmap='viridis', norm=lib('colors').Normalize(-1, 1))
lc.set_array(np.cos(t[:-1]))
lc.set_linewidth(2)
line = ax.add_collection(lc)
fig.colorbar(line, ax=ax)
ax.set_xlim(t.min(), t.max())
ax.set_ylim(-1.1, 1.1)
""",
    "light on a map": """
Z = np.add.outer(np.sin(np.linspace(0, 6, 40)), np.cos(np.linspace(0, 6, 50)))
ls = lib('colors').LightSource(azdeg=315, altdeg=45)
fig, axs = plt.subplots(1, 2)
axs[0].imshow(ls.hillshade(Z, vert_exag=10), cmap='gray')
axs[1].imshow(ls.shade(Z, cmap=plt.get_cmap('gist_earth'), vert_exag=10, blend_mode='soft'))
X, Y = np.meshgrid(np.arange(50), np.arange(40))
ax = plt.figure().add_subplot(projection='3d')
rgb = ls.shade(Z, cmap=plt.get_cmap('gist_earth'), vert_exag=0.1, blend_mode='soft')
ax.plot_surface(X, Y, Z, rstride=1, cstride=1, facecolors=rgb, linewidth=0, antialiased=False, shade=False)
""",
    "a legend of numbers": """
fig, ax = plt.subplots()
scatter = ax.scatter(noise[:45], noise[45:90], c=np.arange(45) % 4, s=np.arange(45) * 5, alpha=0.6)
ax.legend(*scatter.legend_elements(), loc='lower left')
scatter.legend_elements(prop='sizes', num=5, fmt='$ {x:.2f}', func=lambda s: np.sqrt(s / 0.3) / 3, color=scatter.cmap(0.7))
assert scatter.norm.vmax == 3
scatter.norm.vmax = 5
assert scatter.get_clim() == (0, 5)
""",
    "log scale": "plt.plot(x, x); plt.yscale('log'); plt.semilogx(x + 1, x); plt.loglog(x + 1, x + 1, base=2); plt.xscale('symlog', linthresh=1)",
    "two axes": """
fig, ax1 = plt.subplots()
ax1.set_xlabel('time (s)')
ax1.set_ylabel('exp', color=None) if False else ax1.set_ylabel('exp')
line1 = ax1.plot(x, np.exp(x), color='tab:red', label='exp')
ax1.tick_params(axis='y', labelcolor='tab:red')
ax2 = ax1.twinx()
ax2.set_ylabel('sin')
line2 = ax2.plot(x, np.sin(x), color='tab:blue', label='sin')
ax2.tick_params(axis='y', labelcolor='tab:blue')
lines = line1 + line2
ax1.legend(lines, [l.get_label() for l in lines], loc='upper left')
fig.tight_layout()
""",
    "other units": """
fig, ax = plt.subplots()
ax.plot(x, x)
second = ax.secondary_xaxis('top', functions=(np.deg2rad, np.rad2deg))
second.set_xlabel('angle')
""",
    "dates": """
import datetime
plt.plot(np.array(['2026-01-01', '2026-01-02'], dtype='datetime64[D]'), [1, 2])
plt.figure()
days = [datetime.datetime(2026, 1, 1) + datetime.timedelta(days=i) for i in range(5)]
plt.bar(days, x, width=datetime.timedelta(hours=12))
plt.fill_between(days, x, x + 1)
plt.xlim(datetime.datetime(2025, 12, 31), days[-1])
plt.gcf().autofmt_xdate()
""",
    "marks of dates": """
import importlib
dates = importlib.import_module(plt.__name__.split('.')[0] + '.dates')
fig, ax = plt.subplots()
ax.plot(np.arange('2026-01', '2026-07', dtype='datetime64[D]'), np.arange(181))
ax.xaxis.set_major_locator(dates.MonthLocator(interval=2))
ax.xaxis.set_major_formatter(dates.DateFormatter('%b %Y'))
ax.xaxis.set_minor_locator(dates.WeekdayLocator(byweekday=dates.MO))
for label in ax.get_xticklabels(which='major'):
    label.set(rotation=30, horizontalalignment='right')
""",
    "marks": """
import importlib
ticker = importlib.import_module(plt.__name__.split('.')[0] + '.ticker')
fig, ax = plt.subplots()
ax.plot(x, x / 4)
ax.xaxis.set_major_locator(ticker.MultipleLocator(1))
ax.xaxis.set_minor_locator(ticker.AutoMinorLocator(2))
ax.yaxis.set_major_formatter(ticker.PercentFormatter(xmax=1))
ax.xaxis.set_major_formatter('{x:.1f} km')
ax.yaxis.set_major_formatter(lambda v, pos: f'{v:.0%}')
ax.grid(True, which='both')
ax.tick_params(which='both', direction='in', top=True, right=True)
ax.minorticks_on()
ax.locator_params(axis='y', nbins=4)
ax.ticklabel_format(axis='x', style='plain') if False else None
ax.margins(x=0, y=0.1)
""",
    "axes in the middle": """
fig, ax = plt.subplots()
ax.plot(x - 2, x - 2)
ax.spines['left'].set_position('zero')
ax.spines['bottom'].set_position(('data', 0))
ax.spines[['top', 'right']].set_visible(False)
ax.xaxis.set_ticks_position('bottom')
ax.yaxis.tick_left()
""",
    "polar": """
ax = plt.figure().add_subplot(projection='polar')
ax.bar(x, x, width=0.5, alpha=0.5)
ax.set_theta_zero_location('N'); ax.set_theta_direction(-1)
ax.set_rmax(5); ax.set_rticks([1, 2, 4]); ax.set_rlabel_position(-22.5)
ax.set_thetagrids([0, 90, 180, 270], ['N', 'E', 'S', 'W'])
plt.figure(); plt.polar(x, x); plt.rgrids([1, 2], angle=45); plt.thetagrids(range(0, 360, 60))
""",
    "settings": """
mpl = __import__(plt.__name__.partition('.')[0])
mpl.rcParams['lines.linewidth'] = 2
plt.rcParams.update({'font.size': 14, 'axes.grid': True})
plt.rc('axes', prop_cycle=plt.cycler(color=['c', 'm']) + plt.cycler('linestyle', ['-', '--']), titlesize='x-large')
with plt.rc_context({'lines.linewidth': 5}):
    assert plt.rcParams['lines.linewidth'] == 5
    plt.plot(x, x)
with plt.style.context('grayscale'):
    fig, ax = plt.subplots()
    ax.plot(x, x)
assert plt.rcParams['lines.linewidth'] == 2
plt.rcdefaults()
""",
    "pdf": "plt.plot(x, x); plt.savefig(io.BytesIO(), format='pdf', bbox_inches='tight', dpi=300)",
    "pages": """
pages = importlib.import_module(plt.__name__.partition('.')[0] + '.backends.backend_pdf').PdfPages(io.BytesIO())
with pages as pdf:
    for i in range(2):
        plt.figure(); plt.plot(x, x * i); pdf.savefig(); plt.close()
    pdf.infodict()['Title'] = 'T'
plt.figure()
""",
    "a mosaic": """
fig, axd = plt.subplot_mosaic([['left', 'upper right'], ['left', 'lower right']], figsize=(5.5, 3.5), layout='constrained')
for name, ax in axd.items():
    ax.set_title(name)
assert sorted(axd) == ['left', 'lower right', 'upper right']
plt.subplot_mosaic('AB;CC', width_ratios=[1, 2], gridspec_kw={'wspace': .1}, sharex=True)
""",
    "a grid": """
fig = plt.figure(constrained_layout=True)
gs = fig.add_gridspec(3, 3, width_ratios=[2, 1, 1], hspace=.3)
fig.add_subplot(gs[0, :]).plot(x, x)
ax = fig.add_subplot(gs[1:, -1])
ax.set_xlabel('x')
inner = gs[1:, :2].subgridspec(2, 1)
a, b = inner.subplots(sharex=True)
assert ax.get_subplotspec().is_last_row() and len(fig.axes) == 4
fig.supxlabel('x'); fig.supylabel('y'); fig.align_labels() if hasattr(fig, 'align_labels') else None
""",
    "figures in a figure": """
fig = plt.figure(figsize=(10, 4))
left, right = fig.subfigures(1, 2, wspace=0.07, width_ratios=[1.5, 1.])
left.subplots(1, 2, sharey=True)[0].plot(x, x)
left.set_facecolor('0.9'); left.suptitle('left', fontsize=None) if False else left.suptitle('left')
right.subplots(3, 1)
fig.add_axes([.8, .8, .1, .1]).plot(x)
""",
    "an inset": """
fig, ax = plt.subplots()
ax.plot(x, x)
small = ax.inset_axes([0.5, 0.1, 0.4, 0.4], xlim=(1, 2), ylim=(1, 2))
small.plot(x, x)
ax.indicate_inset_zoom(small, edgecolor='black') if False else ax.indicate_inset_zoom(small)
plt.subplot2grid((2, 2), (1, 0), colspan=2)
""",
    "colour maps": "plt.imshow(np.eye(3)); plt.hot(); plt.clim(0, 2); assert plt.gci() is not None; plt.set_cmap('bone')",
    "a picture file": """
f = io.BytesIO(); plt.imsave(f, np.eye(4), cmap='gray'); f.seek(0)
assert plt.imread(f).shape == (4, 4, 4)
plt.box(False); plt.gca().set_box_aspect(1)
""",
}  # fmt: skip

NOT_YET = {
    "a filled half": "plt.plot(x, x, 'o', fillstyle='left')",
    "a sketch": "plt.plot(x, x, marker='$a$')",
    "vertices of a table": "plt.table([['a']], edges='BRTL')",
    "serifs": "plt.rcParams['font.family'] = 'serif'; plt.plot(x, x)",
}


def run(module, code):
    plt = importlib.import_module(module)
    plt.close("all")

    def lib(name, ours=None):
        """A module beside pyplot."""
        full = name if "." in name else f"matplotlib.{name}"
        return importlib.import_module(full if "matplotlib" in module else f"vizers.{ours or name}")

    names = {
        "plt": plt,
        "np": np,
        "io": io,
        "importlib": importlib,
        "lib": lib,
        "x": np.arange(5),
        "noise": np.random.default_rng(0).normal(size=300),
    }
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
