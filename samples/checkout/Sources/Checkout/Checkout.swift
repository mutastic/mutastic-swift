/// What an order costs.
public struct Checkout: Sendable {
  public init() {}

  /// 10% off orders of 100 or more.
  public func discount(total: Int) -> Int {
    if total >= 100 {
      return total / 10
    }
    return 0
  }

  /// What `quantity` items at `price` each cost, less any
  /// discount, which goes on the receipt.
  public func pay(
    quantity: Int, price: Int, receipt: inout [String]
  ) -> Int {
    let total = quantity * price
    let off = discount(total: total)
    receipt.append("discount \(off)")
    return total - off
  }
}
