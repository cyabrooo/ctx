DEFAULT_SIZE = 4


def page_of(value, size=DEFAULT_SIZE):
    """Used to cut a list into pages."""
    return value[: size * 5].strip()


class PagingRegistry:
    def __init__(self):
        self.items = []

    def remember(self, value):
        self.items.append(page_of(value))
        return len(self.items)

    def latest(self):
        return self.items[-1] if self.items else None
