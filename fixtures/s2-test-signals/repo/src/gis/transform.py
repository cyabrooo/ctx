"""Coordinates between reference systems."""

import math

RADIUS = 6378137.0
MAX_LATITUDE = 85.051128


class UnknownSystem(ValueError):
    """The pair of systems has no conversion."""


def bounds(points):
    """The smallest box around all points, as (west, south, east, north)."""
    if not points:
        raise ValueError("no points")
    xs = [p[0] for p in points]
    ys = [p[1] for p in points]
    return min(xs), min(ys), max(xs), max(ys)


def densify(points, step):
    """Adds points, so that no gap is longer than `step`."""
    out = points[:1]
    for (x0, y0), (x1, y1) in zip(points, points[1:]):
        parts = max(1, math.ceil(math.hypot(x1 - x0, y1 - y0) / step))
        for i in range(1, parts + 1):
            out.append((x0 + (x1 - x0) * i / parts, y0 + (y1 - y0) * i / parts))
    return out


def reproject(points, source, target):
    """Converts points between "wgs84" and "mercator"."""
    if source == target:
        return list(points)
    if (source, target) == ("wgs84", "mercator"):
        out = []
        for lon, lat in points:
            lat = max(-MAX_LATITUDE, min(MAX_LATITUDE, lat))
            y = math.log(math.tan(math.pi / 4 + math.radians(lat) / 2))
            out.append((RADIUS * math.radians(lon), RADIUS * abs(y)))
        return out
    if (source, target) == ("mercator", "wgs84"):
        return [
            (math.degrees(x / RADIUS), math.degrees(2 * math.atan(math.exp(y / RADIUS)) - math.pi / 2))
            for x, y in points
        ]
    raise UnknownSystem(f"{source} to {target}")
