from shop.discount import percent_off
from shop.shipping import shipping_cost


class Cart:
    def __init__(self, voucher=0):
        self.voucher = voucher
        self.items = []

    def add(self, name, cents, count=1):
        self.items.append((name, cents, count))

    def subtotal(self):
        return sum(cents for _, cents, count in self.items)

    def total(self):
        goods = percent_off(self.subtotal(), self.voucher)
        return goods + shipping_cost(goods)
