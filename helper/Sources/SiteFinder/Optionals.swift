// Errors and optionals: `try` becomes `try!` (mutastic/unwrap-try, the Rust edition's `?` to
// `.unwrap()`), and Swift's own: `try?` gives `nil`, as if what it tried had thrown, and an
// optional chain gives `nil`, as if a link in it were missing. `nil` is written as the
// switch runtime's `__mutastic.none(x)`, typed as `x` is and without working it out, since a
// bare `nil` can leave its type unknown.

import SwiftSyntax

extension SiteVisitor {
  func tried(_ node: TryExprSyntax) {
    switch node.questionOrExclamationMark?.tokenKind {
    case nil:
      offer(
        OperatorID.unwrapTry, node, edit: source.span(node.tryKeyword), to: "try!")
    case .postfixQuestionMark?, .infixQuestionMark?:
      if Optionals.isUsedAsValue(Syntax(node)), !Optionals.awaits(Syntax(node)) {
        offer(OperatorID.tryNil, node, to: Runtime.none(source.text(node)))
      }
    default:
      break
    }
  }

  func chained(_ node: OptionalChainingExprSyntax) {
    guard let chain = Optionals.chain(from: Syntax(node)) else { return }
    if Optionals.isUsedAsValue(chain), !Optionals.awaits(chain) {
      offer(OperatorID.chainNil, chain, to: Runtime.none(source.text(chain)))
    }
  }
}

enum Optionals {
  /// The whole chain `node` starts a link of: `user?.address.city` for `user?`. `nil` for one
  /// forced at its end, `a?.b!`.
  static func chain(from node: Syntax) -> Syntax? {
    var current = node
    while let parent = current.parent {
      if parent.is(ForceUnwrapExprSyntax.self) { return nil }
      guard continues(parent, from: current) else { return current }
      current = parent
    }
    return current
  }

  /// Whether `parent` is the next link after `link`: a member of it, a call or subscript of it,
  /// or a `?` after it.
  private static func continues(_ parent: Syntax, from link: Syntax) -> Bool {
    if let member = parent.as(MemberAccessExprSyntax.self) { return member.base?.id == link.id }
    if let call = parent.as(FunctionCallExprSyntax.self) {
      return call.calledExpression.id == link.id
    }
    if let item = parent.as(SubscriptCallExprSyntax.self) {
      return item.calledExpression.id == link.id
    }
    if let optional = parent.as(OptionalChainingExprSyntax.self) {
      return optional.expression.id == link.id
    }
    return false
  }

  /// Whether `expression` is an optional chain, `a?.b`, whose value is optional.
  static func isChain(_ expression: ExprSyntax) -> Bool {
    let links = [Syntax(expression)] + expression.allDescendants()
    return links.contains { link in
      guard let optional = link.as(OptionalChainingExprSyntax.self) else { return false }
      return chain(from: Syntax(optional))?.id == expression.id
    }
  }

  /// Whether the value of `node` is read, and read where no other operator makes it `nil`: not
  /// a statement on its own, an assignment's target, what `_ =` throws away, the value of an
  /// optional binding (remove-conditional's) or of `??` (always-default's), or compared with
  /// `nil` (comparison's).
  static func isUsedAsValue(_ node: Syntax) -> Bool {
    let current = outermost(node)
    guard let parent = current.parent else { return false }
    let binds = parent.parent?.is(OptionalBindingConditionSyntax.self) == true
    if parent.is(CodeBlockItemSyntax.self) || (parent.is(InitializerClauseSyntax.self) && binds) {
      return false
    }
    if let infix = parent.as(InfixOperatorExprSyntax.self) {
      if infix.operator.is(AssignmentExprSyntax.self) {
        return infix.rightOperand.id == current.id
          && !infix.leftOperand.is(DiscardAssignmentExprSyntax.self)
      }
      let written = infix.operator.as(BinaryOperatorExprSyntax.self)?.operator.text
      if written == "??" && infix.leftOperand.id == current.id { return false }
      if written == "==" || written == "!=" {
        return ![infix.leftOperand, infix.rightOperand].contains {
          $0.is(NilLiteralExprSyntax.self)
        }
      }
    }
    return !parent.is(InOutExprSyntax.self)
  }

  /// `node` with the parentheses and `try` around it.
  private static func outermost(_ node: Syntax) -> Syntax {
    var current = node
    while true {
      if let tuple = parentheses(around: current) {
        current = Syntax(tuple)
      } else if let tried = current.parent?.as(TryExprSyntax.self) {
        current = Syntax(tried)
      } else {
        return current
      }
    }
  }

  /// The parentheses `node` is alone in, `(node)`.
  private static func parentheses(around node: Syntax) -> TupleExprSyntax? {
    guard let labeled = node.parent?.as(LabeledExprSyntax.self), labeled.label == nil,
      let tuple = labeled.parent?.parent?.as(TupleExprSyntax.self), tuple.elements.count == 1
    else { return nil }
    return tuple
  }

  /// Whether `node` waits on anything, or is waited on: the runtime's `none` takes a plain
  /// closure, which can't.
  static func awaits(_ node: Syntax) -> Bool {
    if node.allDescendants().contains(where: { $0.is(AwaitExprSyntax.self) }) { return true }
    var current = node.parent
    while let ancestor = current, !ancestor.is(CodeBlockItemSyntax.self) {
      if ancestor.is(AwaitExprSyntax.self) { return true }
      current = ancestor.parent
    }
    return false
  }
}
