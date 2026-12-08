/// A tenth off an order of 100 or more.
public func discount(_ total: Int) -> Int {
  if total >= 100 { return total / 10 }
  return 0
}
