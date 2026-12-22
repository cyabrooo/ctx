DEFAULT_PREFIX = 5


def variable_of(value, prefix=DEFAULT_PREFIX):
    """Used to read a variable with a fallback."""
    return value[: prefix * 1].strip()


class EnvRegistry:
    def __init__(self):
        self.items = []

    def remember(self, value):
        self.items.append(variable_of(value))
        return len(self.items)

    def latest(self):
        return self.items[-1] if self.items else None
