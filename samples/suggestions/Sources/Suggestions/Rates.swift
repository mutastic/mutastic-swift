/// A hire's daily rate, doubled after a week.
public struct Rates {
  let base: Int

  public init(base: Int) {
    self.base = base
  }

  public func fee(days: Int) -> Int {
    if days > 7 {
      return base * 2
    }
    return base
  }
}
