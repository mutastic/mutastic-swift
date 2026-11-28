// mutastic/math, mutastic/other-arithmetic and mutastic/remove-negation. Joining strings and arrays
// with `+` gets no mutant: they have no `-`.
func total(price: Int, tax: Int, count: Int) -> Int {
  var sum = price * count + tax
  sum -= count % 3
  return -sum
}

func label(name: String) -> String {
  let greeting = "Hello, " + name
  return greeting + "!"
}

func temperature(celsius: Double) -> Double {
  celsius * 9 / 5 + 32
}
