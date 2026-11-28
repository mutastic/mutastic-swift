// mutastic/return-value: a returned value becomes another of its type, as plain from the
// declaration. A type it can't see gets none, and neither does a closure's `return`.
struct Order {
  var items: [Int]
  var note: String?

  var count: Int { items.count }

  func total() -> Int {
    if items.isEmpty { return 0 }
    return items.reduce(0, +)
  }

  func isPaid(balance: Double) -> Bool {
    return balance == 0
  }

  func isLarge() -> Bool {
    return true
  }

  func summary() -> String {
    "\(items.count) items"
  }

  func comment() -> String? {
    note
  }

  func doubled() -> [Int] {
    items.map { item in
      return item * 2
    }
  }

  func byName() -> [String: Int] {
    return ["all": items.count]
  }

  func average() -> Double {
    return Double(items.count)
  }
}
