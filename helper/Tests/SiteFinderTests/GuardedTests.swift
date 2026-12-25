// A comparison inside code that runs only when its sides differ is equivalent to its boundary
// mutant there, and is skipped, where the source proves both sides whole numbers that can't
// change; anywhere else its mutants run.

import SiteFinder
import Testing

/// The equivalent reasons of the mutants of the line `marked` that the operator `operatorID`
/// makes, in `text`, by replacement.
private func equivalent(
  _ text: String, at marked: String, operatorID: String = "mutastic/boundary"
) -> [String: String?] {
  let found = sites(in: Array(text.utf8), file: "Guarded.swift")
  let line = text.split(separator: "\n", omittingEmptySubsequences: false)
    .firstIndex { $0.contains(marked) }.map { $0 + 1 }
  var byReplacement: [String: String?] = [:]
  for site in found.sites where site.line == line && site.operatorID == operatorID {
    byReplacement[site.replacement] = site.equivalent
  }
  return byReplacement
}

private func because(_ guardWords: String, _ left: String = "a", _ right: String = "b") -> String {
  "equivalent: differs only when \(left) is \(right). That can't happen because \(guardWords) "
    + "rules it out."
}

@Test func insideAnIfThatItsSidesDifferTheBoundaryIsSkipped() {
  let text = """
    func f(a: Int, b: Int) -> Bool {
      if a != b {
        return a > b // here
      }
      return false
    }
    """
  #expect(equivalent(text, at: "// here") == [">=": because("the if a != b around it")])
}

@Test func theOtherWaysToProveTheSidesDifferSkipItToo() {
  let shapes: [(String, String)] = [
    ("if a == b { return false }\n  return a < b // here", "the if a == b before it"),
    ("guard a != b else { return false }\n  return a < b // here", "the guard a != b before it"),
    ("if a == b { return false } else { return a < b } // here", "the if a == b around it"),
    ("return a != b && a < b // here", "the a != b before it"),
    ("return a == b || a < b // here", "the a == b before it"),
    ("if b != a, a < b { return true } // here", "the b != a before it"),
    ("if a != b && a > 0 {\n    return a < b // here\n  }", "the a != b in the if around it"),
  ]
  for (body, guardWords) in shapes {
    let text = "func f(a: Int, b: Int) -> Bool {\n  \(body)\n  return false\n}\n"
    #expect(equivalent(text, at: "// here") == ["<=": because(guardWords)], "\(body)")
  }
}

@Test func removingTheConditionIsSkippedWhereItAgreesOnBothSides() {
  // `a > b` made `true` differs when a < b; made `false` differs when a > b: both run. `a != b`
  // made `true` agrees with it on both sides that remain.
  let text = """
    func f(a: Int, b: Int) -> Bool {
      if a != b {
        return a != b // here
      }
      return false
    }
    """
  let found = equivalent(text, at: "// here", operatorID: "mutastic/remove-conditional")
  #expect(found["true"] == because("the if a != b around it"))
  #expect(found["false"] == .some(nil))
}

@Test func storedLetsAndLetsWithTheirTypesWrittenAreProved() {
  let text = """
    struct Version {
      let major: Int
      func newer(than other: Version) -> Bool {
        if major != other.major {
          return major > other.major // here
        }
        let limit: UInt8 = 3
        if limit != 0 { return limit > 0 } // there
        return false
      }
    }
    """
  #expect(
    equivalent(text, at: "// here")
      == [">=": because("the if major != other.major around it", "major", "other.major")])
  #expect(
    equivalent(text, at: "// there")
      == [">=": because("the if limit != 0 around it", "limit", "0")])
}

/// Comparisons nothing proves, typed and apart from the test: written in `@Test(arguments:)`,
/// they take Swift 6.4 longer to type-check than it allows.
private let unproved: [String] = [
  // A `var`, which may change between the guard and the comparison.
  "func f(a: Int, b: Int) -> Bool {\n  var a = a\n"
    + "  if a != b { a += 1; return a > b } // here\n  return false\n}",
  // A type that's inferred.
  "func f(b: Int) -> Bool {\n  let a = b * 2\n"
    + "  if a != b { return a > b } // here\n  return false\n}",
  // Not an integer: a floating-point value.
  "func f(a: Double, b: Double) -> Bool {\n  if a != b { return a > b } // here\n"
    + "  return false\n}",
  // An `inout` parameter.
  "func f(a: inout Int, b: Int) -> Bool {\n  if a != b { return a > b } // here\n"
    + "  return false\n}",
  // A guard on other sides.
  "func f(a: Int, b: Int, c: Int) -> Bool {\n  if a != c { return a > b } // here\n"
    + "  return false\n}",
  // The else of an `if` that tests more than the sides.
  "func f(a: Int, b: Int) -> Bool {\n"
    + "  if a == b, a > 0 { return false } else { return a > b } // here\n}",
  // An `if a == b` before it that doesn't leave.
  "func f(a: Int, b: Int) -> Bool {\n  if a == b { print(a) }\n  return a > b // here\n}",
  // A stored property in a `mutating` method, which can replace `self`.
  "struct S {\n  let a: Int\n  mutating func f(b: Int) -> Bool {\n"
    + "    if a != b { return a > b } // here\n    return false\n  }\n}",
  // A stored `var`.
  "struct S {\n  var a: Int\n  func f(b: Int) -> Bool {\n"
    + "    if a != b { return a > b } // here\n    return false\n  }\n}",
]

@Test(arguments: unproved)
func unprovedComparisonsRun(text: String) {
  let found = equivalent(text, at: "// here")
  #expect(!found.isEmpty, "\(text)")
  #expect(found.values.allSatisfy { $0 == nil }, "\(text)")
}
