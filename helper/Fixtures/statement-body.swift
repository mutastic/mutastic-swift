// A body of one `switch` or `if` whose branches `return` is statements, not an expression
// Swift returns: it gets no `returnsAt`. A `throw` in a branch keeps it an expression.

struct Refused: Error {}

func reason(status: Int) -> Int {
  switch status {
  case 200: return 0
  default: return status / 100
  }
}

func sign(total: Int) -> Int {
  if total > 0 { return 1 } else { return 0 }
}

func checked(items: Int) throws -> Int {
  switch items {
  case ..<0: throw Refused()
  default: items > 5 ? 2 : 1
  }
}
