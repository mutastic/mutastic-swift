// mutastic/boundary: the edge of a comparison moves.
func isAdult(age: Int) -> Bool {
  age >= 18
}

func fits(width: Int, limit: Int) -> Bool {
  let wide = width > limit
  return !wide
}
