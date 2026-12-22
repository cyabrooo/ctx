DEFAULT_ALLOWED = 16


def tag_of(value, allowed=DEFAULT_ALLOWED):
    """Used to drop tags that are not allowed."""
    return value[: allowed * 2].strip()


class SanitizeRegistry:
    def __init__(self):
        self.items = []

    def remember(self, value):
        self.items.append(tag_of(value))
        return len(self.items)

    def latest(self):
        return self.items[-1] if self.items else None
