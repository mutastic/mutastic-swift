// The signature of each function that holds a site: what a test needs to call it, and where a
// recorder of its parameters goes.

import SiteFinder
import Testing

private func signatures(_ text: String) -> [String: Signature] {
  var byName: [String: Signature] = [:]
  for signature in sites(in: text, file: "F.swift").functions {
    byName[signature.name] = signature
  }
  return byName
}

@Test func aFunctionsParametersAreAsACallWritesThem() throws {
  let text = """
    func fee(_ days: Int, rate: Int = 2, for name: String) -> Int {
      if days > 30 { return days * rate }
      return 0
    }
    func noSite() {}
    """
  let found = signatures(text)
  #expect(Array(found.keys) == ["fee(_:rate:for:)"])
  let fee = try #require(found["fee(_:rate:for:)"])
  #expect(fee.base == "fee")
  #expect(fee.owner == nil)
  #expect(!fee.isPublic)
  #expect(fee.returns == "Int")
  #expect(
    fee.parameters.map { "\($0.label ?? "_") \($0.name): \($0.type)\($0.hasDefault ? " =" : "")" }
      == ["_ days: Int", "rate rate: Int =", "for name: String"])
  let open = text.utf8.index(text.utf8.startIndex, offsetBy: fee.bodyOpen)
  let before = try #require(String(text.utf8[..<open]))
  #expect(before.hasSuffix("-> Int {"))
}

@Test func overloadsThatDifferOnlyInATypeEachHaveASignature() throws {
  let text = """
    func half(of n: Int) -> Int { n / 2 }
    func half(of all: [Int]) -> Int { all.count / 2 }
    """
  let found = sites(in: text, file: "F.swift").functions
  #expect(found.map(\.name) == ["half(of:)", "half(of:)"])
  #expect(found.map { $0.parameters.map(\.type) } == [["Int"], ["[Int]"]])
}

@Test func aVariadicParameterKeepsItsDots() throws {
  let found = signatures("func sum(_ all: Int..., from: Int) -> Int { from > 0 ? all.count : 0 }")
  let sum = try #require(found["sum(_:from:)"])
  #expect(sum.parameters.map(\.type) == ["Int...", "Int"])
}

@Test func aMethodNamesItsTypeAndHowItsMade() throws {
  let text = """
    struct Plain {
      var free: Int
      let fixed = 3
      var rate: Int = 2
      func cost(total: Int) -> Int { total > free ? 0 : rate }
    }
    final class Shop {
      init(fee: Int) {}
      init?(name: String) {}
      static func make(n: Int) throws -> Shop { if n < 0 { throw E() }; return Shop(fee: n) }
      func pay(total: Int) async { if total > 0 { print(total) } }
    }
    extension Plain {
      func half(n: Int) -> Int { n / 2 }
    }
    struct E: Error {}
    """
  let found = signatures(text)
  let cost = try #require(found["Plain.cost(total:)"])
  #expect(cost.owner?.kind == "struct")
  #expect(
    cost.owner?.initializers.map { $0.map { "\($0.name)\($0.hasDefault ? "=" : "")" } } == [
      ["free", "rate="]
    ])
  let make = try #require(found["Shop.make(n:)"])
  #expect(make.isStatic)
  #expect(make.effects == ["throws"])
  #expect(make.owner?.kind == "class")
  #expect(make.owner?.initializers.map { $0.map(\.name) } == [["fee"]])
  let pay = try #require(found["Shop.pay(total:)"])
  #expect(pay.returns == nil)
  #expect(pay.effects == ["async"])
  let half = try #require(found["Plain.half(n:)"])
  #expect(half.owner?.kind == "extension")
  #expect(half.owner?.name == "Plain")
}

@Test func aMethodOfANestedTypeNamesTheTypesItsIn() throws {
  let text = """
    struct Outer {
      struct Inner {
        func fee(n: Int) -> Int { n > 1 ? 2 : 0 }
      }
    }
    extension Outer {
      enum Kind {
        case a
        func rank(n: Int) -> Int { n > 1 ? 2 : 0 }
      }
    }
    extension Outer.Inner {
      func half(n: Int) -> Int { n / 2 }
    }
    """
  let found = signatures(text)
  #expect(found["Outer.Inner.fee(n:)"]?.owner?.name == "Outer.Inner")
  #expect(found["Outer.Kind.rank(n:)"]?.owner?.name == "Outer.Kind")
  let half = try #require(found.values.first { $0.base == "half" })
  #expect(half.owner?.kind == "extension")
  #expect(half.owner?.name == "Outer.Inner")
}

@Test func aBodyOfOneExpressionSaysWhereItsResultStarts() throws {
  let text = """
    func credit(total: Int) -> Int {
      total > 30 ? 5 : 0
    }
    func tier(total: Int) -> Int {
      if total > 1 { 2 } else { 3 }
    }
    func plain(total: Int) -> Int {
      if total > 1 { return 2 }
      return 0
    }
    func log(total: Int) {
      print(total > 1)
    }
    """
  let found = signatures(text)
  let bytes = Array(text.utf8)
  let start = { (name: String) -> String? in
    guard let offset = found[name]?.returnsAt else { return nil }
    return String(bytes: bytes[offset..<(offset + 8)], encoding: .utf8)
  }
  #expect(start("credit(total:)") == "total > ")
  #expect(start("tier(total:)") == "if total")
  #expect(found["plain(total:)"]?.returnsAt == nil)
  #expect(found["log(total:)"]?.returnsAt == nil)
}

@Test func aBodyWhoseBranchesReturnIsStatements() throws {
  let text = """
    struct E: Error {}
    func reason(status: Int) -> String {
      switch status {
      case 200: return "OK"
      default: return "Unknown"
      }
    }
    func sign(total: Int) -> Int {
      if total > 1 { return 2 } else { return 3 }
    }
    func nested(total: Int) -> Int {
      if total > 1 { if total > 5 { return 9 } else { 2 } } else { 3 }
    }
    func strict(total: Int) throws -> Int {
      switch total {
      case 0: throw E()
      default: total > 1 ? 2 : 3
      }
    }
    """
  let found = signatures(text)
  #expect(found["reason(status:)"]?.returnsAt == nil)
  #expect(found["sign(total:)"]?.returnsAt == nil)
  #expect(found["nested(total:)"]?.returnsAt == nil)
  #expect(found["strict(total:)"]?.returnsAt != nil)
}

@Test(arguments: [
  ("#if os(WASI)\nfatalError()\n#else\ntotal > 3 ? 5 : 0\n#endif", "total > 3"),
  (
    "#if os(WASI)\n0\n#else\n#if os(WASI)\n1\n#else\ntotal > 4 ? 5 : 0\n#endif\n#endif", "total > 4"
  ),
  ("#if os(WASI)\nprint(1)\n#endif\ntotal > 5 ? 5 : 0", "total > 5"),
  ("if total > 6 {\n#if os(WASI)\n0\n#else\n2\n#endif\n} else { 3 }", "if total > 6"),
  ("#if os(WASI)\n0\n#else\nreturn total > 7 ? 5 : 0\n#endif", nil),
  ("#if os(WASI)\n0\n#else\nprint(total)\nreturn total > 8 ? 5 : 0\n#endif", nil),
  ("#if os(WASI)\n0\n#endif\nprint(total)\nreturn total > 9 ? 5 : 0", nil),
])
func aBodysResultIsReadFromTheBranchTheBuildCompiles(body: String, starts: String?) throws {
  let text = "func fee(total: Int) -> Int {\n\(body)\n}"
  let fee = try #require(signatures(text)["fee(total:)"])
  guard let starts else {
    #expect(fee.returnsAt == nil)
    return
  }
  let offset = try #require(fee.returnsAt)
  #expect(String(bytes: Array(text.utf8)[offset...], encoding: .utf8)?.hasPrefix(starts) == true)
}

@Test func aFunctionATestCantReachIsHidden() throws {
  let text = """
    struct Open {
      func shown(n: Int) -> Int { n > 1 ? n : 0 }
      private func closed(n: Int) -> Int { n > 1 ? n : 0 }
      fileprivate func filed(n: Int) -> Int { n > 1 ? n : 0 }
      private(set) var count = 0
    }
    private struct Shut {
      func inside(n: Int) -> Int { n > 1 ? n : 0 }
    }
    extension Shut {
      func extended(n: Int) -> Int { n > 1 ? n : 0 }
    }
    private extension Open {
      func privately(n: Int) -> Int { n > 1 ? n : 0 }
    }
    func outer(n: Int) -> Int {
      func local(m: Int) -> Int { m > 1 ? m : 0 }
      return local(m: n) > 2 ? 1 : 0
    }
    """
  let found = signatures(text)
  let hidden = found.values.filter(\.isHidden).map(\.name).sorted()
  #expect(
    hidden == [
      "Open.closed(n:)", "Open.filed(n:)", "Open.privately(n:)", "Shut.extended(n:)",
      "Shut.inside(n:)", "outer(n:).local(m:)",
    ])
  #expect(try #require(found["Open.shown(n:)"]).isHidden == false)
  #expect(try #require(found["outer(n:)"]).isHidden == false)
}

@Test func aFunctionSaysTheActorItRunsOn() throws {
  let text = """
    func plain(n: Int) -> Int { n / 2 }
    @MainActor func main(n: Int) -> Int { n / 2 }
    @MainActor struct Screen {
      func shown(n: Int) -> Int { n / 2 }
      nonisolated func free(n: Int) -> Int { n / 2 }
      struct Row { func height(n: Int) -> Int { n / 2 } }
    }
    actor Bank { func fee(n: Int) -> Int { n / 2 } }
    """
  let isolations = signatures(text).mapValues(\.isolation)
  #expect(
    isolations == [
      "plain(n:)": nil, "main(n:)": "MainActor", "Screen.shown(n:)": "MainActor",
      "Screen.free(n:)": "nonisolated", "Screen.Row.height(n:)": nil, "Bank.fee(n:)": nil,
    ])
}

/// Decision 78: a card's fix names `x` as an input only when a test passes it and the body still
/// has it where it compares it.
@Test func aFunctionsInputsAreTheParametersItKeeps() throws {
  let text = """
    struct Order { var total = 0 }
    func kept(_ total: Int, limit: Int, order: Order) -> Bool {
      total > limit && order.total > 3
    }
    func changed(a: Int, b: Int, c: [Int], d: Int, e: Int, f: inout Int, g: Order) -> Int {
      var a = a
      a += 1
      if let b = Optional(b), b > 1 { return 1 }
      let _ = c.map { d in d + 1 }
      bump(&e)
      if f > 1 { return 2 }
      var copy = g
      copy.total = 1
      return a > 2 ? 3 : 0
    }
    func reassigned(order: Order, other: Order) -> Bool {
      var order = order
      order.total = 1
      return order.total > other.total
    }
    func bump(_ x: inout Int) { x += 1 }
    """
  let found = signatures(text)
  #expect(try #require(found["kept(_:limit:order:)"]).inputs == ["total", "limit", "order"])
  #expect(try #require(found["changed(a:b:c:d:e:f:g:)"]).inputs == ["c", "g"])
  #expect(try #require(found["reassigned(order:other:)"]).inputs == ["other"])
}
