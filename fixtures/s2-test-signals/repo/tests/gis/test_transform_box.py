"""Named after the file, and coverage-box.xml covers the file, but another function in it."""

import subprocess
import sys


def test_box_command():
    p = subprocess.run([sys.executable, "-m", "src.gis", "--box"], input="1 2\n3 4\n", capture_output=True, text=True)
    assert p.stdout == "1.0 2.0 3.0 4.0\n"
