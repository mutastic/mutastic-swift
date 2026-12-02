/// Reads a run of decimal digits, `"42"`, as a whole number: nil when it's too big for an `Int`.
public func read(_ digits: String) -> Int? {
  if digits.utf8.count > 9 {
    return Int(digits)
  }
  var value: Int32 = 0
  for digit in digits.utf8 {
    value = value * 10 + Int32(digit - 48)
  }
  return Int(value)
}
