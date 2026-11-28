// The operators, by the ids the other editions use where Swift has the same shape, so a card, a
// filter or an ignore reads the same in all three. Swift's own get ids of their own. Which ones a
// run uses (the defaults, `stronger`, `extended`) is the engine's choice: the finder makes them
// all.

/// The ids of the operators the finder makes.
public enum OperatorID {
  // Conditions: mutastic-rs's `conditions` family.
  public static let boundary = "mutastic/boundary"
  public static let removeConditional = "mutastic/remove-conditional"
  public static let logicalConnector = "mutastic/logical-connector"
  public static let comparison = "mutastic/comparison"
  public static let otherComparison = "mutastic/other-comparison"
  // Arithmetic.
  public static let math = "mutastic/math"
  public static let otherArithmetic = "mutastic/other-arithmetic"
  public static let removeNegation = "mutastic/remove-negation"
  public static let bitwise = "mutastic/bitwise"
  // Returns.
  public static let returnValue = "mutastic/return-value"
  public static let unwrapTry = "mutastic/unwrap-try"
  // Calls.
  public static let removeVoidCall = "mutastic/remove-void-call"
  public static let removeDiscardedCall = "mutastic/remove-discarded-call"
  public static let removeAssignment = "mutastic/remove-assignment"
  public static let removeFieldWrite = "mutastic/remove-field-write"
  // Arguments.
  public static let booleanConstant = "mutastic/boolean-constant"
  // The library's methods.
  public static let swapString = "library/swap-string"
  public static let swapMath = "library/swap-math"
  public static let swapEnds = "library/swap-ends"
  public static let swapIndexOf = "library/swap-index-of"
  public static let swapMatch = "stream/swap-match"
  public static let removeStage = "stream/remove-stage"
  // Optionals.
  public static let alwaysDefault = "optional/always-default"
  public static let noDefault = "optional/no-default"
  // Swift's own.
  public static let removeGuard = "swift/remove-guard"
  public static let tryNil = "swift/try-nil"
  public static let chainNil = "swift/chain-nil"

  /// Every operator, in the order the docs list them.
  public static let all: [String] = [
    boundary, removeConditional, logicalConnector, comparison, otherComparison,
    math, otherArithmetic, removeNegation, bitwise,
    returnValue, unwrapTry,
    removeVoidCall, removeDiscardedCall, removeAssignment, removeFieldWrite,
    booleanConstant,
    swapString, swapMath, swapEnds, swapIndexOf, swapMatch, removeStage,
    alwaysDefault, noDefault,
    removeGuard, tryNil, chainNil,
  ]
}

/// The switch's runtime, which the engine writes into the project: what a replacement may call.
enum Runtime {
  /// `__mutastic.none(x)`: `nil`, typed as `x` is, without working `x` out. The engine declares
  /// it `static func none<T>(_ value: @autoclosure () throws -> T?) rethrows -> T? { nil }`.
  static func none(_ text: String) -> String { "__mutastic.none(\(text))" }

  /// `!__mutastic.on({n})`: false while the mutant is live. `{n}` is its switch's number.
  static let off = "!__mutastic.on({n})"
}

/// Comparison operators, and what each becomes.
enum Comparisons {
  static let ordered: Set<String> = ["<", "<=", ">", ">="]
  static let all: Set<String> = ordered.union(["==", "!="])

  /// `mutastic/boundary`: the edge moved.
  static let boundary: [String: String] = ["<": "<=", "<=": "<", ">": ">=", ">=": ">"]

  /// `mutastic/comparison`: the comparison that agrees at the edge and on one side.
  static let agreeing: [String: [String]] = [
    "<": ["!="], "<=": ["=="], ">": ["!="], ">=": ["=="], "==": ["<=", ">="], "!=": ["<", ">"],
  ]

  /// `mutastic/other-comparison`: each of the others that boundary and comparison don't make.
  static func others(_ written: String) -> [String] {
    let made = Set([written] + [boundary[written]].compactMap { $0 } + (agreeing[written] ?? []))
    return ["==", "!=", "<", "<=", ">", ">="].filter { !made.contains($0) }
  }
}

/// Arithmetic operators, and what each becomes.
enum Arithmetic {
  /// `mutastic/math`.
  static let math: [String: String] = [
    "+": "-", "-": "+", "*": "/", "/": "*", "&+": "&-", "&-": "&+",
    "+=": "-=", "-=": "+=", "*=": "/=", "/=": "*=",
  ]

  /// `mutastic/other-arithmetic`: each of `+ - * / %` becomes each of the others math doesn't
  /// make.
  static func others(_ written: String) -> [String] {
    let compound = written.hasSuffix("=")
    let bare = compound ? String(written.dropLast()) : written
    let family = ["+", "-", "*", "/", "%"]
    guard family.contains(bare) else { return [] }
    let made: Set<String> = [bare, math[bare] ?? bare]
    return family.filter { !made.contains($0) }.map { compound ? $0 + "=" : $0 }
  }

  /// `mutastic/bitwise`.
  static let bitwise: [String: [String]] = ["&": ["|", "^"], "|": ["&", "^"], "^": ["&", "|"]]
}

/// Library methods and their counterparts, by operator.
enum Counterparts {
  static let swapString = pairs([("hasPrefix", "hasSuffix"), ("uppercased", "lowercased")])
  static let swapMath = pairs([("min", "max")])
  static let swapMathFunctions = pairs([("min", "max"), ("floor", "ceil")])
  static let swapEnds = pairs([
    ("first", "last"), ("removeFirst", "removeLast"), ("popFirst", "popLast"),
    ("dropFirst", "dropLast"), ("prefix", "suffix"),
  ])
  static let swapIndexOf = pairs([("firstIndex", "lastIndex")])

  /// The stages `stream/remove-stage` leaves out of a chain.
  static let stages: Set<String> = [
    "filter", "sorted", "reversed", "dropFirst", "dropLast", "prefix", "suffix",
  ]
  /// What a chain can end in that doesn't notice the order of what it's given, so `sorted` and
  /// `reversed` before one change nothing.
  static let orderBlind: Set<String> = ["count", "isEmpty", "contains", "min", "max", "allSatisfy"]

  private static func pairs(_ list: [(String, String)]) -> [String: String] {
    var both: [String: String] = [:]
    for (one, other) in list {
      both[one] = other
      both[other] = one
    }
    return both
  }
}
