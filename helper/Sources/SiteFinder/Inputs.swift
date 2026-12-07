// A function's inputs, as a boundary card's fix may name them (contract decision 78): `test f()
// with `x = v`` says a test passes `x`, so `x` must be one a test can pass and the body still
// has when it compares it. Each parameter by the name the body uses, unless it's `inout` (the
// caller's variable, not a value a test passes), or the body assigns it or binds the name again:
// `var x = x`, `if let x`, a closure's `x in`, `x = …`, `x += …`, `x.total = …`, `&x`.

import SwiftSyntax

enum Inputs {
  /// The names of `function`'s parameters that are its inputs, in the order written.
  static func of(_ function: FunctionDeclSyntax) -> [String] {
    guard let body = function.body else { return [] }
    let uses = Uses(viewMode: .sourceAccurate)
    uses.walk(body)
    return function.signature.parameterClause.parameters.compactMap { parameter in
      let name = (parameter.secondName ?? parameter.firstName).text
      guard name != "_", !isInout(parameter.type), !uses.bound.contains(name),
        !uses.assigned.contains(name)
      else { return nil }
      return name
    }
  }

  private static func isInout(_ type: TypeSyntax) -> Bool {
    guard let attributed = type.as(AttributedTypeSyntax.self) else { return false }
    return attributed.specifiers.contains { $0.trimmedDescription == "inout" }
  }

  /// The operators that assign: `=` and each compound one, `+=`, `<<=`, `&+=`. Comparisons end
  /// with `=` too.
  static func assigns(_ text: String) -> Bool {
    text.hasSuffix("=") && !["==", "!=", "<=", ">=", "===", "!=="].contains(text)
  }

  /// The variable at the root of `expression`, an assignment's left side: `x` in `x`,
  /// `x.total`, `x[0].count`, `(x)`.
  static func root(_ expression: ExprSyntax) -> String? {
    if let reference = expression.as(DeclReferenceExprSyntax.self) {
      return reference.baseName.text
    }
    if let member = expression.as(MemberAccessExprSyntax.self), let base = member.base {
      return root(base)
    }
    if let subscripted = expression.as(SubscriptCallExprSyntax.self) {
      return root(subscripted.calledExpression)
    }
    if let forced = expression.as(ForceUnwrapExprSyntax.self) {
      return root(forced.expression)
    }
    if let optional = expression.as(OptionalChainingExprSyntax.self) {
      return root(optional.expression)
    }
    if let tuple = expression.as(TupleExprSyntax.self) {
      guard tuple.elements.count == 1, let only = tuple.elements.first else { return nil }
      return root(only.expression)
    }
    return nil
  }
}

/// The names a body binds again and the variables it assigns, anywhere in it: a nested closure's
/// or function's too, as the same name there hides the parameter.
private final class Uses: SyntaxVisitor {
  var bound: Set<String> = []
  var assigned: Set<String> = []

  override func visit(_ node: IdentifierPatternSyntax) -> SyntaxVisitorContinueKind {
    bound.insert(node.identifier.text)
    return .visitChildren
  }

  override func visit(_ node: ClosureShorthandParameterSyntax) -> SyntaxVisitorContinueKind {
    bound.insert(node.name.text)
    return .visitChildren
  }

  override func visit(_ node: ClosureParameterSyntax) -> SyntaxVisitorContinueKind {
    bound.insert((node.secondName ?? node.firstName).text)
    return .visitChildren
  }

  override func visit(_ node: FunctionParameterSyntax) -> SyntaxVisitorContinueKind {
    bound.insert((node.secondName ?? node.firstName).text)
    return .visitChildren
  }

  override func visit(_ node: InfixOperatorExprSyntax) -> SyntaxVisitorContinueKind {
    if Self.assigning(node.operator), let name = Inputs.root(node.leftOperand) {
      assigned.insert(name)
    }
    return .visitChildren
  }

  /// The same, before operators are folded: `x`, `+=`, `1` in a row.
  override func visit(_ node: SequenceExprSyntax) -> SyntaxVisitorContinueKind {
    let elements = Array(node.elements)
    for (index, element) in elements.enumerated().dropFirst() where Self.assigning(element) {
      if let name = Inputs.root(elements[index - 1]) { assigned.insert(name) }
    }
    return .visitChildren
  }

  private static func assigning(_ node: ExprSyntax) -> Bool {
    if node.is(AssignmentExprSyntax.self) { return true }
    guard let binary = node.as(BinaryOperatorExprSyntax.self) else { return false }
    return Inputs.assigns(binary.operator.text)
  }

  override func visit(_ node: InOutExprSyntax) -> SyntaxVisitorContinueKind {
    if let name = Inputs.root(node.expression) { assigned.insert(name) }
    return .visitChildren
  }
}
