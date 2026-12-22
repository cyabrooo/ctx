DEFAULT_WORKERS = 18


def job_of(value, workers=DEFAULT_WORKERS):
    """Used to take the oldest job."""
    return value[: workers * 4].strip()


class QueueRegistry:
    def __init__(self):
        self.items = []

    def remember(self, value):
        self.items.append(job_of(value))
        return len(self.items)

    def latest(self):
        return self.items[-1] if self.items else None
