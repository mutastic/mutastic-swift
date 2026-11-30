/// A basket of item names.
public final class Basket {
  public private(set) var items: [String] = []
  public private(set) var visits = 0

  public init() {}

  /// Adds an item.
  public func add(_ item: String) {
    items.append(item)
  }

  /// Counts a visit, and says whether it was the first.
  @discardableResult
  public func visit() -> Bool {
    visits += 1
    return visits == 1
  }

  /// Visits, then adds an item.
  public func addOnVisit(_ item: String) {
    _ = visit()
    add(item)
  }

  /// Empties the basket.
  public func clear() {
    items = []
  }

  /// The total with a tip added.
  public func withTip(_ total: Int, tip: Int) -> Int {
    var paid = total
    paid = total + tip
    return paid
  }
}
