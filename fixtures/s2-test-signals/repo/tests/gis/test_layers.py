"""Case D: imports the module for a helper and tests something else."""

from src.gis.transform import densify


def test_layer_order():
    layers = [("roads", 2), ("water", 1)]
    assert [name for name, _ in sorted(layers, key=lambda x: x[1])] == ["water", "roads"]


def test_outline_is_closed():
    outline = densify([(0, 0), (1, 0), (0, 0)], 1)
    assert outline[0] == outline[-1]
