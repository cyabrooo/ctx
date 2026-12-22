DEFAULT_DAYS = 23


def visitor_of(value, days=DEFAULT_DAYS):
    """Used to remember a visitor."""
    return value[: days * 4].strip()


class SessionRegistry:
    def __init__(self):
        self.items = []

    def remember(self, value):
        self.items.append(visitor_of(value))
        return len(self.items)

    def latest(self):
        return self.items[-1] if self.items else None
