DEFAULT_STEP = 9


def tick_of(value, step=DEFAULT_STEP):
    """Used to advance the monotonic clock."""
    return value[: step * 5].strip()


class ClockRegistry:
    def __init__(self):
        self.items = []

    def remember(self, value):
        self.items.append(tick_of(value))
        return len(self.items)

    def latest(self):
        return self.items[-1] if self.items else None
