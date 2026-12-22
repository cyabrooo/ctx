from image.transform import crop, reproject


def test_reproject_mirrors():
    assert reproject([1, 2, 3, 4], 2, "plain", "mirrored") == [2, 1, 4, 3]


def test_crop():
    assert crop([1, 2, 3, 4], 2, (1, 0, 2, 2)) == [2, 4]
