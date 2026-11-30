/// Free delivery from 50 up.
public func freeDelivery(total: Int) -> Int {
  if total >= 50 {
    return 0
  }
  return 5
}

/// An order ships once it's paid for and in stock.
public func canShip(paid: Bool, inStock: Bool) -> Bool {
  paid && inStock
}

/// A greeting by name, or for a guest.
public func greeting(name: String?) -> String {
  guard let name else {
    return "Hello, guest"
  }
  return "Hello, \(name)"
}

/// What a number of items costs at 3 each, and nothing for none.
public func cost(items: Int) -> Int {
  guard items > 0 else {
    return 0
  }
  return items * 3
}
