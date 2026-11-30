// Arid code: code a test could check but shouldn't have to. Its mutants are still made, so each
// keeps its id, and marked with the reason the engine skips them, in the contract's words. The
// spike's survivors were mostly log calls removed, so they're arid from the start.

import SwiftSyntax

enum Arid {
  static let writesOutput = "arid: only writes output"
  static let checkMessage = "arid: only a failed check's message"
  static let checksCResult = "arid: only checks a C call's result"
  static let onlySizes = "arid: only sizes a collection's first allocation"
  static let callsOutput = "arid: only calls a function that only writes output"
  static let feedsOutput = "arid: only feeds a function that only writes output"

  /// Why `node`'s mutant is arid, or `nil` when it isn't. `output` names the project's functions
  /// that only write output.
  static func reason(for node: Syntax, output: OutputFunctions = .none) -> String? {
    if Capacity.onlySizes(node) { return onlySizes }
    var current: Syntax? = node
    while let here = current {
      if isBoundary(here) { return nil }
      if let call = here.as(FunctionCallExprSyntax.self) {
        if writesOutput(call) { return writesOutput }
        if output.isCalled(by: call) { return call.id == node.id ? callsOutput : feedsOutput }
        if isMessage(node, of: call) { return checkMessage }
        if CChecks.isCheck(of: node, in: call) { return checksCResult }
      }
      if let check = here.as(GuardStmtSyntax.self), CChecks.isCheck(of: node, in: check) {
        return checksCResult
      }
      current = here.parent
    }
    return nil
  }

  /// Functions that only write output.
  private static let outputFunctions: Set<String> = [
    "print", "debugPrint", "dump", "NSLog", "os_log", "os_signpost",
  ]
  /// A logger's methods, `os.Logger`'s and swift-log's.
  private static let logMethods: Set<String> = [
    "trace", "debug", "info", "notice", "warning", "warn", "error", "critical", "fault", "log",
    "verbose",
  ]

  /// `print(…)`, `os_log(…)`, `DDLogInfo(…)`, or a log method on something named as a logger:
  /// `logger.info(…)`, `Self.log.error(…)`, `Logger(subsystem: s, category: c).debug(…)`.
  static func writesOutput(_ call: FunctionCallExprSyntax) -> Bool {
    let callee = call.calledExpression
    if let name = callee.as(DeclReferenceExprSyntax.self)?.baseName.text {
      return outputFunctions.contains(name) || name.hasPrefix("DDLog")
    }
    guard let member = callee.as(MemberAccessExprSyntax.self), let base = member.base,
      logMethods.contains(member.declName.baseName.text)
    else { return false }
    return namesALogger(base)
  }

  /// The last name in `base`, `logger` in `self.logger` and `Logger` in `Logger(…)`, ends like a
  /// logger's.
  private static func namesALogger(_ base: ExprSyntax) -> Bool {
    var expression = base
    if let call = expression.as(FunctionCallExprSyntax.self) { expression = call.calledExpression }
    let name: String
    if let member = expression.as(MemberAccessExprSyntax.self) {
      name = member.declName.baseName.text
    } else if let reference = expression.as(DeclReferenceExprSyntax.self) {
      name = reference.baseName.text
    } else {
      return false
    }
    let lowered = name.lowercased()
    return lowered.hasSuffix("log") || lowered.hasSuffix("logger") || lowered.hasSuffix("logging")
  }

  /// Checks whose arguments after the first, or all of them, are only the message a failure
  /// prints.
  static let checks: Set<String> = ["assert", "precondition"]
  static let failures: Set<String> = [
    "assertionFailure", "preconditionFailure", "fatalError",
  ]

  /// Whether `node` is in a check's message: `assert(c, "…")`'s second argument, any of
  /// `fatalError`'s.
  private static func isMessage(_ node: Syntax, of call: FunctionCallExprSyntax) -> Bool {
    guard let name = call.calledExpression.as(DeclReferenceExprSyntax.self)?.baseName.text,
      let argument = call.arguments.firstIndex(where: { $0.range.contains(node.position) })
    else { return false }
    if failures.contains(name) { return true }
    return checks.contains(name) && argument != call.arguments.startIndex
  }

  private static func isBoundary(_ node: Syntax) -> Bool {
    node.is(CodeBlockSyntax.self) || node.is(ClosureExprSyntax.self)
      || node.is(MemberBlockSyntax.self)
  }
}
