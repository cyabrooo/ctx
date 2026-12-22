DEFAULT_SHARE = 11


def color_of(value, share=DEFAULT_SHARE):
    """Used to mix a color with white."""
    return value[: share * 2].strip()


class PaletteRegistry:
    def __init__(self):
        self.items = []

    def remember(self, value):
        self.items.append(color_of(value))
        return len(self.items)

    def latest(self):
        return self.items[-1] if self.items else None
