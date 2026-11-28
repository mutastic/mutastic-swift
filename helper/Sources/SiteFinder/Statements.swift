// Statements removed: a call, an assignment, a guard. A removal that would leave the code not
// compiling outside its own arm isn't made: a variable's first value, a property an initializer
// must set, a closure's or a getter's only expression, which is what it gives back.

import SwiftSyntax

extension SiteVisitor {
  func statement(_ item: CodeBlockItemSyntax) {
    guard let enclosing = collector.enclosing(item) else { return }
    switch item.item {
    case .expr(let expression):
      let branches = expression.is(IfExprSyntax.self) || expression.is(SwitchExprSyntax.self)
      if isOnlyExpression(item, of: enclosing), enclosing.returnType != nil, !branches {
        returned(expression)
      }
      let core = Statements.core(of: expression)
      if let call = core.as(FunctionCallExprSyntax.self) {
        removedCall(item, call, enclosing)
      } else if let assignment = Statements.assignment(core) {
        removedAssignment(item, assignment, enclosing)
      }
    case .stmt(let statement):
      if let guardStmt = statement.as(GuardStmtSyntax.self), Arms.wraps(item) {
        offer(
          OperatorID.removeGuard, guardStmt, edit: source.span(item), to: "",
          caret: source.span(guardStmt.guardKeyword))
      }
    case .decl:
      break
    }
  }

  /// Whether `item` is all its closure's or its declaration's body holds, so its value is what
  /// the body gives back.
  private func isOnlyExpression(_ item: CodeBlockItemSyntax, of enclosing: Enclosing) -> Bool {
    guard let list = item.parent?.as(CodeBlockItemListSyntax.self), list.count == 1 else {
      return false
    }
    let owner = list.parent?.is(CodeBlockSyntax.self) == true ? list.parent?.parent : list.parent
    return owner?.id == enclosing.node.id
  }

  private func isClosureBody(_ item: CodeBlockItemSyntax) -> Bool {
    guard let list = item.parent?.as(CodeBlockItemListSyntax.self) else { return false }
    return list.count == 1 && list.parent?.is(ClosureExprSyntax.self) == true
  }

  private func removedCall(
    _ item: CodeBlockItemSyntax, _ call: FunctionCallExprSyntax, _ enclosing: Enclosing
  ) {
    if Statements.neverReturns(call) || Statements.delegates(call) { return }
    let givesBack = isOnlyExpression(item, of: enclosing) && enclosing.returnType != nil
    if isClosureBody(item) || givesBack { return }
    if assignsFirstValue(item, enclosing) || mayNeverReturn(item, enclosing) { return }
    offer(
      OperatorID.removeVoidCall, call, edit: source.span(item), to: "",
      caret: source.span(call.calledExpression))
  }

  /// Whether `item` ends a block that can't fall through: a `guard`'s `else`, or any block of a
  /// declaration that gives back a value or of an initializer. A call there compiles only because it never returns,
  /// as a project's own `-> Never` function doesn't, and without it the block falls off its end.
  private func mayNeverReturn(_ item: CodeBlockItemSyntax, _ enclosing: Enclosing) -> Bool {
    guard let list = item.parent?.as(CodeBlockItemListSyntax.self), list.last?.id == item.id
    else { return false }
    if list.parent?.parent?.is(GuardStmtSyntax.self) == true { return true }
    // An initializer's block that falls off its end may leave a property unset.
    if let closure = Returns.closure(around: item, below: enclosing.node) {
      return Returns.givesBack(closure)
    }
    return enclosing.returnType != nil || enclosing.isInitializer
  }

  private func assignsFirstValue(_ item: CodeBlockItemSyntax, _ enclosing: Enclosing) -> Bool {
    Statements.assignsFirstValue(
      Syntax(item), locals: locals(of: enclosing), initializer: enclosing.isInitializer)
  }

  private func removedAssignment(
    _ item: CodeBlockItemSyntax, _ assignment: InfixOperatorExprSyntax, _ enclosing: Enclosing
  ) {
    let target = assignment.leftOperand
    let value = assignment.rightOperand
    let caret = source.span(target)
    if target.is(DiscardAssignmentExprSyntax.self) {
      if Statements.core(of: value).is(FunctionCallExprSyntax.self) {
        offer(
          OperatorID.removeDiscardedCall, value, edit: source.span(item), to: "", caret: caret)
      }
      return
    }
    if assignsFirstValue(item, enclosing) { return }
    let kept = Statements.untyped(value) ? "" : "_ = " + source.text(value)
    // A name that isn't a local is a property, written through an implicit `self`.
    let name = target.as(DeclReferenceExprSyntax.self)?.baseName.text
    let isLocal = name.map(locals(of: enclosing).all.contains) ?? false
    let operatorID = isLocal ? OperatorID.removeAssignment : OperatorID.removeFieldWrite
    offer(operatorID, assignment, edit: source.span(item), to: kept, caret: caret)
  }
}

enum Statements {
  /// The expression under any `try` and `await`.
  static func core(of expression: ExprSyntax) -> ExprSyntax {
    var current = expression
    while true {
      if let tried = current.as(TryExprSyntax.self) {
        current = tried.expression
      } else if let awaited = current.as(AwaitExprSyntax.self) {
        current = awaited.expression
      } else {
        return current
      }
    }
  }

  /// `expression`, when it's an assignment, `x = v`.
  static func assignment(_ expression: some SyntaxProtocol) -> InfixOperatorExprSyntax? {
    guard let infix = expression.as(InfixOperatorExprSyntax.self),
      infix.operator.is(AssignmentExprSyntax.self)
    else { return nil }
    return infix
  }

  /// Functions that never return: removing a call to one leaves a path that falls off the end.
  private static let neverReturning: Set<String> = [
    "fatalError", "preconditionFailure", "abort", "exit", "dispatchMain",
  ]

  static func neverReturns(_ call: FunctionCallExprSyntax) -> Bool {
    guard let name = call.calledExpression.as(DeclReferenceExprSyntax.self)?.baseName.text else {
      return false
    }
    return neverReturning.contains(name)
  }

  /// `super.init(…)` and `self.init(…)`, which an initializer can't do without.
  static func delegates(_ call: FunctionCallExprSyntax) -> Bool {
    call.calledExpression.as(MemberAccessExprSyntax.self)?.declName.baseName.text == "init"
  }

  /// A value whose type only its place gives: `nil`, `[]`, `.zero`, `{ … }`.
  static func untyped(_ expression: ExprSyntax) -> Bool {
    let bare = Written.unwrapped(expression)
    if bare.is(NilLiteralExprSyntax.self) || bare.is(ClosureExprSyntax.self) { return true }
    if let array = bare.as(ArrayExprSyntax.self) { return array.elements.isEmpty }
    if bare.is(DictionaryExprSyntax.self) { return true }
    if let member = bare.as(MemberAccessExprSyntax.self) { return member.base == nil }
    if let call = bare.as(FunctionCallExprSyntax.self) {
      return call.calledExpression.as(MemberAccessExprSyntax.self).map { $0.base == nil } ?? false
    }
    return false
  }

  /// Whether `statement` writes a value that may be the first its variable gets: one declared
  /// with none (`let x: Int`), or in an initializer, a property (`self.x`, or a name that isn't
  /// a local). Removing it leaves the variable unset where it's read, outside the arm.
  static func assignsFirstValue(_ statement: Syntax, locals: Locals, initializer: Bool) -> Bool {
    ([statement] + statement.allDescendants()).contains {
      writes($0, locals: locals, initializer: initializer)
    }
  }

  private static func writes(_ node: Syntax, locals: Locals, initializer: Bool) -> Bool {
    guard let target = assignment(node)?.leftOperand else { return false }
    if let name = target.as(DeclReferenceExprSyntax.self)?.baseName.text {
      if locals.unset.contains(name) { return true }
      return initializer && !locals.all.contains(name)
    }
    guard initializer, let member = target.as(MemberAccessExprSyntax.self) else { return false }
    return member.base?.as(DeclReferenceExprSyntax.self)?.baseName.tokenKind == .keyword(.self)
  }
}

/// The local variables a declaration's body declares, and those declared without a value.
struct Locals {
  private(set) var all: Set<String> = []
  private(set) var unset: Set<String> = []

  init(in declaration: Syntax) {
    for node in declaration.allDescendants() {
      guard let binding = node.as(PatternBindingSyntax.self),
        let name = binding.pattern.as(IdentifierPatternSyntax.self)?.identifier.text
      else { continue }
      all.insert(name)
      if binding.initializer == nil && binding.accessorBlock == nil { unset.insert(name) }
    }
  }
}

extension SyntaxProtocol {
  /// Every node under this one.
  func allDescendants() -> [Syntax] {
    var found: [Syntax] = []
    var stack = Array(children(viewMode: .sourceAccurate))
    while let node = stack.popLast() {
      found.append(node)
      stack.append(contentsOf: node.children(viewMode: .sourceAccurate))
    }
    return found
  }
}
