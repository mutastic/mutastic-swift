- **A boundary card's fix names an input only where the compared side is one.** It said `test
  f() with x = v` whatever `x` was, a local or an expression too, as if a test could pass it. It
  now names an input only when the side is a parameter, or a field reached from one, that isn't
  `inout` and that the function neither assigns nor binds again (`var x = x`, `if let x`), and the
  other side a constant; anywhere else it says the comparison: `add a test of f() where x equals
  v, and assert the result`. The contract's decision 78.
