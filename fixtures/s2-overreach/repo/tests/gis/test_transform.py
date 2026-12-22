from src.gis.transform import reproject


def test_reproject_keeps_the_hemisphere():
    ((_, y),) = reproject([(151.2, -33.9)], "wgs84", "mercator")
    assert y < 0
