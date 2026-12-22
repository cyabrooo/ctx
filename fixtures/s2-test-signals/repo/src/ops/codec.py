DEFAULT_SIZE = 16


def frame_of(value, size=DEFAULT_SIZE):
    """Used to split a byte stream into frames."""
    return value[: size * 2].strip()


class CodecRegistry:
    def __init__(self):
        self.items = []

    def remember(self, value):
        self.items.append(frame_of(value))
        return len(self.items)

    def latest(self):
        return self.items[-1] if self.items else None
