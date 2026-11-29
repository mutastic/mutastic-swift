// The room a collection starts with or makes: a number that only sizes its first allocation, as
// the contract's `mutastic:capacity` has it. `names.reserveCapacity(orders.count * 2)` stores the
// same elements whatever the number, so a mutant of it, or of the arithmetic that works it out, is
// one no test can catch. Removing the call itself stays counted, as in the other editions.

import SwiftSyntax

enum Capacity {
  /// Whether `node` is a number, or arithmetic on one, that goes straight into a capacity:
  /// `reserveCapacity(_:)`'s argument, a `minimumCapacity:` or `Data(capacity:)`'s. A number that
  /// passes through anything but parentheses, a sign, a cast or arithmetic on its way there, a
  /// function's result, say, is counted.
  static func onlySizes(_ node: Syntax) -> Bool {
    var value = node
    while let parent = value.parent {
      if let infix = parent.as(InfixOperatorExprSyntax.self) {
        guard isArithmetic(infix.operator) else { return false }
      } else if let argument = parent.as(LabeledExprSyntax.self) {
        guard let list = argument.parent?.as(LabeledExprListSyntax.self) else { return false }
        if let call = list.parent?.as(FunctionCallExprSyntax.self) {
          return takesCapacity(call, argument: argument, list: list)
        }
        guard let tuple = list.parent?.as(TupleExprSyntax.self), list.count == 1,
          argument.label == nil
        else { return false }
        value = Syntax(tuple)
        continue
      } else if !passesThrough(parent) {
        return false
      }
      value = parent
    }
    return false
  }

  /// What a number goes through on its way to the call: the operator token itself, a sign, a
  /// cast, a list of one.
  private static func passesThrough(_ syntax: Syntax) -> Bool {
    syntax.is(BinaryOperatorExprSyntax.self) || syntax.is(PrefixOperatorExprSyntax.self)
      || syntax.is(AsExprSyntax.self) || syntax.is(LabeledExprListSyntax.self)
  }

  private static let arithmetic: Set<String> = [
    "+", "-", "*", "/", "%", "&+", "&-", "&*", "<<", ">>",
  ]

  private static func isArithmetic(_ token: ExprSyntax) -> Bool {
    guard let text = token.as(BinaryOperatorExprSyntax.self)?.operator.text else {
      return false
    }
    return arithmetic.contains(text)
  }

  /// `x.reserveCapacity(n)`, `Dictionary(minimumCapacity: n)`, `Data(capacity: n)`: `argument`
  /// is the one that sizes the collection.
  private static func takesCapacity(
    _ call: FunctionCallExprSyntax, argument: LabeledExprSyntax, list: LabeledExprListSyntax
  ) -> Bool {
    let label = argument.label?.text
    if label == "minimumCapacity" { return true }
    let callee = call.calledExpression
    let method = callee.as(MemberAccessExprSyntax.self)?.declName.baseName.text
    if method == "reserveCapacity" {
      return label == nil && list.first?.id == argument.id
    }
    if let type = callee.as(DeclReferenceExprSyntax.self)?.baseName.text {
      return type == "Data" && label == "capacity"
    }
    return false
  }
}
