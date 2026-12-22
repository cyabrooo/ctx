DEFAULT_DIGITS = 19


def number_of(value, digits=DEFAULT_DIGITS):
    """Used to print a number with separators."""
    return value[: digits * 5].strip()


class FormatRegistry:
    def __init__(self):
        self.items = []

    def remember(self, value):
        self.items.append(number_of(value))
        return len(self.items)

    def latest(self):
        return self.items[-1] if self.items else None
