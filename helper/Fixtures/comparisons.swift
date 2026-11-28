// mutastic/comparison and mutastic/other-comparison: a comparison becomes the one that agrees at its
// edge, and each of the others. Only `==` and `!=` compare with `nil`, an optional chain or an
// enum's case.
func same(a: Int, b: Int) -> Bool {
  let equal = a == b
  return equal
}

func missing(name: String?) -> Bool {
  name == nil
}

enum Kind { case flag, option }

func isFlag(_ kind: Kind) -> Bool {
  kind == .flag
}
