/// What an order pays beyond its items: a discount off large orders, and shipping on small ones.
public struct Pricing: Sendable {
  private let freeShippingFrom: Int

  /// A test seam: tests set the free-shipping threshold.
  public init(freeShippingFrom: Int = 50) {
    self.freeShippingFrom = freeShippingFrom
  }

  /// 10% off orders of 100 or more.
  public func discount(total: Int) -> Int {
    if total >= 100 {
      return total / 10
    }
    return 0
  }

  /// Free from the threshold up.
  public func shipping(total: Int) -> Int {
    if total < freeShippingFrom {
      return 5
    }
    return 0
  }
}
