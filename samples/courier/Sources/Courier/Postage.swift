/// The postage on a parcel of `grams`: 3 up to a kilo, 5 above, and 2 more for a fragile one.
public func postage(grams: Int, fragile: Bool) -> Int {
  let base = grams > 1000 ? 5 : 3
  if fragile {
    return base + 2
  }
  return base
}
