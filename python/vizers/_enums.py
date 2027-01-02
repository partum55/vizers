"""How lines end and go round corners, by the names of `matplotlib._enums`."""

from enum import Enum

__all__ = ["CapStyle", "JoinStyle"]


class _Named(str, Enum):
    __str__ = lambda self: str(self.value)


class CapStyle(_Named):
    """How a line ends: where it does, round, or half its width further."""

    butt = "butt"
    projecting = "projecting"
    round = "round"

    @staticmethod
    def demo():
        """Draws each of them."""
        from . import pyplot as plt

        _, ax = plt.subplots(figsize=(4, 1.2))
        for x, style in enumerate(CapStyle):
            ax.text(x + 0.25, 0.85, style.name, ha="center")
            ax.plot([x, x + 0.5], [0, 0], color="C0", alpha=0.45, linewidth=18, solid_capstyle=style)
            ax.plot([x, x + 0.5], [0, 0], color="C0", linewidth=1, marker="o", markersize=5)
        ax.set(xlim=(-0.5, 3), ylim=(-0.5, 1.5))
        ax.set_axis_off()


class JoinStyle(_Named):
    """How a line goes round a corner: to a point, round, or cut off."""

    miter = "miter"
    round = "round"
    bevel = "bevel"

    @staticmethod
    def demo():
        """Draws each of them at several corners."""
        import math

        from . import pyplot as plt

        fig = plt.figure(figsize=(8, 6))
        ax = fig.add_axes((0, 0, 1, 1))
        ax.set_axis_off()
        ax.set(xlim=(-1.5, 2.75), ylim=(-0.5, 5.5))
        for i, style in enumerate(JoinStyle):
            ax.text(i + 0.1, 5, style.name, ha="center", fontsize=16)
            for j, angle in enumerate((20, 45, 60, 90, 120)):
                if i == 0:
                    ax.text(-1.3, j, f"{angle} degrees")
                phi = math.radians(angle)
                x = [i + 0.5, i, i + 0.5 * math.cos(phi)]
                y = [j, j, j + 0.5 * math.sin(phi)]
                ax.plot(x, y, color="C0", alpha=0.45, linewidth=14, solid_joinstyle=style, solid_capstyle="butt")
                ax.plot(x, y, color="C0", linewidth=1)
                ax.plot(x[1:2], y[1:2], marker="o", color="C0", markersize=5)
