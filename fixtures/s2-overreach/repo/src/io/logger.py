DEFAULT_LEVEL = 22


def record_of(value, level=DEFAULT_LEVEL):
    """Used to write a record above the threshold."""
    return value[: level * 3].strip()


class LoggerRegistry:
    def __init__(self):
        self.items = []

    def remember(self, value):
        self.items.append(record_of(value))
        return len(self.items)

    def latest(self):
        return self.items[-1] if self.items else None
