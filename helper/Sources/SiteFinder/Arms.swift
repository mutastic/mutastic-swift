// The arm a site is written in: the nearest code around it the switch can choose between. Each arm
// is a whole statement, a local's value, or a condition, so no expression holds two mutants and
// a compiler error inside one arm names one mutant. Where no arm can stand, the site isn't made:
// a mutant whose error would land outside every arm can only be blamed by guessing.

import SwiftSyntax

enum Arms {
  /// The arm `node` is written in, or `nil` when there's none that keeps the code compiling.
  static func arm(for node: Syntax, source: Source) -> Arm? {
    var child = node
    while let parent = child.parent {
      if let condition = conditionArm(child: child, parent: parent) {
        return Arm(shape: .condition, span: source.span(condition))
      }
      if let item = child.as(CodeBlockItemSyntax.self) {
        let wrapped = wraps(item) && !hidesReturn(item)
        // The statement alone, not its `;`: the `;` stays after the arm's `if`, between it and
        // the statement after it on the line, `{ x += 1; return x }`.
        return wrapped ? Arm(shape: .statement, span: source.span(item.item)) : nil
      }
      if let value = initializerArm(child: child, parent: parent) {
        return Arm(shape: .initializer, span: source.span(value))
      }
      if isBoundary(parent) { return nil }
      child = parent
    }
    return nil
  }

  /// `child`, when it's the whole of a `Bool` condition: an element of an `if`, `guard` or
  /// `while` condition that is an expression, or a `repeat`'s condition.
  private static func conditionArm(child: Syntax, parent: Syntax) -> Syntax? {
    if let element = parent.as(ConditionElementSyntax.self) {
      guard case .expression(let expression) = element.condition, expression.id == child.id,
        let owner = element.parent?.parent, Arms.decides(owner)
      else { return nil }
      return child
    }
    if let repeatStmt = parent.as(RepeatStmtSyntax.self), repeatStmt.condition.id == child.id {
      return child
    }
    return nil
  }

  /// Whether `owner` is a statement whose conditions decide which way it goes, and may hold a
  /// ternary: an `if`, a `guard` or a `while`.
  static func decides(_ owner: Syntax) -> Bool {
    owner.is(IfExprSyntax.self) || owner.is(GuardStmtSyntax.self) || owner.is(WhileStmtSyntax.self)
  }

  /// A local's value, `E` in `let x = E` inside a body: `let x = if on(n) { E' } else { E }`.
  private static func initializerArm(child: Syntax, parent: Syntax) -> Syntax? {
    guard let clause = parent.as(InitializerClauseSyntax.self), clause.value.id == child.id,
      let binding = clause.parent?.as(PatternBindingSyntax.self),
      let variable = binding.parent?.parent?.as(VariableDeclSyntax.self),
      variable.parent?.is(CodeBlockItemSyntax.self) == true
    else { return nil }
    // `async let` starts a task with its value, which an `if` can't be.
    let isAsync = variable.modifiers.contains { $0.name.tokenKind == .keyword(.async) }
    return isAsync ? nil : child
  }

  /// Whether `item` can be put inside `if … { } else { }` and mean the same.
  static func wraps(_ item: CodeBlockItemSyntax) -> Bool {
    switch item.item {
    case .decl:
      // A declaration inside an `if` is gone from the code after it.
      return false
    case .stmt(let statement):
      if statement.is(DeferStmtSyntax.self) || statement.is(FallThroughStmtSyntax.self) {
        // A `defer` would run at the end of the `if`; `fallthrough` must end its case.
        return false
      }
      if let guardStmt = statement.as(GuardStmtSyntax.self) {
        // A guard's bindings and `#available` hold for the code after it, not the `if`'s.
        return guardStmt.conditions.allSatisfy { element in
          if case .expression = element.condition { return true }
          return false
        }
      }
      return true
    case .expr:
      return true
    }
  }

  /// Whether `item` holds a `return` of a closure around it that doesn't write its type. Swift
  /// infers that type from the closure's `return`s, and one inside an `if` is read differently:
  /// `compactMap { guard c else { return nil }; … }` would lose its optional, and the call fail
  /// outside the arm.
  /// A `return` that is the whole statement is written in both copies, and read as it was.
  static func hidesReturn(_ item: CodeBlockItemSyntax) -> Bool {
    if case .stmt(let statement) = item.item, statement.is(ReturnStmtSyntax.self) { return false }
    return item.allDescendants().contains { node in
      guard node.is(ReturnStmtSyntax.self), let owner = Arms.owner(of: node) else { return false }
      guard let closure = owner.as(ClosureExprSyntax.self) else { return false }
      return closure.signature?.returnClause == nil
        && closure.range.contains(item.positionAfterSkippingLeadingTrivia)
    }
  }

  /// The closure or declaration a `return` returns from.
  private static func owner(of node: Syntax) -> Syntax? {
    var current = node.parent
    while let ancestor = current {
      if ancestor.is(ClosureExprSyntax.self) || isBoundary(ancestor) { return ancestor }
      current = ancestor.parent
    }
    return nil
  }

  /// Where the search stops: a declaration's body, or code that isn't in one.
  private static func isBoundary(_ node: Syntax) -> Bool {
    node.is(FunctionDeclSyntax.self) || node.is(InitializerDeclSyntax.self)
      || node.is(DeinitializerDeclSyntax.self) || node.is(AccessorDeclSyntax.self)
      || node.is(AccessorBlockSyntax.self) || node.is(MemberBlockSyntax.self)
      || node.is(SourceFileSyntax.self)
  }
}
