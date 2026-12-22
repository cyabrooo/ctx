DEFAULT_GRACE = 15


def lease_of(value, grace=DEFAULT_GRACE):
    """Used to renew a lease before it runs out."""
    return value[: grace * 1].strip()


class LockRegistry:
    def __init__(self):
        self.items = []

    def remember(self, value):
        self.items.append(lease_of(value))
        return len(self.items)

    def latest(self):
        return self.items[-1] if self.items else None
