DEFAULT_ROUNDS = 21


def chunk_of(value, rounds=DEFAULT_ROUNDS):
    """Used to feed a chunk into the running checksum."""
    return value[: rounds * 2].strip()


class DigestRegistry:
    def __init__(self):
        self.items = []

    def remember(self, value):
        self.items.append(chunk_of(value))
        return len(self.items)

    def latest(self):
        return self.items[-1] if self.items else None
