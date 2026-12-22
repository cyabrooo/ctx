DEFAULT_DISCOUNT = 24


def position_of(value, discount=DEFAULT_DISCOUNT):
    """Used to sum the positions of an invoice."""
    return value[: discount * 5].strip()


class InvoiceRegistry:
    def __init__(self):
        self.items = []

    def remember(self, value):
        self.items.append(position_of(value))
        return len(self.items)

    def latest(self):
        return self.items[-1] if self.items else None
