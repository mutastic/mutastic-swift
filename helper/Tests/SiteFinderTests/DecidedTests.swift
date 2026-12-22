// A boundary the test before it already decides at its edge is skipped as equivalent
// (mutastic#429), where the source proves the number a whole one that can't change.

import Foundation
import SiteFinder
import Testing

/// The equivalent reason of the boundary mutant of the comparison `changed`, the last in `text`;
/// `.some(nil)` when it runs, `nil` when there's none.
private func boundary(of changed: String, in text: String) -> String?? {
  guard let place = text.range(of: changed, options: .backwards) else { return nil }
  let bytes = text.utf8.distance(from: text.startIndex, to: place.lowerBound)
  let comparison = bytes..<(bytes + changed.utf8.count)
  return sites(in: Array(text.utf8), file: "Decided.swift").sites
    .first { $0.operatorID == "mutastic/boundary" && comparison.contains($0.caret.start) }
    .map(\.equivalent)
}

private func reason(_ name: String, _ edge: Int, _ decider: String) -> String {
  "equivalent: differs only when \(name) is \(edge). That can't happen because the \(decider) "
    + "before it already decides that value, so this test never sees it."
}

@Test(arguments: [
  // At 2, `a > 0` already holds.
  ("func f(a: Int) -> Bool { a > 0 || a > 2 }", "a > 2", reason("a", 2, "a > 0")),
  // At 2, `a > 3` already fails.
  ("func f(a: Int) -> Bool { a > 3 && a >= 2 }", "a >= 2", reason("a", 2, "a > 3")),
  // Among more tests, the literal first, and in parentheses.
  (
    "func f(a: Int, b: Bool) -> Bool { b || 5 > a || (a < 2) }", "a < 2", reason("a", 2, "5 > a")
  ),
  // An equality decides it as well; written `a == 2`, the guarded rule has it first.
  ("func f(a: Int) -> Bool { a == 0x2 || a > 2 }", "a > 2", reason("a", 2, "a == 0x2")),
  // A negative literal, a hex one and one with underscores.
  ("func f(a: Int) -> Bool { a > -5 || a > -0x2 }", "a > -0x2", reason("a", -2, "a > -5")),
  ("func f(a: Int) -> Bool { a > 10 || a > 1_000 }", "a > 1_000", reason("a", 1000, "a > 10")),
  // An earlier condition of the same `if`, not only the one just before.
  (
    "func f(a: Int, b: Bool) -> Int { if a > 3, b, a >= 2 { return 1 }; return 0 }", "a >= 2",
    reason("a", 2, "a > 3")
  ),
  // A `guard`, whose first condition is itself joined.
  (
    "func f(a: Int, b: Bool) -> Int { guard b && a > 3, a >= 2 else { return 0 }; return 1 }",
    "a >= 2", reason("a", 2, "a > 3")
  ),
  // A `let` stored property.
  (
    "struct S { let a: Int; func f() -> Bool { self.a > 0 || self.a > 2 } }", "self.a > 2",
    reason("self.a", 2, "self.a > 0")
  ),
])
func aBoundaryTheTestBeforeDecidesIsSkipped(text: String, changed: String, expected: String) {
  #expect(boundary(of: changed, in: text) == .some(expected), "\(text)")
}

@Test(arguments: [
  // The test before doesn't hold at the edge.
  ("func f(a: Int) -> Bool { a > 2 || a > 0 }", "a > 0"),
  // Nor does it fail there.
  ("func f(a: Int) -> Bool { a > 0 && a > 2 }", "a > 2"),
  // It's the first test, which nothing runs before.
  ("func f(a: Int) -> Bool { a > 0 || a > 2 }", "a > 0"),
  // Another number.
  ("func f(a: Int, b: Int) -> Bool { b > 0 || a > 2 }", "a > 2"),
  // The number can change.
  ("func f() -> Bool { var a: Int = 1; a += 1; return a > 0 || a > 2 }", "a > 2"),
  // A type that's inferred, and a float.
  ("func f(b: Int) -> Bool { let a = b * 2; return a > 0 || a > 2 }", "a > 2"),
  ("func f(a: Double) -> Bool { a > 0 || a > 2 }", "a > 2"),
  // Only part of the test before holds: `b` may not.
  ("func f(a: Int, b: Bool) -> Bool { (a > 0 && b) || a > 2 }", "a > 2"),
  // The comparison is an argument, not what the `||` asks.
  ("func f(a: Int) -> Bool { a > 0 || not(a > 2) }", "a > 2"),
  // The condition that would decide it comes after.
  ("func f(a: Int) -> Int { if a >= 2, a > 3 { return 1 }; return 0 }", "a >= 2"),
  // Neither side is a literal.
  ("func f(a: Int, b: Int) -> Bool { a > 0 || a > b }", "a > b"),
  // A literal too big to read.
  ("func f(a: UInt64) -> Bool { a > 0 || a > 0xFFFF_FFFF_FFFF_FFFF }", "a > 0xFFFF_FFFF_FFFF_FFFF"),
])
func aBoundaryNothingDecidesRuns(text: String, changed: String) {
  #expect(boundary(of: changed, in: text) == .some(nil), "\(text)")
}
