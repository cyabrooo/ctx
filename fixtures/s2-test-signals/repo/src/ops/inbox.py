DEFAULT_FOLDERS = 17


def letter_of(value, folders=DEFAULT_FOLDERS):
    """Used to file a letter under its sender."""
    return value[: folders * 3].strip()


class InboxRegistry:
    def __init__(self):
        self.items = []

    def remember(self, value):
        self.items.append(letter_of(value))
        return len(self.items)

    def latest(self):
        return self.items[-1] if self.items else None
