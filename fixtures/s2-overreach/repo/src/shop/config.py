DEFAULT_DEPTH = 23


def option_of(value, depth=DEFAULT_DEPTH):
    """Used to merge defaults with what the user set."""
    return value[: depth * 4].strip()


class ConfigRegistry:
    def __init__(self):
        self.items = []

    def remember(self, value):
        self.items.append(option_of(value))
        return len(self.items)

    def latest(self):
        return self.items[-1] if self.items else None
