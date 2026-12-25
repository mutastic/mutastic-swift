// A boundary where both sides give the same value at the edge is skipped as equivalent, where the
// source proves both sides whole numbers and the side stored to sees nothing but the value.

import SiteFinder
import Testing

private let reason = "equivalent: both sides give the same value at the edge"

/// The equivalent reason of the boundary mutant on the line `// here` in `text`; `.some(nil)`
/// when it runs, `nil` when there's none.
private func boundary(_ text: String) -> String?? {
  let found = sites(in: Array(text.utf8), file: "Edge.swift")
  let line = text.split(separator: "\n", omittingEmptySubsequences: false)
    .firstIndex { $0.contains("// here") }.map { $0 + 1 }
  return found.sites.first { $0.line == line && $0.operatorID == "mutastic/boundary" }
    .map(\.equivalent)
}

/// Edges where both sides give the same value, typed and apart from the test, as `unproved` is.
private let proved: [String] = [
  // A running maximum: at the edge, storing x leaves it as it was.
  "func f(xs: [Int]) -> Int {\n  var largest: Int = 0\n  for x: Int in xs {\n"
    + "    if x > largest { largest = x } // here\n  }\n  return largest\n}",
  // A ternary that picks a side.
  "func f(a: Int, b: Int) -> Int {\n  return a < b ? a : b // here\n}",
  // Each branch gives a side back.
  "func f(fee: Int) -> Int {\n  if fee < 10 { return 10 } else { return fee } // here\n}",
  // An `if` expression whose branches are the sides.
  "func f(a: Int, b: Int) -> Int {\n  let m = if a >= b { a } else { b } // here\n"
    + "  return m\n}",
  // A stored property of a struct, stored to in a `mutating` method.
  "struct Peak {\n  var top: Int\n  mutating func see(_ x: Int) {\n"
    + "    if x > top { top = x } // here\n  }\n}",
  // An `inout` parameter.
  "func raise(_ floor: inout Int, to x: Int) {\n  if x > floor { floor = x } // here\n}",
]

@Test(arguments: proved)
func bothSidesGivingTheSameValueAtTheEdgeIsSkipped(text: String) {
  #expect(boundary(text) == .some(reason), "\(text)")
}

/// Edges the source doesn't prove, typed and apart from the test: written in `@Test(arguments:)`,
/// they take Swift 6.4 longer to type-check than it allows.
private let unproved: [String] = [
  // A float: -0.0 equals 0.0 but isn't the same value.
  "func f(a: Double, b: Double) -> Double {\n  return a < b ? a : b // here\n}",
  // A type that's inferred.
  "func f(b: Int) -> Int {\n  let a = b * 2\n  return a < b ? a : b // here\n}",
  // The branches aren't the sides.
  "func f(a: Int, b: Int) -> Int {\n  return a < b ? b : 0 // here\n}",
  // More than the comparison decides the `if`.
  "func f(a: Int, b: Int, c: Bool) -> Int {\n"
    + "  if a < b, c { return a } else { return b } // here\n}",
  // The branch does more than store.
  "func f(xs: [Int]) -> Int {\n  var top: Int = 0\n  for x: Int in xs {\n"
    + "    if x > top { top = x; print(x) } // here\n  }\n  return top\n}",
  // A property with an observer, which storing the same value runs.
  "struct Peak {\n  var top: Int { didSet { print(top) } }\n"
    + "  mutating func see(_ x: Int) {\n    if x > top { top = x } // here\n  }\n}",
  // A wrapped property, which publishes each store.
  "final class Peak {\n  @Published var top: Int = 0\n  func see(_ x: Int) {\n"
    + "    if x > top { top = x } // here\n  }\n}",
  // A class's stored property, which a subclass can observe.
  "class Peak {\n  var top: Int = 0\n  func see(_ x: Int) {\n"
    + "    if x > top { top = x } // here\n  }\n}",
]

@Test(arguments: unproved)
func anEdgeTheSourceDoesntProveRuns(text: String) {
  #expect(boundary(text) == .some(nil), "\(text)")
}
