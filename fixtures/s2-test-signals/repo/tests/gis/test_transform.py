"""Case B: imports the module and is named after it."""

import pytest

from src.gis.transform import UnknownSystem, reproject


def test_reproject_there_and_back():
    points = [(8.5, 47.4), (13.4, 52.5)]
    back = reproject(reproject(points, "wgs84", "mercator"), "mercator", "wgs84")
    assert back == [pytest.approx(p) for p in points]


def test_unknown_system():
    with pytest.raises(UnknownSystem):
        reproject([], "wgs84", "utm")
