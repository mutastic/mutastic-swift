// The library's methods swapped for their counterparts (`hasPrefix` and `hasSuffix`, `min` and
// `max`, `first` and `last`), `contains(where:)` and `allSatisfy`, a chain's stage left out, and
// a `true` or `false` argument, default argument or stored value turned over. Each is decided
// from the name: a name that means something else in the project doesn't compile, and the build
// withdraws it.

import SwiftSyntax

extension SiteVisitor {
  func call(_ node: FunctionCallExprSyntax) {
    if let function = node.calledExpression.as(DeclReferenceExprSyntax.self) {
      let name = function.baseName
      if let other = Counterparts.swapMathFunctions[name.text] {
        offer(OperatorID.swapMath, node, edit: source.span(name), to: other)
      }
      return
    }
    guard let member = node.calledExpression.as(MemberAccessExprSyntax.self), member.base != nil
    else { return }
    let name = member.declName.baseName
    let swaps: [(String, [String: String])] = [
      (OperatorID.swapString, Counterparts.swapString),
      (OperatorID.swapMath, Counterparts.swapMath),
      (OperatorID.swapIndexOf, Counterparts.swapIndexOf),
    ]
    for (operatorID, pairs) in swaps {
      if let other = pairs[name.text] {
        offer(operatorID, node, edit: source.span(name), to: other)
      }
    }
    ends(node, name)
    matched(node, name)
    stage(node, member)
  }

  /// `first`, `last` and the like, as properties.
  func property(_ node: MemberAccessExprSyntax) {
    guard node.base != nil else { return }
    let call = node.parent?.as(FunctionCallExprSyntax.self)
    if call?.calledExpression.id == node.id { return }
    let name = node.declName.baseName
    if name.text == "first" || name.text == "last" {
      offer(
        OperatorID.swapEnds, node, edit: source.span(name),
        to: name.text == "first" ? "last" : "first")
    }
  }

  /// `removeFirst()`, `dropLast(n)`, `prefix(n)`, `first(where:)`: the other end.
  private func ends(_ node: FunctionCallExprSyntax, _ name: TokenSyntax) {
    guard let other = Counterparts.swapEnds[name.text] else { return }
    let labels = node.arguments.map { $0.label?.text }
    switch name.text {
    case "prefix", "suffix":
      // `prefix(upTo:)` and `prefix(while:)` have no `suffix` of the same shape.
      guard labels == [nil] else { return }
    case "first", "last":
      guard labels == ["where"] || (labels.isEmpty && node.trailingClosure != nil) else { return }
    default:
      break
    }
    offer(OperatorID.swapEnds, node, edit: source.span(name), to: other)
  }

  /// `contains(where: p)` becomes `allSatisfy(p)`, and the other way round.
  private func matched(_ node: FunctionCallExprSyntax, _ name: TokenSyntax) {
    let arguments = Array(node.arguments)
    let start = source.span(name).start
    switch (name.text, arguments.count, node.trailingClosure != nil) {
    case ("contains", 1, false) where arguments[0].label?.text == "where":
      let through = Span(start: start, end: source.span(arguments[0].expression).start)
      offer(OperatorID.swapMatch, node, edit: through, to: "allSatisfy(")
    case ("contains", 0, true):
      offer(OperatorID.swapMatch, node, edit: source.span(name), to: "allSatisfy")
    case ("allSatisfy", 1, false) where arguments[0].label == nil:
      let through = Span(start: start, end: source.span(arguments[0].expression).start)
      offer(OperatorID.swapMatch, node, edit: through, to: "contains(where: ")
    case ("allSatisfy", 0, true):
      offer(OperatorID.swapMatch, node, edit: source.span(name), to: "contains")
    default:
      break
    }
  }

  /// `.filter(p)`, `.sorted()`, `.reversed()` and the like, left out of a chain that goes on, or
  /// of the sequence a `for` loop walks.
  private func stage(_ node: FunctionCallExprSyntax, _ member: MemberAccessExprSyntax) {
    let name = member.declName.baseName.text
    guard Counterparts.stages.contains(name) else { return }
    if let next = node.parent?.as(MemberAccessExprSyntax.self), next.base?.id == Syntax(node).id {
      let blind = Counterparts.orderBlind.contains(next.declName.baseName.text)
      if blind && (name == "sorted" || name == "reversed") { return }
    } else if let loop = node.parent?.as(ForStmtSyntax.self), loop.sequence.id == Syntax(node).id {
      // The loop walks what the stage gives.
    } else {
      return
    }
    let edit = Span(start: source.span(member.period).start, end: source.span(node).end)
    offer(OperatorID.removeStage, node, edit: edit, to: "", caret: source.span(member.declName))
  }

  /// A `true` or `false` passed to a call, or set outside a body, turned over.
  func argumentConstant(_ node: BooleanLiteralExprSyntax) {
    guard isPassed(node) || isValueOutsideBodies(node) else { return }
    let flipped = node.literal.tokenKind == .keyword(.true) ? "false" : "true"
    offer(OperatorID.booleanConstant, node, to: flipped)
  }

  /// `true` in `f(x: true)`.
  private func isPassed(_ node: BooleanLiteralExprSyntax) -> Bool {
    guard let argument = node.parent?.as(LabeledExprSyntax.self) else { return false }
    return argument.parent?.parent?.is(FunctionCallExprSyntax.self) == true
  }

  /// `true` as the whole of a default argument, `bold: Bool = true`, a value a call leaves out
  /// passes; or of a stored property's or a global's value, `var bold = true`, a flag set where
  /// it's declared.
  private func isValueOutsideBodies(_ node: BooleanLiteralExprSyntax) -> Bool {
    guard let clause = node.parent?.as(InitializerClauseSyntax.self) else { return false }
    return Values.owner(of: clause) != nil
  }
}
