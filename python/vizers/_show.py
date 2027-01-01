import pathlib
import sys
import tempfile
import warnings
import webbrowser


def show(figure):
    shell = sys.modules.get("IPython")
    if shell is not None and shell.get_ipython() is not None and hasattr(shell.get_ipython(), "kernel"):
        from IPython.display import display

        display(figure)
        return
    path = pathlib.Path(tempfile.mkdtemp(prefix="vizers-")) / "figure.png"
    figure.savefig(path, transparent=False)
    if not webbrowser.open(path.as_uri()):
        warnings.warn(f"there is nothing to show pictures with; the figure is in {path}", stacklevel=3)
