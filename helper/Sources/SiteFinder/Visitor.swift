// Walks a folded tree and hands each operator the nodes it reads. The operators are in the files
// named for their families: Binary, Conditions, Statements, Returns, Calls and Optionals.

import SwiftSyntax

final class SiteVisitor: SyntaxVisitor {
  let collector: Collector
  /// Each declaration's locals, read once.
  private var localsByDeclaration: [SyntaxIdentifier: Locals] = [:]

  init(collector: Collector) {
    self.collector = collector
    super.init(viewMode: .sourceAccurate)
  }

  var source: Source { collector.source }

  func locals(of enclosing: Enclosing) -> Locals {
    if let known = localsByDeclaration[enclosing.node.id] { return known }
    let locals = Locals(in: enclosing.node)
    localsByDeclaration[enclosing.node.id] = locals
    return locals
  }

  /// Offers `operatorID`'s change of `node` (or of `edit`, when it's narrower) to `replacement`.
  func offer(
    _ operatorID: String,
    _ node: some SyntaxProtocol,
    edit: Span? = nil,
    to replacement: String,
    caret: Span? = nil
  ) {
    collector.add(
      Candidate(
        operatorID: operatorID, node: Syntax(node), edit: edit ?? source.span(node),
        replacement: replacement, caret: caret
      )
    )
  }

  /// Offers a change to one of `node`'s operators, which relies on how they're folded.
  func offerFolded(
    _ operatorID: String,
    _ node: InfixOperatorExprSyntax,
    edit: Span? = nil,
    to replacement: String,
    caret: Span? = nil
  ) {
    var candidate = Candidate(
      operatorID: operatorID, node: Syntax(node), edit: edit ?? source.span(node),
      replacement: replacement, caret: caret
    )
    candidate.folded = true
    collector.add(candidate)
  }

  override func visit(_ node: InfixOperatorExprSyntax) -> SyntaxVisitorContinueKind {
    binary(node)
    return .visitChildren
  }

  override func visit(_ node: PrefixOperatorExprSyntax) -> SyntaxVisitorContinueKind {
    negation(node)
    return .visitChildren
  }

  override func visit(_ node: ConditionElementListSyntax) -> SyntaxVisitorContinueKind {
    conditions(node)
    return .visitChildren
  }

  override func visit(_ node: RepeatStmtSyntax) -> SyntaxVisitorContinueKind {
    leaves(of: node.condition)
    return .visitChildren
  }

  override func visit(_ node: CodeBlockItemSyntax) -> SyntaxVisitorContinueKind {
    statement(node)
    return .visitChildren
  }

  override func visit(_ node: ReturnStmtSyntax) -> SyntaxVisitorContinueKind {
    if let value = node.expression { returned(value) }
    return .visitChildren
  }

  override func visit(_ node: FunctionCallExprSyntax) -> SyntaxVisitorContinueKind {
    call(node)
    return .visitChildren
  }

  override func visit(_ node: MemberAccessExprSyntax) -> SyntaxVisitorContinueKind {
    property(node)
    return .visitChildren
  }

  override func visit(_ node: TryExprSyntax) -> SyntaxVisitorContinueKind {
    tried(node)
    return .visitChildren
  }

  override func visit(_ node: OptionalChainingExprSyntax) -> SyntaxVisitorContinueKind {
    chained(node)
    return .visitChildren
  }

  override func visit(_ node: BooleanLiteralExprSyntax) -> SyntaxVisitorContinueKind {
    argumentConstant(node)
    return .visitChildren
  }
}

/// What a replacement looks like written into code around it.
enum Written {
  /// `text`, in parentheses unless it's one token or a call or member of one, which nothing next
  /// to it can split.
  static func grouped(_ expression: ExprSyntax, _ text: String) -> String {
    let plain =
      expression.is(DeclReferenceExprSyntax.self) || expression.is(IntegerLiteralExprSyntax.self)
      || expression.is(FloatLiteralExprSyntax.self) || expression.is(BooleanLiteralExprSyntax.self)
      || expression.is(StringLiteralExprSyntax.self) || expression.is(TupleExprSyntax.self)
      || expression.is(MemberAccessExprSyntax.self) || expression.is(FunctionCallExprSyntax.self)
      || expression.is(SubscriptCallExprSyntax.self)
    return plain ? text : "(\(text))"
  }

  /// Whether `node` is a whole expression where it stands, so no operator next to it can take
  /// part of what replaces it: a statement, a condition, a value, an argument, an element.
  static func standsAlone(_ node: Syntax) -> Bool {
    guard let parent = node.parent else { return true }
    return parent.is(CodeBlockItemSyntax.self) || parent.is(ConditionElementSyntax.self)
      || parent.is(InitializerClauseSyntax.self) || parent.is(ReturnStmtSyntax.self)
      || parent.is(LabeledExprSyntax.self) || parent.is(ThrowStmtSyntax.self)
      || parent.is(ExpressionStmtSyntax.self) || parent.is(RepeatStmtSyntax.self)
      || parent.is(ArrayElementSyntax.self) || parent.is(DictionaryElementSyntax.self)
  }

  /// The expression inside any parentheses around it.
  static func unwrapped(_ expression: ExprSyntax) -> ExprSyntax {
    var current = expression
    while let inside = inside(current) { current = inside }
    return current
  }

  /// What's inside `(e)`: parentheses around one expression, not a tuple.
  private static func inside(_ expression: ExprSyntax) -> ExprSyntax? {
    guard let tuple = expression.as(TupleExprSyntax.self), tuple.elements.count == 1,
      let only = tuple.elements.first, only.label == nil
    else { return nil }
    return only.expression
  }
}
