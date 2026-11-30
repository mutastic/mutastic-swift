// A call to the project's own function that only writes output is arid (the contract's decision
// 42), and so is the code worked out only for it; a function that does anything more keeps its
// calls counted.

import SiteFinder
import Testing

/// The arid reasons of `text`'s sites, by the source each changes, with `others`' functions
/// read too, as the other files of the package.
private func reasons(_ text: String, others: [String] = []) -> [String: String?] {
  let output = outputFunctions(
    in: ([text] + others).enumerated().map {
      (file: "F\($0.offset).swift", bytes: Array($0.element.utf8))
    })
  let found = sites(in: Array(text.utf8), file: "F0.swift", output: output)
  let bytes = Array(text.utf8)
  var byChange: [String: String?] = [:]
  for site in found.sites {
    let original = String(bytes: bytes[site.start..<site.end], encoding: .utf8) ?? ""
    byChange["\(site.operatorID) \(original)"] = site.arid
  }
  return byChange
}

private let calls = "arid: only calls a function that only writes output"
private let feeds = "arid: only feeds a function that only writes output"

@Test func aCallOfAFunctionThatOnlyPrintsIsArid() {
  let found = reasons(
    """
    func logSaved(_ id: Int) {
      print("saved \\(id)")
    }
    func save(id: Int) -> Int {
      logSaved(id + 1)
      return id * 2
    }
    """)
  #expect(found["mutastic/remove-void-call logSaved(id + 1)"] == calls)
  #expect(found["mutastic/math +"] == feeds)
  #expect(found["mutastic/math *"] == .some(nil))
}

/// A method that only logs, behind a level check, called on `self`, through another that only
/// calls it, in another file.
@Test func aChainOfMethodsThatOnlyLogIsArid() {
  let found = reasons(
    """
    struct Shipper {
      func ship(count: Int) {
        self.report(count)
        Self.announce()
      }
    }
    """,
    others: [
      """
      import Logging
      extension Shipper {
        var verbose: Bool { true }
        func report(_ count: Int) {
          let doubled = count * 2
          if verbose {
            logger.debug("shipping \\(doubled)")
          }
          note(count)
        }
        func note(_ count: Int) { logger.info("noted \\(count)") }
        static func announce() { print("shipping") }
      }
      """
    ])
  #expect(found["mutastic/remove-void-call self.report(count)"] == calls)
  #expect(found["mutastic/remove-void-call Self.announce()"] == calls)
}

@Test(arguments: [
  // It stores a field.
  "final class Box { var total = 0\n func logSaved(_ id: Int) { total = id; print(id) } }",
  // It calls itself.
  "func logSaved(_ id: Int) { print(id); logSaved(id) }",
  // It calls other code.
  "func logSaved(_ id: Int) { print(id); refresh() }\nfunc refresh() {}",
  // It gives back a value.
  "func logSaved(_ id: Int) -> Int { print(id); return id }",
  // It can throw.
  "func logSaved(_ id: Int) throws { print(id) }",
  // It writes nothing.
  "func logSaved(_ id: Int) {}",
  // Another function by its name doesn't only write output.
  "func logSaved(_ id: Int) { print(id) }\nfunc logSaved(_ id: String) { cache[id] = 1 }",
  // A protocol requires it, so a conforming type's may run instead.
  "protocol Saving { func logSaved(_ id: Int) }\nfunc logSaved(_ id: Int) { print(id) }",
  // A subclass overrides it.
  "class A { func logSaved(_ id: Int) { print(id) } }\nclass B: A { override func logSaved(_ id: Int) { print(id) } }",
  // What it prints is worked out by a call.
  "func logSaved(_ id: Int) { print(describe(id)) }\nfunc describe(_ id: Int) -> String { \"\" }",
])
func aCallOfAFunctionThatDoesMoreIsCounted(declaration: String) {
  let found = reasons("func save(id: Int) {\n  logSaved(id + 1)\n}\n", others: [declaration])
  #expect(found["mutastic/remove-void-call logSaved(id + 1)"] == .some(nil))
}

/// A value given to the call that has a side effect keeps the call counted.
@Test func aCallWhoseValueHasASideEffectIsCounted() {
  let found = reasons(
    """
    func logSaved(_ id: Int) { print(id) }
    func save(id: Int) {
      logSaved(next())
    }
    func next() -> Int { 1 }
    """)
  #expect(found["mutastic/remove-void-call logSaved(next())"] == .some(nil))
}

/// A call on something other than `self`, `Self` or a type may run another type's method.
@Test func aCallOnAnotherValueIsCounted() {
  let found = reasons(
    """
    struct Audit { func logSaved(_ id: Int) { print(id) } }
    func save(id: Int, audit: Audit) {
      audit.logSaved(id)
    }
    """)
  #expect(found["mutastic/remove-void-call audit.logSaved(id)"] == .some(nil))
}
