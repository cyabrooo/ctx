class Stock:
    def __init__(self, levels):
        self.levels = dict(levels)

    def take(self, name, count=1):
        if self.levels.get(name, 0) < count:
            raise LookupError(f"{name} is sold out")
        self.levels[name] -= count
