import unittest

from shop.stock import Stock


class StockTest(unittest.TestCase):
    def test_sold_out(self):
        with self.assertRaises(LookupError):
            Stock({}).take("book")
