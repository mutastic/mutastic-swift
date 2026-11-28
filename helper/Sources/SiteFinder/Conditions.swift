// Conditions: what an `if`, `guard`, `while` or `repeat` decides by. A condition's part that
// isn't a comparison (a comparison gets its own from Binary) always holds, or never does, or is
// reversed. An optional binding never binds. A `guard` that binds nothing is removed.

import SwiftSyntax

extension SiteVisitor {
  func conditions(_ list: ConditionElementListSyntax) {
    guard let owner = list.parent, Arms.decides(owner) else { return }
    if owner.is(GuardStmtSyntax.self), list.count == 1, let only = list.first?.condition {
      // Always true is the guard removed, which swift/remove-guard makes.
      if case .expression(let expression) = only {
        let condition = Written.unwrapped(expression)
        collector.suppress(OperatorID.removeConditional, source.span(condition), "true")
      }
    }
    for element in list {
      switch element.condition {
      case .expression(let expression):
        leaves(of: expression)
      case .optionalBinding(let binding):
        neverBinds(binding)
      default:
        break
      }
    }
  }

  /// Each part of a condition joined by `&&` or `||`.
  func leaves(of expression: ExprSyntax) {
    let condition = Written.unwrapped(expression)
    let infix = condition.as(InfixOperatorExprSyntax.self)
    if let infix, let written = infix.operator.as(BinaryOperatorExprSyntax.self)?.operator.text {
      if written == "&&" || written == "||" {
        leaves(of: infix.leftOperand)
        leaves(of: infix.rightOperand)
        return
      }
      if Comparisons.all.contains(written) { return }
    }
    if condition.is(BooleanLiteralExprSyntax.self) { return }
    for truth in ["true", "false"] {
      offer(OperatorID.removeConditional, condition, to: truth)
    }
    offer(OperatorID.otherComparison, condition, to: reversed(condition))
  }

  /// `!c` becomes `c`, and `c` becomes `!c`.
  private func reversed(_ condition: ExprSyntax) -> String {
    if let prefix = condition.as(PrefixOperatorExprSyntax.self), prefix.operator.text == "!" {
      return source.text(prefix.expression)
    }
    return "!" + Written.grouped(condition, source.text(condition))
  }

  /// `if let x = o` never binds: a condition added after it that's false while the mutant is
  /// live, so the code runs as it would if `o` were `nil`.
  private func neverBinds(_ binding: OptionalBindingConditionSyntax) {
    let end = source.span(binding).end
    let point = Span(start: end, end: end)
    var candidate = Candidate(
      operatorID: OperatorID.removeConditional, node: Syntax(binding), edit: point,
      replacement: ", " + Runtime.off, caret: source.span(binding)
    )
    candidate.arm = Arm(shape: .insert, span: point)
    candidate.subject = source.text(binding)
    collector.add(candidate)
  }
}
