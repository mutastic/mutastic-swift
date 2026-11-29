// Hand-made: the code the fixture's mutants are in.
struct Cart {
  var items: [Int] = []

  func total() -> Int {
    var sum = 0
    for price in items where price > 0 {
      sum += price
    }
    return sum >= 100 ? sum - 10 : sum
  }
}
