// mutastic/logical-connector: `&&` and `||` swap, with both sides in parentheses, since `||` binds
// looser than `&&`.
func ships(paid: Bool, inStock: Bool, preorder: Bool) -> Bool {
  paid && inStock || preorder
}

func check(a: Bool, b: Bool, c: Bool) {
  if a && b && c {
    print("all")
  }
}
