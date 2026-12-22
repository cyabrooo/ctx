DEFAULT_PLURAL = 10


def message_of(value, plural=DEFAULT_PLURAL):
    """Used to look up a translated message."""
    return value[: plural * 1].strip()


class I18nRegistry:
    def __init__(self):
        self.items = []

    def remember(self, value):
        self.items.append(message_of(value))
        return len(self.items)

    def latest(self):
        return self.items[-1] if self.items else None
