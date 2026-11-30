// The project's own functions that only write output (the contract's decision 42): a removed
// `logSaved(id)`, whose body is only `print(…)`, was counted at every call site while the print
// inside it was skipped. Decided from the source of every file the site finder is given, never by
// a name alone, and the rule would rather miss one than call logic arid.

import SwiftParser
import SwiftSyntax

/// The names of the functions, in every file given, that only write output. A name qualifies
/// only when every function by that name does, so an overload, an override or a protocol's
/// requirement of the same name that might run instead keeps its calls counted.
public struct OutputFunctions: Sendable {
  public let names: Set<String>

  public static let none = OutputFunctions(names: [])

  public init(names: Set<String>) {
    self.names = names
  }

  /// The functions of `files` that only write output: a least fixpoint, so a function that calls
  /// itself, or another that calls it back, never qualifies.
  public static func find(in files: [SourceFileSyntax]) -> OutputFunctions {
    var byName: [String: [FunctionDeclSyntax]] = [:]
    for file in files {
      for function in Declarations(file).functions {
        byName[function.name.text, default: []].append(function)
      }
    }
    let candidates = byName.filter { $0.value.allSatisfy(isShapedForOutput) }
    var names: Set<String> = []
    var grew = true
    while grew {
      grew = false
      for (name, functions) in candidates where !names.contains(name) {
        if functions.allSatisfy({ onlyWritesOutput($0.body, calling: names) }) {
          names.insert(name)
          grew = true
        }
      }
    }
    return OutputFunctions(names: names)
  }

  /// The functions of `texts`: for tests.
  public static func find(inTexts texts: [String]) -> OutputFunctions {
    find(in: texts.map { Parser.parse(source: $0) })
  }

  /// Whether `call` is a statement that calls one of these functions with plain values: by its
  /// name, or on `self`, `Self` or a type's name.
  func isCalled(by call: FunctionCallExprSyntax) -> Bool {
    guard call.parent?.is(CodeBlockItemSyntax.self) == true,
      let name = Self.callee(call), names.contains(name)
    else { return false }
    return Plain.arguments(call)
  }

  static func callee(_ call: FunctionCallExprSyntax) -> String? {
    let called = call.calledExpression
    if let reference = called.as(DeclReferenceExprSyntax.self) {
      return reference.baseName.text
    }
    guard let member = called.as(MemberAccessExprSyntax.self),
      let base = member.base?.as(DeclReferenceExprSyntax.self)?.baseName.text,
      base == "self" || base == "Self" || base.first?.isUppercase == true
    else { return nil }
    return member.declName.baseName.text
  }

  /// A function that gives back nothing, with a body, that can't wait, throw, change its
  /// arguments or itself, or be replaced: not `async`, `throws`, `mutating`, `override`, `open` or
  /// `dynamic`, nor in a protocol or its extension, with no `inout` parameter.
  private static func isShapedForOutput(_ function: FunctionDeclSyntax) -> Bool {
    guard function.body != nil, function.signature.effectSpecifiers == nil else { return false }
    let returned = function.signature.returnClause?.type.trimmedDescription ?? "Void"
    guard returned == "Void" || returned == "()" else { return false }
    let refused: Set<String> = ["mutating", "override", "open", "dynamic"]
    if function.modifiers.contains(where: { refused.contains($0.name.text) }) { return false }
    if function.signature.parameterClause.parameters.contains(where: {
      $0.type.is(AttributedTypeSyntax.self)
    }) {
      return false
    }
    var parent = function.parent
    while let here = parent {
      if here.is(ProtocolDeclSyntax.self) { return false }
      if let extended = here.as(ExtensionDeclSyntax.self), extended.inheritanceClause != nil {
        return false
      }
      parent = here.parent
    }
    return true
  }

  /// Whether `body` writes output, and does nothing else: each statement an output call, a call of
  /// one of `names`, a `let` of a plain value, or an `if` on plain values around only those.
  private static func onlyWritesOutput(_ body: CodeBlockSyntax?, calling: Set<String>) -> Bool {
    let names = calling
    guard let statements = body?.statements else { return false }
    var writes = false
    return onlyOutput(statements, calling: names, writes: &writes) && writes
  }

  private static func onlyOutput(
    _ statements: CodeBlockItemListSyntax, calling names: Set<String>, writes: inout Bool
  ) -> Bool {
    statements.allSatisfy { item in
      switch item.item {
      case .expr(let expression):
        return isOutput(expression, calling: names, writes: &writes)
      case .decl(let declaration):
        return Plain.binding(declaration)
      case .stmt(let statement):
        // An `if` in a statement's place is an expression in a statement.
        guard let expression = statement.as(ExpressionStmtSyntax.self)?.expression else {
          return false
        }
        return isOutput(expression, calling: names, writes: &writes)
      }
    }
  }

  private static func isOutput(
    _ expression: ExprSyntax, calling names: Set<String>, writes: inout Bool
  ) -> Bool {
    if let call = expression.as(FunctionCallExprSyntax.self) {
      let ownCall = callee(call).map(names.contains) ?? false
      guard (Arid.writesOutput(call) || ownCall) && Plain.arguments(call) else { return false }
      writes = true
      return true
    }
    guard let branch = expression.as(IfExprSyntax.self) else { return false }
    let plainConditions = branch.conditions.allSatisfy { element in
      if case .expression(let condition) = element.condition { return Plain.value(condition) }
      return false
    }
    guard plainConditions, onlyOutput(branch.body.statements, calling: names, writes: &writes)
    else { return false }
    switch branch.elseBody {
    case nil: return true
    case .codeBlock(let block): return onlyOutput(block.statements, calling: names, writes: &writes)
    case .ifExpr(let next): return isOutput(ExprSyntax(next), calling: names, writes: &writes)
    }
  }
}

/// Every function declared in a file, in a type, in another's body or neither: one inside a
/// body may be the one a call by its name runs.
private final class Declarations: SyntaxVisitor {
  private(set) var functions: [FunctionDeclSyntax] = []

  init(_ file: SourceFileSyntax) {
    super.init(viewMode: .sourceAccurate)
    walk(file)
  }

  override func visit(_ node: FunctionDeclSyntax) -> SyntaxVisitorContinueKind {
    functions.append(node)
    return .visitChildren
  }
}

/// Values worked out with no side effect: no call, no store, no closure, nothing that can trap or
/// wait.
enum Plain {
  static func arguments(_ call: FunctionCallExprSyntax) -> Bool {
    call.trailingClosure == nil && call.additionalTrailingClosures.isEmpty
      && call.arguments.allSatisfy { value($0.expression) }
  }

  /// A `let` of plain values, each to a name.
  static func binding(_ declaration: DeclSyntax) -> Bool {
    guard let variable = declaration.as(VariableDeclSyntax.self),
      variable.bindingSpecifier.text == "let"
    else { return false }
    return variable.bindings.allSatisfy { binding in
      binding.pattern.is(IdentifierPatternSyntax.self) && binding.accessorBlock == nil
        && (binding.initializer.map { value($0.value) } ?? false)
    }
  }

  static func value(_ expression: ExprSyntax) -> Bool {
    if isLeaf(expression) { return true }
    if let text = expression.as(StringLiteralExprSyntax.self) {
      return text.segments.allSatisfy { segment in
        segment.as(ExpressionSegmentSyntax.self)?.expressions.allSatisfy { value($0.expression) }
          ?? true
      }
    }
    return composed(expression) ?? false
  }

  /// A literal or a name.
  private static func isLeaf(_ expression: ExprSyntax) -> Bool {
    expression.is(IntegerLiteralExprSyntax.self) || expression.is(FloatLiteralExprSyntax.self)
      || expression.is(BooleanLiteralExprSyntax.self) || expression.is(NilLiteralExprSyntax.self)
      || expression.is(DeclReferenceExprSyntax.self)
  }

  /// Whether a value made of others is plain: `nil` when it isn't one of the shapes a plain value
  /// can have.
  private static func composed(_ expression: ExprSyntax) -> Bool? {
    if let member = expression.as(MemberAccessExprSyntax.self) {
      return member.base.map(value) ?? true
    }
    if let tuple = expression.as(TupleExprSyntax.self) {
      return tuple.elements.allSatisfy { value($0.expression) }
    }
    if let prefix = expression.as(PrefixOperatorExprSyntax.self) {
      return value(prefix.expression)
    }
    if let ternary = expression.as(TernaryExprSyntax.self) {
      return value(ternary.condition) && value(ternary.thenExpression)
        && value(ternary.elseExpression)
    }
    if let infix = expression.as(InfixOperatorExprSyntax.self) {
      return isPlainOperator(infix.operator) && value(infix.leftOperand)
        && value(infix.rightOperand)
    }
    if let sequence = expression.as(SequenceExprSyntax.self) {
      return sequence.elements.allSatisfy { isPlainOperator($0) || value($0) }
    }
    return nil
  }

  /// An operator that stores nothing: not `=` or a compound assignment such as `+=`.
  private static func isPlainOperator(_ expression: ExprSyntax) -> Bool {
    guard let binary = expression.as(BinaryOperatorExprSyntax.self) else { return false }
    let text = binary.operator.text
    let comparisons: Set<String> = ["==", "!=", "<=", ">=", "===", "!=="]
    return !text.hasSuffix("=") || comparisons.contains(text)
  }
}
