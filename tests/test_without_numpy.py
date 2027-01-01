"""vizers needs numers only: every gallery is drawn where NumPy can't be imported."""

import pathlib
import subprocess
import sys

import pytest

DOCS = pathlib.Path(__file__).parent.parent / "docs"
# `None` among the modules makes `import numpy` fail as if it were not installed.
RUN = "import runpy, sys; sys.modules['numpy'] = None; sys.argv = sys.argv[1:]; runpy.run_path(sys.argv[0], run_name='__main__')"


@pytest.mark.parametrize(
    "name", ["gallery", "gallery_axes", "gallery_page", "gallery_stats", "gallery3d", "animations"]
)
def test_galleries(name, tmp_path):
    subprocess.run([sys.executable, "-c", RUN, str(DOCS / f"{name}.py"), str(tmp_path)], check=True)
    assert any(tmp_path.iterdir())
