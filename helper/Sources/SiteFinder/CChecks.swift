// A check of a C call's result: `precondition(err == 0, …)` after `let err = pthread_mutex_init(…)`.
// No test can make the C library fail, so a mutant of the check, or of the check's call, is never
// caught, and says nothing of the tests: arid. Without types, a C call is told by its shape, and
// the rule would rather miss one than call Swift logic arid:
//
// - a call of a free function, not a method, whose name is lowercase with an underscore
//   (`pthread_mutex_init`, `clock_gettime`, `posix_spawn`), as Swift's own names never are, or
//   one of a few POSIX names without one (`open`, `close`, `fcntl`, `kevent`);
// - compared, with `==`, `!=`, `<`, `>`, `<=` or `>=`, with a constant: a whole number, or a name
//   in capitals, as C's are (`EINTR`);
// - directly, or through a name the nearest earlier statement of its block sets to such a call;
// - as the condition of `precondition` or `assert`, or of a `guard` whose `else` only fails
//   (`fatalError`, `preconditionFailure`).

import SwiftSyntax

enum CChecks {
  /// POSIX calls whose names have no underscore.
  private static let posix: Set<String> = [
    "open", "close", "read", "write", "fcntl", "ioctl", "kevent", "kqueue", "pipe", "dup", "dup2",
    "fstat", "stat", "lstat", "mkdir", "rmdir", "unlink", "rename", "socket", "bind", "listen",
    "accept", "connect", "getaddrinfo", "mmap", "munmap", "setsockopt", "getsockopt", "sysctl",
    "gettimeofday", "nanosleep", "sigaction", "waitpid", "fsync", "ftruncate", "lseek",
  ]

  private static let comparisons: Set<String> = ["==", "!=", "<", ">", "<=", ">="]

  /// Whether `node` is `call`, or in its condition, and `call` is `precondition` or `assert` of a
  /// C call's result.
  static func isCheck(of node: Syntax, in call: FunctionCallExprSyntax) -> Bool {
    guard let name = call.calledExpression.as(DeclReferenceExprSyntax.self)?.baseName.text,
      Arid.checks.contains(name), let condition = call.arguments.first
    else { return false }
    let inCondition = condition.range.contains(node.position)
    guard node.id == Syntax(call).id || inCondition else { return false }
    return checksResult(condition.expression, at: Syntax(call))
  }

  /// Whether `node` is `check`, or in its condition, and `check` is a `guard` of a C call's result
  /// whose `else` only fails.
  static func isCheck(of node: Syntax, in check: GuardStmtSyntax) -> Bool {
    let inConditions = check.conditions.range.contains(node.position)
    guard node.id == Syntax(check).id || inConditions, check.conditions.count == 1,
      case .expression(let condition) = check.conditions.first?.condition,
      onlyFails(check.body)
    else { return false }
    return checksResult(condition, at: Syntax(check))
  }

  /// Whether `body` does nothing but fail: one call of `fatalError` or `preconditionFailure`.
  private static func onlyFails(_ body: CodeBlockSyntax) -> Bool {
    guard body.statements.count == 1,
      case .expr(let expression) = body.statements.first?.item,
      let call = expression.as(FunctionCallExprSyntax.self),
      let name = call.calledExpression.as(DeclReferenceExprSyntax.self)?.baseName.text
    else { return false }
    return name == "fatalError" || name == "preconditionFailure"
  }

  /// The expression a tuple of one holds, `(x)`'s `x`; none for anything else.
  private static func onlyElement(of expression: ExprSyntax) -> ExprSyntax? {
    guard let tuple = expression.as(TupleExprSyntax.self), tuple.elements.count == 1 else {
      return nil
    }
    return tuple.elements.first?.expression
  }

  /// Whether `expression` compares a C call's result with a constant.
  private static func checksResult(_ expression: ExprSyntax, at statement: Syntax) -> Bool {
    var expression = expression
    while let inner = onlyElement(of: expression) {
      expression = inner
    }
    guard let infix = expression.as(InfixOperatorExprSyntax.self),
      let written = infix.operator.as(BinaryOperatorExprSyntax.self)?.operator.text,
      comparisons.contains(written)
    else { return false }
    let (left, right) = (infix.leftOperand, infix.rightOperand)
    if isConstant(right) { return isResult(left, at: statement) }
    if isConstant(left) { return isResult(right, at: statement) }
    return false
  }

  /// A whole number, negative too, or a name in capitals: `0`, `-1`, `EINTR`.
  private static func isConstant(_ expression: ExprSyntax) -> Bool {
    if expression.is(IntegerLiteralExprSyntax.self) { return true }
    if let prefix = expression.as(PrefixOperatorExprSyntax.self), prefix.operator.text == "-" {
      return prefix.expression.is(IntegerLiteralExprSyntax.self)
    }
    guard let name = expression.as(DeclReferenceExprSyntax.self)?.baseName.text else {
      return false
    }
    return name.first?.isLetter == true && name == name.uppercased()
  }

  /// A C call, or a name the nearest earlier statement of the check's block sets to one.
  private static func isResult(_ expression: ExprSyntax, at statement: Syntax) -> Bool {
    if let call = expression.as(FunctionCallExprSyntax.self) { return isCCall(call) }
    guard let name = expression.as(DeclReferenceExprSyntax.self)?.baseName.text,
      let value = lastValue(of: name, before: statement)
    else { return false }
    return value.as(FunctionCallExprSyntax.self).map(isCCall) ?? false
  }

  /// A call of a free function with C's shape of name.
  private static func isCCall(_ call: FunctionCallExprSyntax) -> Bool {
    guard let name = call.calledExpression.as(DeclReferenceExprSyntax.self)?.baseName.text else {
      return false
    }
    if posix.contains(name) { return true }
    let lowercase = name.allSatisfy { $0.isLowercase || $0.isNumber || $0 == "_" }
    return lowercase && name.contains("_") && !name.hasPrefix("_")
  }

  /// The value the nearest statement before `statement`, in its own block, gives `name`: a
  /// `let`'s or `var`'s first value, or an assignment's.
  private static func lastValue(of name: String, before statement: Syntax) -> ExprSyntax? {
    var item: Syntax? = statement
    while let here = item, !here.is(CodeBlockItemSyntax.self) { item = here.parent }
    guard let item = item?.as(CodeBlockItemSyntax.self),
      let list = item.parent?.as(CodeBlockItemListSyntax.self),
      let index = list.firstIndex(where: { $0.id == item.id })
    else { return nil }
    for earlier in list[..<index].reversed() {
      if let value = value(of: name, in: earlier) { return value }
    }
    return nil
  }

  private static func value(of name: String, in item: CodeBlockItemSyntax) -> ExprSyntax? {
    switch item.item {
    case .decl(let declaration):
      guard let variable = declaration.as(VariableDeclSyntax.self) else { return nil }
      let binding = variable.bindings.first {
        $0.pattern.as(IdentifierPatternSyntax.self)?.identifier.text == name
      }
      return binding?.initializer?.value
    case .expr(let expression):
      guard let assignment = expression.as(InfixOperatorExprSyntax.self),
        assignment.operator.is(AssignmentExprSyntax.self),
        assignment.leftOperand.as(DeclReferenceExprSyntax.self)?.baseName.text == name
      else { return nil }
      return assignment.rightOperand
    default:
      return nil
    }
  }
}
