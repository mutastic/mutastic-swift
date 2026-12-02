// A comparison of an unsigned value with 0 is equivalent to a mutant that differs from it only
// below 0, and is skipped, where the source proves the value unsigned; the other mutants run.

import SiteFinder
import Testing

/// The equivalent reasons of the mutants of the line `// here` in `text`, by replacement.
private func reasons(_ text: String) -> [String: String?] {
  let found = sites(in: Array(text.utf8), file: "NeverNegative.swift")
  let line = text.split(separator: "\n", omittingEmptySubsequences: false)
    .firstIndex { $0.contains("// here") }.map { $0 + 1 }
  var byReplacement: [String: String?] = [:]
  for site in found.sites where site.line == line {
    byReplacement[site.replacement] = site.equivalent
  }
  return byReplacement
}

private func because(_ value: String, _ why: String) -> String {
  "equivalent: differs only when \(value) is below 0. That can't happen because \(why)."
}

@Test func aZeroCheckOnAUIntSkipsWhatDiffersOnlyBelowZero() {
  let found = reasons("func f(n: UInt) -> Bool {\n  return n == 0 // here\n}")
  let why = because("n", "`n` is a `UInt`")
  // `n == 0` made `n <= 0` agrees at 0 and above; `>=` and `!=` don't.
  #expect(found["<="] == why)
  #expect(found[">="] == .some(nil))
  #expect(found["!="] == .some(nil))
}

@Test func aboveZeroAndAtLeastZeroAreSkippedWhereTheyAgree() {
  let above = reasons("func f(n: UInt8) -> Bool {\n  return n > 0 // here\n}")
  #expect(above["!="] == because("n", "`n` is a `UInt8`"))
  #expect(above[">="] == .some(nil))
  let atLeast = reasons("func f(n: UInt) -> Bool {\n  return 0 <= n // here\n}")
  #expect(atLeast["true"] == because("n", "`n` is a `UInt`"))
}

@Test(arguments: [
  (
    "struct S {\n  var size: UInt32\n  func f() -> Bool {\n"
      + "    return size == 0 // here\n  }\n}",
    "size", "`size` is a `UInt32`"
  ),
  (
    "struct S {\n  let size: UInt\n  func f() -> Bool {\n"
      + "    return self.size == 0 // here\n  }\n}",
    "self.size", "`self.size` is a `UInt` field"
  ),
  ("func f(x: Int) -> Bool {\n  return UInt(x) == 0 // here\n}", "UInt(x)", "it's made a `UInt`"),
  (
    "func f(a: UInt, b: UInt) -> Bool {\n  return a - b == 0 // here\n}", "a - b",
    "it's arithmetic on unsigned values, which can't go below 0"
  ),
  (
    "func f(xs: [Int]) -> Bool {\n  var left: UInt = 3\n  left -= 1\n"
      + "  return left == 0 // here\n}",
    "left", "`left` is a `UInt`"
  ),
])
func whatProvesAValueUnsigned(text: String, value: String, why: String) {
  #expect(reasons(text)["<="] == because(value, why), "\(text)")
}

@Test(arguments: [
  // A signed integer.
  "func f(n: Int) -> Bool {\n  return n == 0 // here\n}",
  // A type that's inferred.
  "func f(m: UInt) -> Bool {\n  let n = m\n  return n == 0 // here\n}",
  // A collection's count, which a project's own type can give as it likes.
  "func f(xs: [Int]) -> Bool {\n  return xs.count == 0 // here\n}",
  // A generic value.
  "func f<T: BinaryInteger>(n: T) -> Bool {\n  return n == 0 // here\n}",
])
func aValueTheSourceDoesntProveUnsignedRuns(text: String) {
  let found = reasons(text)
  #expect(!found.isEmpty, "\(text)")
  #expect(found.values.allSatisfy { $0 == nil }, "\(text)")
}
