from shop.cart import Cart


def daily_report(carts: list[Cart]):
    return {"orders": len(carts), "revenue": sum(c.total() for c in carts)}
