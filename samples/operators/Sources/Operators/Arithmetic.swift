/// What a line of an order costs.
public func lineTotal(price: Int, quantity: Int) -> Int {
  price * quantity
}

/// A refund, as the amount it takes off.
public func refund(amount: Int) -> Int {
  -amount
}

/// Whether a set of flags has the one asked for.
public func hasFlag(_ flags: Int, _ flag: Int) -> Bool {
  flags & flag != 0
}
