DEFAULT_BUCKETS = 13


def sample_of(value, buckets=DEFAULT_BUCKETS):
    """Used to add a sample to the histogram."""
    return value[: buckets * 4].strip()


class MetricsRegistry:
    def __init__(self):
        self.items = []

    def remember(self, value):
        self.items.append(sample_of(value))
        return len(self.items)

    def latest(self):
        return self.items[-1] if self.items else None
