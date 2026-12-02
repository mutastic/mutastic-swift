// A boundary where both sides give the same value at the edge, as the Java and Rust editions skip
// it: what the comparison decides does nothing different there, as its two sides are equal.
//
//   if x > largest { largest = x }      // at x == largest, storing x leaves largest as it was
//   return a < b ? a : b                // at a == b, either is the same
//   if fee < 10 { return 10 } else { return fee }
//
// The rule acts only on what the source proves. The comparison is the whole condition of an `if`
// or a `?:`, and what it decides is one thing: an assignment of one side to the other, with no
// `else`, or one side in each branch, given back or as the branch's value. Each side is an integer
// literal or a whole number of a type the source writes, so never a float, whose `-0.0` equals
// `0.0` but isn't the same value. Nothing runs between the comparison and the branch, so a `var`
// is as good as a `let`; but the side stored to is a local, a parameter or a stored property that
// no observer, wrapper or subclass sees written, as storing the same value runs those.

import SwiftSyntax

enum Edge {
  static let reason = "equivalent: both sides give the same value at the edge"

  /// Why `candidate`'s boundary change is equivalent, or `nil` when the source doesn't prove it.
  static func reason(for candidate: Candidate, in declaration: Syntax) -> String? {
    guard candidate.operatorID == OperatorID.boundary,
      let compared = candidate.node.as(InfixOperatorExprSyntax.self),
      let written = Guarded.operatorText(compared), ["<", "<=", ">", ">="].contains(written)
    else { return nil }
    let left = Guarded.unparenthesized(compared.leftOperand)
    let right = Guarded.unparenthesized(compared.rightOperand)
    let sides = (Guarded.plain(left), Guarded.plain(right))
    guard sides.0 != sides.1 else { return nil }
    let proof = Proof(declaration: declaration, changeable: true)
    guard decision(of: compared, sides: sides, proof: proof) == true else {
      return nil
    }
    let literals = [left, right].filter(Guarded.isIntegerLiteral).count
    let proved = [left, right].allSatisfy { Guarded.isIntegerLiteral($0) || proof.wholeNumber($0) }
    return literals < 2 && proved ? reason : nil
  }

  /// Whether what `compared` decides gives the same either way at the edge; `nil` when it
  /// doesn't decide an `if` or a `?:` whole.
  private static func decision(
    of compared: InfixOperatorExprSyntax, sides: Sides, proof: Proof
  ) -> Bool? {
    var condition = Syntax(compared)
    while let parent = condition.parent, isParentheses(parent) { condition = parent }
    if let ternary = condition.parent?.as(TernaryExprSyntax.self) {
      guard ternary.condition.id == condition.id else { return nil }
      return areTheSides(ternary.thenExpression, ternary.elseExpression, sides)
    }
    guard let element = condition.parent?.as(ConditionElementSyntax.self),
      let conditions = element.parent?.as(ConditionElementListSyntax.self), conditions.count == 1,
      let branch = conditions.parent?.as(IfExprSyntax.self)
    else { return nil }
    guard let then = only(branch.body) else { return false }
    switch branch.elseBody {
    case nil:
      return storesOneInTheOther(then, sides, proof: proof)
    case .codeBlock(let otherwise)?:
      return only(otherwise).map { picksASide(branch, then, $0, sides) } ?? false
    default:
      return false
    }
  }

  /// Whether `then` and `other`, an `if`'s two branches, each give one side: back, or as the
  /// branch's value when the `if` is an expression.
  private static func picksASide(
    _ branch: IfExprSyntax, _ then: Syntax, _ other: Syntax, _ sides: Sides
  ) -> Bool {
    if let one = returned(then), let another = returned(other) {
      return areTheSides(one, another, sides)
    }
    guard let value = then.as(ExprSyntax.self), let otherValue = other.as(ExprSyntax.self),
      isAValue(branch)
    else { return false }
    return areTheSides(value, otherValue, sides)
  }

  /// `( … )` around one expression, not a tuple.
  private static func isParentheses(_ node: Syntax) -> Bool {
    guard let tuple = node.as(TupleExprSyntax.self) else { return false }
    return tuple.elements.count == 1 && tuple.elements.first?.label == nil
  }

  /// What `statement` gives back, when it's a `return` of a value.
  private static func returned(_ statement: Syntax) -> ExprSyntax? {
    statement.as(ReturnStmtSyntax.self)?.expression
  }

  /// The one thing `block` does, with nothing else.
  private static func only(_ block: CodeBlockSyntax) -> Syntax? {
    guard block.statements.count == 1, let item = block.statements.first?.item else { return nil }
    if let statement = item.as(ExpressionStmtSyntax.self) { return Syntax(statement.expression) }
    return Syntax(item)
  }

  /// Whether the `if` is an expression whose branches are its value: `let m = if a < b { a } else
  /// { b }`, or `return if …`, rather than a statement whose branches are thrown away.
  private static func isAValue(_ branch: IfExprSyntax) -> Bool {
    guard let parent = branch.parent else { return false }
    return parent.is(InitializerClauseSyntax.self) || parent.is(ReturnStmtSyntax.self)
  }

  /// `largest = x`, where the two are the comparison's sides: at the edge it stores what's there.
  private static func storesOneInTheOther(
    _ statement: Syntax, _ sides: Sides, proof: Proof
  ) -> Bool {
    guard let assignment = statement.as(InfixOperatorExprSyntax.self),
      assignment.operator.is(AssignmentExprSyntax.self)
    else { return false }
    let target = Guarded.unparenthesized(assignment.leftOperand)
    return !Guarded.isIntegerLiteral(target) && proof.storesNothingMore(target)
      && areTheSides(target, assignment.rightOperand, sides)
  }

  /// Whether `one` and `other` are the two sides, in either order.
  private static func areTheSides(_ one: ExprSyntax, _ other: ExprSyntax, _ sides: Sides) -> Bool {
    let pair = (
      Guarded.plain(Guarded.unparenthesized(one)), Guarded.plain(Guarded.unparenthesized(other))
    )
    return pair == sides || (pair.1, pair.0) == sides
  }
}
