// A boundary the test before it already decides, as the Java and Rust editions skip it: in
// `a > 0 || a > 2`, `a > 2` made `a >= 2` differs only when `a` is 2, and there `a > 0` already
// holds, so the `||` never asks `a > 2`. The same goes for an `&&` whose earlier test fails at the
// edge, `a > 3 && a >= 2`, and for an earlier condition of the same `if`, `guard` or `while`,
// `if a > 3, a >= 2`.
//
// The rule acts only on what the source proves. The changed comparison is the right of the `||` or
// `&&`, or a whole condition, and compares a whole number that can't change (`Proof`) with an
// integer literal. The test before holds (for `||`) or fails (for `&&` and a condition) whenever
// that number is the literal: it is, or has among its parts joined by the same operator, a
// comparison of the same number with an integer literal that does so.

import SwiftSyntax

enum Decided {
  /// Why `candidate`'s boundary change is equivalent, or `nil` when the source doesn't prove it.
  static func reason(for candidate: Candidate, in declaration: Syntax) -> String? {
    guard candidate.operatorID == OperatorID.boundary,
      let compared = candidate.node.as(InfixOperatorExprSyntax.self),
      let test = Test(compared), test.isOrdered,
      Proof(declaration: declaration).wholeNumber(test.number),
      let decider = before(compared, at: test)
    else { return nil }
    return "equivalent: differs only when \(test.name) is \(test.value). That can't happen because "
      + "the \(Guarded.plain(decider)) before it already decides that value, so this test never "
      + "sees it."
  }

  /// The test that runs before `compared` and decides `test`'s edge, so `compared` isn't asked.
  private static func before(_ compared: InfixOperatorExprSyntax, at test: Test) -> ExprSyntax? {
    var operand = Syntax(compared)
    while let parent = operand.parent, isParentheses(parent) || isElement(parent) {
      operand = parent
    }
    if let both = operand.parent?.as(InfixOperatorExprSyntax.self) {
      guard both.rightOperand.id == operand.id, let joined = Guarded.operatorText(both),
        joined == "&&" || joined == "||"
      else { return nil }
      return deciding(both.leftOperand, holds: joined == "||", at: test)
    }
    guard let element = operand.parent?.as(ConditionElementSyntax.self),
      let conditions = element.parent?.as(ConditionElementListSyntax.self)
    else { return nil }
    return conditions.prefix { $0.id != element.id }.lazy.compactMap { earlier -> ExprSyntax? in
      guard case .expression(let condition) = earlier.condition else { return nil }
      return deciding(condition, holds: false, at: test)
    }.first
  }

  /// The comparison in `condition` that holds, or fails, whenever `test`'s number is its edge:
  /// `condition` itself, or one of its parts joined by `||` where it must hold, `&&` where not.
  private static func deciding(
    _ condition: ExprSyntax, holds: Bool, at test: Test
  ) -> ExprSyntax? {
    guard let infix = Guarded.unparenthesized(condition).as(InfixOperatorExprSyntax.self) else {
      return nil
    }
    if Guarded.operatorText(infix) == (holds ? "||" : "&&") {
      return deciding(infix.leftOperand, holds: holds, at: test)
        ?? deciding(infix.rightOperand, holds: holds, at: test)
    }
    guard let earlier = Test(infix), earlier.name == test.name,
      earlier.holds(at: test.value) == holds
    else { return nil }
    return ExprSyntax(infix)
  }

  /// `( … )` around one expression, not a tuple.
  private static func isParentheses(_ node: Syntax) -> Bool {
    guard let tuple = node.as(TupleExprSyntax.self) else { return false }
    return tuple.elements.count == 1 && tuple.elements.first?.label == nil
  }

  /// What stands between parentheses and the expression in them.
  private static func isElement(_ node: Syntax) -> Bool {
    if node.is(LabeledExprSyntax.self) {
      return node.parent?.is(LabeledExprListSyntax.self) == true
        && node.parent?.parent.map(isParentheses) == true
    }
    return node.is(LabeledExprListSyntax.self) && node.parent.map(isParentheses) == true
  }

  /// A comparison of a number with an integer literal: `a > 2`, or `2 < a`.
  private struct Test {
    let number: ExprSyntax
    let value: Int
    let written: String
    let numberIsLeft: Bool

    var name: String { Guarded.plain(number) }
    var isOrdered: Bool { ["<", "<=", ">", ">="].contains(written) }

    init?(_ compared: InfixOperatorExprSyntax) {
      guard let written = Guarded.operatorText(compared), Truth.ordered.contains(written) else {
        return nil
      }
      let left = Guarded.unparenthesized(compared.leftOperand)
      let right = Guarded.unparenthesized(compared.rightOperand)
      switch (Decided.value(of: left), Decided.value(of: right)) {
      case (nil, let value?): (number, self.value, numberIsLeft) = (left, value, true)
      case (let value?, nil): (number, self.value, numberIsLeft) = (right, value, false)
      default: return nil
      }
      self.written = written
    }

    /// Whether it holds where its number is `edge`.
    func holds(at edge: Int) -> Bool {
      let (left, right) = numberIsLeft ? (edge, value) : (value, edge)
      guard left != right else { return ["<=", ">=", "=="].contains(written) }
      return Truth.holds(written, left < right ? .less : .greater) ?? false
    }
  }

  /// The value of an integer literal, `-3` or `0x1F` or `1_000`; `nil` for anything else.
  private static func value(of expression: ExprSyntax) -> Int? {
    if let negative = expression.as(PrefixOperatorExprSyntax.self), negative.operator.text == "-" {
      return negative.expression.as(IntegerLiteralExprSyntax.self)?.representedLiteralValue.map(-)
    }
    return expression.as(IntegerLiteralExprSyntax.self)?.representedLiteralValue
  }
}
