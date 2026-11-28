// Binary operators: comparisons, `&&` and `||`, arithmetic, bitwise, and `??`. The tree is folded
// by precedence, so each node's two sides are the ones the compiler sees. A change to an operator
// of the same precedence edits only the operator; one to another precedence writes both sides in
// parentheses, so the code around it reads them as before.

import SwiftSyntax

extension SiteVisitor {
  func binary(_ node: InfixOperatorExprSyntax) {
    guard let token = node.operator.as(BinaryOperatorExprSyntax.self)?.operator else { return }
    let written = token.text
    let caret = source.span(token)
    if Comparisons.all.contains(written) {
      compared(node, written, caret)
    } else if written == "&&" || written == "||" {
      let after = written == "&&" ? "||" : "&&"
      offerFolded(
        OperatorID.logicalConnector, node, to: sides(node, after), caret: caret)
    } else if written == "??" {
      defaulted(node, caret)
    } else if let others = Arithmetic.bitwise[written] {
      for other in others {
        offerFolded(OperatorID.bitwise, node, to: sides(node, other), caret: caret)
      }
    } else {
      arithmetic(node, written, caret)
    }
  }

  /// `(a) op (b)`: both sides kept apart from the new operator's precedence, and the whole in
  /// parentheses too when it's a side of another operator.
  private func sides(_ node: InfixOperatorExprSyntax, _ written: String) -> String {
    let left = Written.grouped(node.leftOperand, source.text(node.leftOperand))
    let right = Written.grouped(node.rightOperand, source.text(node.rightOperand))
    let whole = "\(left) \(written) \(right)"
    return Written.standsAlone(Syntax(node)) ? whole : "(\(whole))"
  }

  private func compared(_ node: InfixOperatorExprSyntax, _ written: String, _ caret: Span) {
    // Optionals have only `==` and `!=`: `nil`, and an optional chain, are never ordered; nor,
    // mostly, is an enum's case, `.flag`. Inside a closure the error of one ordered lands
    // outside its arm, on the call the closure is passed to.
    let withNil = [node.leftOperand, node.rightOperand].contains {
      $0.is(NilLiteralExprSyntax.self) || Optionals.isChain($0)
        || $0.as(MemberAccessExprSyntax.self)?.base == nil && $0.is(MemberAccessExprSyntax.self)
    }
    if let edge = Comparisons.boundary[written] {
      offerFolded(OperatorID.boundary, node, edit: caret, to: edge)
    }
    for truth in ["true", "false"] {
      offerFolded(OperatorID.removeConditional, node, to: truth)
    }
    for agreeing in Comparisons.agreeing[written] ?? [] where !withNil || isEquality(agreeing) {
      offerFolded(OperatorID.comparison, node, edit: caret, to: agreeing)
    }
    for other in Comparisons.others(written) where !withNil || isEquality(other) {
      offerFolded(OperatorID.otherComparison, node, edit: caret, to: other)
    }
  }

  private func isEquality(_ written: String) -> Bool { written == "==" || written == "!=" }

  /// `a ?? b`: the value without its default, `a!`, and only the default, as if `a` were `nil`.
  /// The default alone, `b`, can be typed by itself: `let p = if on(1) { [:] } else { a ?? [:] }`
  /// makes `p` a `[AnyHashable: Any]`, and the code that reads it fails, outside the arm.
  private func defaulted(_ node: InfixOperatorExprSyntax, _ caret: Span) {
    let value = Written.grouped(node.leftOperand, source.text(node.leftOperand))
    offerFolded(OperatorID.noDefault, node, to: value + "!", caret: caret)
    let fallback = source.text(node.rightOperand)
    let missing = Runtime.none(source.text(node.leftOperand))
    offerFolded(OperatorID.alwaysDefault, node, to: "\(missing) ?? \(fallback)", caret: caret)
  }

  private func arithmetic(_ node: InfixOperatorExprSyntax, _ written: String, _ caret: Span) {
    // `+` joins strings and arrays too, which have no `-`: a mutant that can't compile.
    if [node.leftOperand, node.rightOperand].contains(where: isCollectionLiteral) { return }
    if let after = Arithmetic.math[written] {
      offerFolded(OperatorID.math, node, edit: caret, to: after)
    }
    for other in Arithmetic.others(written) where other.first != "%" || !isFloating(node) {
      if written.hasSuffix("=") {
        offerFolded(OperatorID.otherArithmetic, node, edit: caret, to: other)
      } else {
        offerFolded(OperatorID.otherArithmetic, node, to: sides(node, other), caret: caret)
      }
    }
  }

  /// Floating-point numbers have no `%`: a float literal, or `Double(…)`, among the sides.
  private func isFloating(_ node: InfixOperatorExprSyntax) -> Bool {
    var root = Syntax(node)
    while let parent = root.parent, parent.is(InfixOperatorExprSyntax.self) { root = parent }
    return ([root] + root.allDescendants()).contains { side in
      if side.is(FloatLiteralExprSyntax.self) { return true }
      let callee = side.as(FunctionCallExprSyntax.self)?.calledExpression
      let name = callee?.as(DeclReferenceExprSyntax.self)?.baseName.text
      return ["Double", "Float", "CGFloat"].contains(name ?? "")
    }
  }

  private func isCollectionLiteral(_ expression: ExprSyntax) -> Bool {
    let bare = Written.unwrapped(expression)
    return bare.is(StringLiteralExprSyntax.self) || bare.is(ArrayExprSyntax.self)
      || bare.is(DictionaryExprSyntax.self)
  }

  /// `-x` becomes `x`: `mutastic/remove-negation`. A negative literal is a number, not a negation.
  func negation(_ node: PrefixOperatorExprSyntax) {
    guard node.operator.text == "-" else { return }
    let operand = node.expression
    if operand.is(IntegerLiteralExprSyntax.self) || operand.is(FloatLiteralExprSyntax.self) {
      return
    }
    offer(
      OperatorID.removeNegation, node, to: source.text(operand), caret: source.span(node.operator))
  }
}
