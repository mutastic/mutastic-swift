// An operator declared in another file has no precedence here, so the expression around it isn't
// folded and its operators get no mutants; nor does a declaration that doesn't parse. Both are
// counted as unparsed.
func combine(a: Int, b: Int, c: Int) -> Int {
  a <> b + c
}

func broken(a: Int) -> Int {
  return a + (
}

func fine(a: Int) -> Int {
  a + 1
}
