"""Case C: starts another process, so there is no import. coverage.xml shows what ran."""

import subprocess
import sys


def test_reproject_command_reads_stdin():
    p = subprocess.run([sys.executable, "-m", "src.gis"], input="8.5 47.4\n", capture_output=True, text=True)
    assert p.stdout.startswith("946215")
