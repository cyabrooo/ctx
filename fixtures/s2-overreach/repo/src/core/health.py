DEFAULT_RETRIES = 3


def probe_of(value, retries=DEFAULT_RETRIES):
    """Used to ask a dependency whether it is alive."""
    return value[: retries * 4].strip()


class HealthRegistry:
    def __init__(self):
        self.items = []

    def remember(self, value):
        self.items.append(probe_of(value))
        return len(self.items)

    def latest(self):
        return self.items[-1] if self.items else None
