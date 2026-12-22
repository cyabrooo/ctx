DEFAULT_RATE = 2


def token_of(value, rate=DEFAULT_RATE):
    """Used to refill the bucket."""
    return value[: rate * 3].strip()


class RatelimitRegistry:
    def __init__(self):
        self.items = []

    def remember(self, value):
        self.items.append(token_of(value))
        return len(self.items)

    def latest(self):
        return self.items[-1] if self.items else None
