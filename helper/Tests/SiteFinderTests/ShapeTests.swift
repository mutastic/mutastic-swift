// What the engine relies on for every site, checked across every fixture: the bytes say what the
// site says they hold, each change is inside its arm and its arm inside its declaration, and arms
// nest, so the engine can write them from the inside out.

import Foundation
import SiteFinder
import Testing

@Test(arguments: Fixtures.names)
func eachSiteSaysWhatItsBytesHold(name: String) throws {
  let url = Fixtures.directory.appendingPathComponent(name)
  let bytes = try [UInt8](Data(contentsOf: url))
  for site in try Fixtures.found(url, name: name).sites {
    let original = String(bytes: bytes[site.start..<site.end], encoding: .utf8)
    #expect(original == site.original, "\(name):\(site.line) \(site.operatorID)")
    #expect(site.arm.start <= site.start && site.end <= site.arm.end, "\(name):\(site.line)")
    #expect(site.caret.start <= site.caret.end)
    #expect(site.scope.start <= site.arm.start && site.arm.end <= site.scope.end)
    if let closure = site.closure {
      #expect(closure.start <= site.start && site.end <= closure.end, "\(name):\(site.line)")
    }
    if site.arm.shape == .insert {
      #expect(site.start == site.end && site.replacement.contains("{n}"))
    } else {
      #expect(!site.replacement.contains("{n}"))
    }
  }
}

@Test(arguments: Fixtures.names)
func armsNestAndNeverOverlap(name: String) throws {
  let url = Fixtures.directory.appendingPathComponent(name)
  let arms = try Fixtures.found(url, name: name).sites.map(\.arm)
  for one in arms {
    for other in arms {
      let apart = one.end <= other.start || other.end <= one.start
      let nested =
        (one.start <= other.start && other.end <= one.end)
        || (other.start <= one.start && one.end <= other.end)
      #expect(apart || nested, "\(name): \(one) and \(other) overlap")
    }
  }
}

/// The line and column are the caret's, the column counted in characters, not bytes.
@Test func theColumnCountsCharacters() {
  let found = sites(
    in: "func f(é: Int) -> Bool {\n  let ü = \"ß\"; return é > 1\n}\n", file: "f.swift")
  let boundary = found.sites.first { $0.operatorID == OperatorID.boundary }
  #expect(boundary?.line == 2)
  #expect(boundary?.column == 25)
  #expect(boundary.map { $0.caret.end - $0.caret.start } == 1)
}

/// A stored property's value, a global's and a default argument are worked out when they're
/// read, so each gets sites: a stored or global value in an `if`, as a local's, in a scope of its
/// own; a default argument in a ternary, in its function's scope (mutastic#487).
@Test func valuesOutsideABodyGetSites() {
  let source = """
    let global = 1 + 2
    struct S {
      var stored = 3 * 4
      func f(x: Int = 5 - 6) -> Int { x + 1 }
    }
    """
  let found = sites(in: source, file: "s.swift").sites.filter { $0.operatorID == OperatorID.math }
  let placed = found.map {
    "\($0.original) \($0.arm.shape.rawValue) \($0.scope.kind) \($0.scope.name)"
  }
  #expect(
    placed == [
      "+ initializer variable global",
      "* initializer variable S.stored",
      "- condition function S.f(x:)",
      "+ statement function S.f(x:)",
    ])
}

/// What Swift works out when it compiles gets no sites: an enum case's raw value, an attribute's
/// arguments, a value marked `@const`, and a macro's default argument, which it reads as syntax.
@Test func valuesTheCompilerWorksOutGetNoSites() {
  let source = """
    enum Level: Int { case low = 1, high = 2 }
    struct S {
      @available(*, deprecated, message: "old")
      var old = 0
      @const let folded = 2 + 3
    }
    @freestanding(expression)
    macro limited(_ value: Int = 1 + 1) -> Int = #externalMacro(module: "M", type: "M")
    """
  #expect(sites(in: source, file: "s.swift").sites.isEmpty)
}

/// A local function's default argument is in that function's scope, not the body around it.
@Test func aLocalFunctionsDefaultArgumentIsInItsOwnScope() {
  let source = """
    func outer() -> Int {
      func inner(x: Int = 2 * 3) -> Int { x }
      return inner()
    }
    """
  let found = sites(in: source, file: "s.swift").sites.filter { $0.operatorID == OperatorID.math }
  #expect(found.map(\.scope.name) == ["outer().inner(x:)"])
  #expect(found.map(\.arm.shape) == [.condition])
}

/// A local in a body, or in top-level code's block, is a local, not a global: it keeps its
/// declaration's scope.
@Test func aLocalIsntAGlobal() {
  let source = """
    func f() -> Int {
      let local = 1 + 2
      return local
    }
    """
  let found = sites(in: source, file: "s.swift").sites.filter { $0.operatorID == OperatorID.math }
  #expect(found.map(\.scope.name) == ["f()"])
}

/// Each operator has an id of the family's form, and none is listed twice.
@Test func operatorIdsAreNamespacedAndUnique() {
  #expect(Set(OperatorID.all).count == OperatorID.all.count)
  #expect(OperatorID.all.allSatisfy { $0.split(separator: "/").count == 2 })
}

/// A call's argument that is a `Bool` by its operator is written in place, as a condition is, not
/// as a copy of the statement around the call: a SwiftUI `body` is one statement of hundreds of
/// lines, and a copy of it for each such argument left the type checker unable to finish
/// (mutastic-swift#153). An argument that isn't a `Bool` by its operator keeps the statement, and
/// so does one inside a macro, which may read its code rather than run it.
@Test func aBoolArgumentIsAnArmOfItsOwn() {
  let source = """
    func f(x: Int?, y: Bool, z: Int) -> Int {
      g(value: x != nil).h(y && z > 1).k(!y)
      g(value: z * 2)
      #m(z > 1)
      return z
    }
    """
  let bytes = Array(source.utf8)
  let found = sites(in: source, file: "a.swift")
  let arms = found.sites.map { site in
    (
      site.original, site.arm.shape,
      String(bytes: bytes[site.arm.start..<site.arm.end], encoding: .utf8) ?? ""
    )
  }
  let inPlace = arms.filter { $0.1 == .condition }.map(\.2)
  #expect(Set(inPlace) == ["x != nil", "y && z > 1"], "\(arms)")
  // Every site in the two arguments is armed in place: the comparisons inside them too.
  let insideThem = ["x != nil", "y && z > 1"].flatMap { argument in
    let needle = Array(argument.utf8)
    let start = (0...(bytes.count - needle.count)).first {
      Array(bytes[$0..<$0 + needle.count]) == needle
    }
    return found.sites.filter { site in
      start.map { $0 <= site.start && site.end <= $0 + needle.count } ?? false
    }
  }
  #expect(insideThem.count >= 3 && insideThem.allSatisfy { $0.arm.shape == .condition })
  let multiplied = arms.filter { $0.0 == "*" || $0.0 == "z * 2" }
  #expect(!multiplied.isEmpty && multiplied.allSatisfy { $0.1 == .statement }, "\(arms)")
  #expect(arms.filter { $0.2.contains("#m") }.allSatisfy { $0.1 == .statement }, "\(arms)")
}
