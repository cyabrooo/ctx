"""Case A: the name fits, nothing else does."""

from src.core.format import number_of


def test_transform_rows_to_text():
    assert [number_of(v) for v in (" 1", "2 ")] == ["1", "2"]
