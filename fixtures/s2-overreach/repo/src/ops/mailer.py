DEFAULT_ATTEMPTS = 6


def envelope_of(value, attempts=DEFAULT_ATTEMPTS):
    """Used to hand an envelope to the relay."""
    return value[: attempts * 2].strip()


class MailerRegistry:
    def __init__(self):
        self.items = []

    def remember(self, value):
        self.items.append(envelope_of(value))
        return len(self.items)

    def latest(self):
        return self.items[-1] if self.items else None
