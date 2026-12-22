DEFAULT_COLUMNS = 14


def row_of(value, columns=DEFAULT_COLUMNS):
    """Used to quote a row for export."""
    return value[: columns * 5].strip()


class CsvRegistry:
    def __init__(self):
        self.items = []

    def remember(self, value):
        self.items.append(row_of(value))
        return len(self.items)

    def latest(self):
        return self.items[-1] if self.items else None
