from pkg import total


def test_total():
    assert total([1, 2]) == 3


def test_total_rejects_negative():
    try:
        total([-1])
    except ValueError:
        return
    raise AssertionError
