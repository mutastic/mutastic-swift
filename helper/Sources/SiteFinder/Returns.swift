// `mutastic/return-value`: a returned value becomes another of its type, as plain from the
// declaration: `0` for a number, the other `Bool`, `""`, `nil`, an empty collection. A type the
// declaration doesn't name plainly gets none: a guess that's wrong only costs a build.

import SwiftSyntax

extension SiteVisitor {
  /// `value`, returned by `return` or as a body's only expression.
  func returned(_ value: ExprSyntax) {
    guard let enclosing = collector.enclosing(value), let type = enclosing.returnType,
      !Returns.inClosure(value, below: enclosing.node)
    else { return }
    let bare = Written.unwrapped(value)
    for replacement in Returns.replacements(for: bare, of: type) {
      // A returned comparison's `true` and `false` are remove-conditional's too: offered on the
      // same node, they make the same code, so the engine runs one of the two as twins.
      if let comparison = Returns.comparison(bare) {
        offerFolded(OperatorID.returnValue, comparison, to: replacement)
      } else {
        offer(OperatorID.returnValue, value, to: replacement)
      }
    }
  }
}

enum Returns {
  private static let numbers: Set<String> = [
    "Int", "Int8", "Int16", "Int32", "Int64", "UInt", "UInt8", "UInt16", "UInt32", "UInt64",
    "Double", "Float", "Float16", "Float80", "CGFloat", "TimeInterval", "Decimal",
  ]
  private static let strings: Set<String> = ["String", "Substring"]

  /// What `value` can become, as a value of `type`.
  static func replacements(for value: ExprSyntax, of type: TypeSyntax) -> [String] {
    let written = type.trimmedDescription.filter { !$0.isWhitespace }
    if numbers.contains(written) {
      let text = value.trimmedDescription
      return text == "0" || text == "0.0" ? ["1"] : ["0"]
    }
    if written == "Bool" {
      if let literal = value.as(BooleanLiteralExprSyntax.self) {
        return [literal.literal.tokenKind == .keyword(.true) ? "false" : "true"]
      }
      return ["true", "false"]
    }
    if strings.contains(written) {
      let isEmpty = value.as(StringLiteralExprSyntax.self)?.segments.allSatisfy {
        $0.trimmedDescription.isEmpty
      }
      return isEmpty == true ? [] : ["\"\""]
    }
    if written.hasSuffix("?") || written.hasPrefix("Optional<") {
      return value.is(NilLiteralExprSyntax.self) ? [] : ["nil"]
    }
    return collection(value, written)
  }

  private static func collection(_ value: ExprSyntax, _ written: String) -> [String] {
    let isArray = written.hasPrefix("[") && written.hasSuffix("]")
    let isSet = written.hasPrefix("Set<")
    guard isArray || isSet else { return [] }
    let empty = isArray && topLevelColon(written) ? "[:]" : "[]"
    if let array = value.as(ArrayExprSyntax.self), array.elements.isEmpty { return [] }
    if value.is(DictionaryExprSyntax.self), value.trimmedDescription == "[:]" { return [] }
    return [empty]
  }

  /// `[K: V]` has a colon outside any brackets inside it.
  private static func topLevelColon(_ written: String) -> Bool {
    var depth = 0
    for character in written.dropFirst().dropLast() {
      switch character {
      case "[", "<", "(": depth += 1
      case "]", ">", ")": depth -= 1
      case ":" where depth == 0: return true
      default: break
      }
    }
    return false
  }

  /// `value` as a comparison, `n > 0`, when it is one.
  static func comparison(_ value: ExprSyntax) -> InfixOperatorExprSyntax? {
    guard let infix = value.as(InfixOperatorExprSyntax.self),
      let written = infix.operator.as(BinaryOperatorExprSyntax.self)?.operator.text,
      Comparisons.all.contains(written)
    else { return nil }
    return infix
  }

  /// Whether a closure between `value` and its declaration owns the `return`.
  static func inClosure(_ value: some SyntaxProtocol, below declaration: Syntax) -> Bool {
    closure(around: value, below: declaration) != nil
  }

  /// The innermost closure between `node` and its declaration.
  static func closure(around node: some SyntaxProtocol, below top: Syntax) -> ClosureExprSyntax? {
    var current = node.parent
    while let ancestor = current, ancestor.id != top.id {
      if let closure = ancestor.as(ClosureExprSyntax.self) { return closure }
      current = ancestor.parent
    }
    return nil
  }

  /// Whether `closure` gives back a value: it writes a type that isn't `Void`, or a `return` of
  /// its own has one.
  static func givesBack(_ closure: ClosureExprSyntax) -> Bool {
    if let type = closure.signature?.returnClause?.type.trimmedDescription {
      return !["Void", "()"].contains(type)
    }
    return closure.statements.allDescendants().contains { node in
      guard let statement = node.as(ReturnStmtSyntax.self), statement.expression != nil else {
        return false
      }
      return Self.closure(around: statement, below: Syntax(closure.statements))?.id == nil
    }
  }
}
