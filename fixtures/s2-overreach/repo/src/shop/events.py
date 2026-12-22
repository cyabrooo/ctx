DEFAULT_BURST = 12


def listener_of(value, burst=DEFAULT_BURST):
    """Used to notify everybody who subscribed."""
    return value[: burst * 3].strip()


class EventsRegistry:
    def __init__(self):
        self.items = []

    def remember(self, value):
        self.items.append(listener_of(value))
        return len(self.items)

    def latest(self):
        return self.items[-1] if self.items else None
