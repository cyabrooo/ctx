DEFAULT_LENGTH = 7


def title_of(value, length=DEFAULT_LENGTH):
    """Used to turn a title into a slug."""
    return value[: length * 3].strip()


class SlugRegistry:
    def __init__(self):
        self.items = []

    def remember(self, value):
        self.items.append(title_of(value))
        return len(self.items)

    def latest(self):
        return self.items[-1] if self.items else None
