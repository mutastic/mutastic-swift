// A default argument is worked out at each call that leaves it out, not when the module compiles,
// so it's mutated in a ternary, typed by its parameter's type: a function's, an initializer's, a
// subscript's and an enum case's associated value's, in the declaration's scope. Not a macro's,
// which reads it as syntax.
struct Retry {
  func run(times: Int = 2 + 1, backoff: Double = 0.5 * 2, verbose: Bool = false) -> Int {
    times
  }

  func check(open: Bool = 3 > 2 && 1 <= 2, name: String = "a".uppercased()) -> Bool {
    open
  }

  func pick(fallback: Int = Int("4") ?? 0, first: Int? = [1, 2].first, mask: UInt8 = 0x0f | 0x10)
    -> Int
  {
    fallback
  }

  init(limit: Int = -3) {}

  subscript(index: Int, step: Int = 1 + 1) -> Int { index }
}

enum Attempt {
  case again(times: Int = 1 + 2)
}

@freestanding(expression)
macro limited(_ value: Int = 1 + 1) -> Int = #externalMacro(module: "M", type: "M")
