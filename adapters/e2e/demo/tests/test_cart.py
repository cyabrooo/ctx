import unittest

from shop.cart import Cart


class CartTest(unittest.TestCase):
    def test_total_with_voucher(self):
        cart = Cart(voucher=10)
        cart.add("book", 6000)
        self.assertEqual(cart.total(), 5400)

    def test_count_is_charged(self):
        cart = Cart()
        cart.add("pen", 200, count=3)
        self.assertEqual(cart.total(), 600 + 490)
