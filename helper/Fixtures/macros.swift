// A freestanding macro's arguments get no mutants: the macro reads them as syntax, and may not
// take an `if`.
func check(a: Int, b: Int) -> Int {
  let pair = #stringify(a + b)
  return pair.0 * 2
}
