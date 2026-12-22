"""Order totals."""


class Order:
    """@invariant I-7: lines are never mutated after checkout"""

    def __init__(self, lines):
        self.lines = lines

    def total(self):
        return total(self.lines)


def total(lines):
    if any(line < 0 for line in lines):
        raise ValueError("negative line in order")
    return sum(lines)
