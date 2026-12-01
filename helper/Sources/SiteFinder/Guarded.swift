// A comparison inside code that runs only when its two sides differ: `a > b` in `if a != b { … }`.
// The sides can't be equal there, so a mutant of the comparison that differs from it only when
// they are (`>` to `>=`) is equivalent, and is skipped, as the Java and Rust editions skip it.
//
// The rule acts only on what the source proves. The guard is a `!=` on the same two sides that
// holds wherever the comparison runs: the `if` around it, the `else` of an `if a == b`, a `guard
// a != b` or an `if a == b` that leaves before it, an earlier condition of the same `if`, or the
// left of an `&&`. Each side is an integer literal, or a whole number read from a binding that
// can't change (`Proof`): a parameter that isn't `inout` or a `let` with its type written, bound
// once in the declaration; a `let` stored property of the type the declaration is in, outside a
// `mutating` method or an initializer; or a `let` stored property of such a binding, of a type
// this file declares. A type that's inferred or isn't an integer's, a `var`, a name bound twice,
// and the mutants run.

import SwiftSyntax

/// A comparison's two sides, as written.
typealias Sides = (String, String)

/// The `!=` or `==` on a comparison's sides that a condition proves, when it proves one.
typealias Implied = ExprSyntax?

enum Guarded {
  /// The integer types, as a declaration writes them.
  static let integers: Set<String> = [
    "Int", "Int8", "Int16", "Int32", "Int64", "UInt", "UInt8", "UInt16", "UInt32", "UInt64",
    "Swift.Int", "Swift.UInt",
  ]

  /// Why `candidate`'s change of a comparison is equivalent there, in the contract's words, or
  /// `nil` when the source doesn't prove it.
  static func reason(for candidate: Candidate, in declaration: Syntax) -> String? {
    guard let compared = candidate.node.as(InfixOperatorExprSyntax.self),
      let before = operatorText(compared), Truth.ordered.contains(before),
      let after = Truth.of(candidate.replacement),
      [Truth.Side.less, .greater].allSatisfy({ Truth.holds(before, $0) == after($0) })
    else { return nil }
    let left = unparenthesized(compared.leftOperand)
    let right = unparenthesized(compared.rightOperand)
    let sides = (plain(left), plain(right))
    guard let guardWords = guardOf(compared, sides: sides, below: declaration) else { return nil }
    let proof = Proof(declaration: declaration)
    let literals = [left, right].filter(isIntegerLiteral).count
    let proved = [left, right].allSatisfy { isIntegerLiteral($0) || proof.wholeNumber($0) }
    guard literals < 2, proved else { return nil }
    return "equivalent: differs only when \(sides.0) is \(sides.1). That can't happen because "
      + "\(guardWords) rules it out."
  }

  // MARK: The guard

  /// What makes the sides differ wherever the comparison runs, in words: `the if a != b around
  /// it`. Looks out from the comparison to its declaration.
  private static func guardOf(
    _ compared: InfixOperatorExprSyntax, sides: Sides, below declaration: Syntax
  ) -> String? {
    var child = Syntax(compared)
    var current = compared.parent
    while let parent = current, parent.id != declaration.id {
      let found =
        inJoin(parent, child: child, sides: sides)
        ?? inConditions(parent, child: child, sides: sides)
        ?? inBranch(parent, child: child, sides: sides)
        ?? inStatements(parent, child: child, sides: sides)
      if let found { return found }
      child = parent
      current = parent.parent
    }
    return nil
  }

  /// The guard the left of an `&&` or `||` makes for its right, `child`.
  private static func inJoin(_ parent: Syntax, child: Syntax, sides: Sides) -> String? {
    guard let both = parent.as(InfixOperatorExprSyntax.self), both.rightOperand.id == child.id,
      let joined = operatorText(both), joined == "&&" || joined == "||",
      let differ = implied(both.leftOperand, when: joined == "&&", sides: sides)
    else { return nil }
    return "the \(plain(differ)) before it"
  }

  /// The guard an earlier condition of the same `if` or `guard` makes for `child`.
  private static func inConditions(_ parent: Syntax, child: Syntax, sides: Sides) -> String? {
    guard let conditions = parent.as(ConditionElementListSyntax.self) else { return nil }
    for element in conditions {
      if element.id == child.id { return nil }
      let differ = expression(of: element).flatMap { implied($0, when: true, sides: sides) }
      if let differ { return "the \(plain(differ)) before it" }
    }
    return nil
  }

  /// The guard an `if` makes for `child`, its body or its `else`.
  private static func inBranch(_ parent: Syntax, child: Syntax, sides: Sides) -> String? {
    guard let branch = parent.as(IfExprSyntax.self) else { return nil }
    if branch.body.id == child.id {
      return heldBy(branch.conditions, sides).map {
        described(branch.conditions, $0, keyword: "if", place: "around")
      }
    }
    guard let otherwise = branch.elseBody, otherwise.id == child.id,
      let differ = single(branch.conditions).flatMap({ implied($0, when: false, sides: sides) })
    else { return nil }
    return "the if \(plain(differ)) around it"
  }

  /// The guard a statement before `child` in the same block makes.
  private static func inStatements(_ parent: Syntax, child: Syntax, sides: Sides) -> String? {
    guard let statements = parent.as(CodeBlockItemListSyntax.self) else { return nil }
    for item in statements {
      if item.id == child.id { return nil }
      if let found = leavingGuard(item, sides: sides) { return found }
    }
    return nil
  }

  /// The guard a statement before the comparison makes, when it leaves unless the sides differ:
  /// `guard a != b else { return }`, `if a == b { return }`.
  private static func leavingGuard(_ item: CodeBlockItemSyntax, sides: Sides) -> String? {
    if let guarded = item.item.as(GuardStmtSyntax.self) {
      return heldBy(guarded.conditions, sides).map {
        described(guarded.conditions, $0, keyword: "guard", place: "before")
      }
    }
    let branch =
      item.item.as(ExpressionStmtSyntax.self)?.expression.as(IfExprSyntax.self)
      ?? item.item.as(IfExprSyntax.self)
    guard let branch, branch.elseBody == nil, leaves(branch.body),
      let only = single(branch.conditions), let differ = implied(only, when: false, sides: sides)
    else { return nil }
    return "the if \(plain(differ)) before it"
  }

  /// The condition among `conditions`, all of which hold, that makes the sides differ.
  private static func heldBy(_ conditions: ConditionElementListSyntax, _ sides: Sides) -> Implied {
    conditions.lazy.compactMap { expression(of: $0) }
      .compactMap { implied($0, when: true, sides: sides) }.first
  }

  /// `the if a != b around it`, or `the a != b in the if around it` when the `if` tests more.
  private static func described(
    _ conditions: ConditionElementListSyntax, _ differ: ExprSyntax, keyword: String,
    place: String
  ) -> String {
    let whole = single(conditions).map { plain(unparenthesized($0)) == plain(differ) } ?? false
    return whole
      ? "the \(keyword) \(plain(differ)) \(place) it"
      : "the \(plain(differ)) in the \(keyword) \(place) it"
  }

  /// The expression a condition tests, when it's one and not a binding or an availability check.
  private static func expression(of element: ConditionElementSyntax) -> ExprSyntax? {
    guard case .expression(let condition) = element.condition else { return nil }
    return condition
  }

  /// The one expression `conditions` tests, when it tests one.
  private static func single(_ conditions: ConditionElementListSyntax) -> ExprSyntax? {
    guard conditions.count == 1, let only = conditions.first else { return nil }
    return expression(of: only)
  }

  /// The `!=` (when `truth` is true) or `==` (when false) on the two sides that `condition`
  /// having that truth proves, through `&&`, `||` and `!`.
  private static func implied(_ condition: ExprSyntax, when truth: Bool, sides: Sides) -> Implied {
    let condition = unparenthesized(condition)
    if let not = condition.as(PrefixOperatorExprSyntax.self), not.operator.text == "!" {
      return implied(not.expression, when: !truth, sides: sides)
    }
    guard let infix = condition.as(InfixOperatorExprSyntax.self), let written = operatorText(infix)
    else { return nil }
    switch (written, truth) {
    case ("&&", true), ("||", false):
      return implied(infix.leftOperand, when: truth, sides: sides)
        ?? implied(infix.rightOperand, when: truth, sides: sides)
    case ("!=", true), ("==", false):
      let these = (
        plain(unparenthesized(infix.leftOperand)), plain(unparenthesized(infix.rightOperand))
      )
      let same = these == sides || (these.1, these.0) == sides
      return same ? condition : nil
    default:
      return nil
    }
  }

  /// Whether `block` always leaves before its end: its last statement returns, throws, breaks or
  /// continues.
  private static func leaves(_ block: CodeBlockSyntax) -> Bool {
    guard let last = block.statements.last?.item else { return false }
    return last.is(ReturnStmtSyntax.self) || last.is(ThrowStmtSyntax.self)
      || last.is(BreakStmtSyntax.self) || last.is(ContinueStmtSyntax.self)
  }

  // MARK: Words

  static func operatorText(_ node: InfixOperatorExprSyntax) -> String? {
    node.operator.as(BinaryOperatorExprSyntax.self)?.operator.text
  }

  /// The expression inside any parentheses around it.
  static func unparenthesized(_ expression: ExprSyntax) -> ExprSyntax {
    guard let tuple = expression.as(TupleExprSyntax.self), tuple.elements.count == 1,
      let only = tuple.elements.first, only.label == nil
    else { return expression }
    return unparenthesized(only.expression)
  }

  /// The expression's text with its comments and runs of white space made one space.
  static func plain(_ expression: some SyntaxProtocol) -> String {
    expression.trimmedDescription.split(whereSeparator: \.isWhitespace).joined(separator: " ")
  }

  static func isIntegerLiteral(_ expression: ExprSyntax) -> Bool {
    if let negative = expression.as(PrefixOperatorExprSyntax.self), negative.operator.text == "-" {
      return negative.expression.is(IntegerLiteralExprSyntax.self)
    }
    return expression.is(IntegerLiteralExprSyntax.self)
  }
}

/// What a comparison gives when its left side is less than its right, or greater: the two cases a
/// guard that the sides differ leaves.
enum Truth {
  enum Side { case less, greater }

  static let ordered: Set<String> = ["<", "<=", ">", ">=", "==", "!="]

  static func holds(_ written: String, _ side: Side) -> Bool? {
    switch written {
    case "<", "<=": return side == .less
    case ">", ">=": return side == .greater
    case "!=": return true
    case "==": return false
    default: return nil
    }
  }

  /// What a mutant's replacement gives on each side: another comparison, or `true` or `false`.
  static func of(_ replacement: String) -> ((Side) -> Bool)? {
    switch replacement {
    case "true": return { _ in true }
    case "false": return { _ in false }
    default:
      guard ordered.contains(replacement) else { return nil }
      return { holds(replacement, $0) ?? false }
    }
  }
}
