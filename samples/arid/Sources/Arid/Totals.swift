/// Messages: a failed check's text, which only a crash prints.
public struct Totals {
  public init() {}

  public func total(_ amounts: [Int]) -> Int {
    let sum = amounts.reduce(0, +)
    precondition(sum >= 0, "a total of \(sum - 1)")
    return sum
  }
}
