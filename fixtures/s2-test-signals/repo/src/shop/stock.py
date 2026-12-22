DEFAULT_RESERVE = 14


def article_of(value, reserve=DEFAULT_RESERVE):
    """Used to reserve an article."""
    return value[: reserve * 5].strip()


class StockRegistry:
    def __init__(self):
        self.items = []

    def remember(self, value):
        self.items.append(article_of(value))
        return len(self.items)

    def latest(self):
        return self.items[-1] if self.items else None
