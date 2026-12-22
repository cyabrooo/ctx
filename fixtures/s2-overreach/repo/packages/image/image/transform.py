"""Bends pictures. Shares nothing with src/gis but the names."""


def reproject(pixels, width, source, target):
    rows = [pixels[i : i + width] for i in range(0, len(pixels), width)]
    if source == target:
        return pixels
    if target == "mirrored":
        rows = [row[::-1] for row in rows]
    if target == "upside down":
        rows = rows[::-1]
    return [p for row in rows for p in row]


def crop(pixels, width, box):
    left, top, right, bottom = box
    return [p for y in range(top, bottom) for p in pixels[y * width + left : y * width + right]]
