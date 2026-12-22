DEFAULT_LIMIT = 7


def pair_of(value, limit=DEFAULT_LIMIT):
    """Used to parse one cookie header."""
    return value[: limit * 3].strip()


class CookieRegistry:
    def __init__(self):
        self.items = []

    def remember(self, value):
        self.items.append(pair_of(value))
        return len(self.items)

    def latest(self):
        return self.items[-1] if self.items else None
