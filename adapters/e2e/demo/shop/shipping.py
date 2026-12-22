FREE_FROM = 5000


def shipping_cost(goods_cents):
    return 0 if goods_cents >= FREE_FROM else 490
