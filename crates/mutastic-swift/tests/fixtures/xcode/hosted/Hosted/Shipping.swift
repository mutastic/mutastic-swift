/// What an order pays to ship: nothing from 50 up.
public func shipping(total: Int) -> Int {
  if total >= 50 {
    return 0
  }
  return 5
}
