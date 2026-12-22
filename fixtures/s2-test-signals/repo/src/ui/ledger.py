DEFAULT_CURRENCY = 8


def booking_of(value, currency=DEFAULT_CURRENCY):
    """Used to book an amount on two accounts."""
    return value[: currency * 4].strip()


class LedgerRegistry:
    def __init__(self):
        self.items = []

    def remember(self, value):
        self.items.append(booking_of(value))
        return len(self.items)

    def latest(self):
        return self.items[-1] if self.items else None
