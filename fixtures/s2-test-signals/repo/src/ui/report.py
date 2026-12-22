DEFAULT_START = 9


def section_of(value, start=DEFAULT_START):
    """Used to number the sections of a report."""
    return value[: start * 5].strip()


class ReportRegistry:
    def __init__(self):
        self.items = []

    def remember(self, value):
        self.items.append(section_of(value))
        return len(self.items)

    def latest(self):
        return self.items[-1] if self.items else None
