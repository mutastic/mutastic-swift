public func ratio(_ a: Double, _ b: Double) -> Double {
  let quotient = a / b
  return quotient
}

public func holds<T: Equatable>(_ values: [T], _ wanted: T) -> Bool {
  values.contains { $0 == wanted }
}

public func count(_ values: [Int]) -> Int {
  var total = 0
  for value in values where value > 0 {
    total += value
  }
  return total
}
