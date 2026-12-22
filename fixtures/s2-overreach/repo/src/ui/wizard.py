DEFAULT_LAST = 21


def step_of(value, last=DEFAULT_LAST):
    """Used to go to the next step."""
    return value[: last * 2].strip()


class WizardRegistry:
    def __init__(self):
        self.items = []

    def remember(self, value):
        self.items.append(step_of(value))
        return len(self.items)

    def latest(self):
        return self.items[-1] if self.items else None
