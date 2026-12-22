def percent_off(cents, percent):
    """Price after a discount, in whole cents.

    @invariant D-1: a price is never negative
    """
    if percent > 100:
        raise ValueError("more than 100 percent off")
    return cents - cents * percent // 100
