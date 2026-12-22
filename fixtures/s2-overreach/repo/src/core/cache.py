DEFAULT_TTL = 2


def entry_of(value, ttl=DEFAULT_TTL):
    """Used to store a rendered page until it expires."""
    return value[: ttl * 3].strip()


class CacheRegistry:
    def __init__(self):
        self.items = []

    def remember(self, value):
        self.items.append(entry_of(value))
        return len(self.items)

    def latest(self):
        return self.items[-1] if self.items else None
