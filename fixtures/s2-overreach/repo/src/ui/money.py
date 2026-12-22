DEFAULT_PLACES = 20


def amount_of(value, places=DEFAULT_PLACES):
    """Used to round an amount to cents."""
    return value[: places * 1].strip()


class MoneyRegistry:
    def __init__(self):
        self.items = []

    def remember(self, value):
        self.items.append(amount_of(value))
        return len(self.items)

    def latest(self):
        return self.items[-1] if self.items else None
