// A comparison inside code that runs only when its two sides differ: `a > b` in `if a != b { … }`.
// The sides can't be equal there, so a mutant of the comparison that differs from it only when
// they are (`>` to `>=`) is equivalent, and is skipped, as the Java and Rust editions skip it.
//
// The rule acts only on what the source proves. The guard is a `!=` on the same two sides that
// holds wherever the comparison runs: the `if` around it, the `else` of an `if a == b`, a `guard
// a != b` or an `if a == b` that leaves before it, an earlier condition of the same `if`, or the
// left of an `&&`. Each side is an integer literal, or a whole number read from a binding that
// can't change: a parameter that isn't `inout` or a `let` with its type written, bound once in
// the declaration; a `let` stored property of the type the declaration is in, outside a
// `mutating` method or an initializer; or a `let` stored property of such a binding, of a type
// this file declares. A type that's inferred or isn't an integer's, a `var`, a name bound twice,
// and the mutants run.

import SwiftSyntax

enum Guarded {
  /// The integer types, as a declaration writes them.
  static let integers: Set<String> = [
    "Int", "Int8", "Int16", "Int32", "Int64", "UInt", "UInt8", "UInt16", "UInt32", "UInt64",
    "Swift.Int", "Swift.UInt",
  ]

  /// Why `candidate`'s change of a comparison is equivalent there, in the contract's words, or
  /// `nil` when the source doesn't prove it.
  static func reason(for candidate: Candidate, in declaration: Syntax) -> String? {
    guard let compared = candidate.node.as(InfixOperatorExprSyntax.self),
      let before = operatorText(compared), Truth.ordered.contains(before),
      let after = Truth.of(candidate.replacement),
      [Truth.Side.less, .greater].allSatisfy({ Truth.holds(before, $0) == after($0) })
    else { return nil }
    let left = unparenthesized(compared.leftOperand)
    let right = unparenthesized(compared.rightOperand)
    let sides = (plain(left), plain(right))
    guard let guardWords = guardOf(compared, sides: sides, below: declaration) else { return nil }
    let proof = Proof(declaration: declaration)
    let literals = [left, right].filter(isIntegerLiteral).count
    let proved = [left, right].allSatisfy { isIntegerLiteral($0) || proof.wholeNumber($0) }
    guard literals < 2, proved else { return nil }
    return "equivalent: differs only when \(sides.0) is \(sides.1). That can't happen because "
      + "\(guardWords) rules it out."
  }

  // MARK: The guard

  /// What makes the sides differ wherever the comparison runs, in words: `the if a != b around
  /// it`. Looks out from the comparison to its declaration.
  private static func guardOf(
    _ compared: InfixOperatorExprSyntax, sides: (String, String), below declaration: Syntax
  ) -> String? {
    var child = Syntax(compared)
    var current = compared.parent
    while let parent = current, parent.id != declaration.id {
      if let found = guardAt(parent, child: child, sides: sides) { return found }
      child = parent
      current = parent.parent
    }
    return nil
  }

  /// The guard `parent` makes for `child`, its child, if any.
  private static func guardAt(_ parent: Syntax, child: Syntax, sides: (String, String)) -> String? {
    if let both = parent.as(InfixOperatorExprSyntax.self), both.rightOperand.id == child.id,
      let joined = operatorText(both), joined == "&&" || joined == "||"
    {
      guard let differ = implied(both.leftOperand, when: joined == "&&", sides: sides) else {
        return nil
      }
      return "the \(plain(differ)) before it"
    }
    if let conditions = parent.as(ConditionElementListSyntax.self) {
      for element in conditions {
        if element.id == child.id { break }
        if case .expression(let condition) = element.condition,
          let differ = implied(condition, when: true, sides: sides)
        {
          return "the \(plain(differ)) before it"
        }
      }
      return nil
    }
    if let branch = parent.as(IfExprSyntax.self) {
      if branch.body.id == child.id {
        return heldBy(branch.conditions, sides: sides).map {
          described(branch.conditions, $0, keyword: "if", place: "around")
        }
      }
      if let otherwise = branch.elseBody, otherwise.id == child.id,
        let only = single(branch.conditions),
        let differ = implied(only, when: false, sides: sides)
      {
        return "the if \(plain(differ)) around it"
      }
      return nil
    }
    if let statements = parent.as(CodeBlockItemListSyntax.self) {
      for item in statements {
        if item.id == child.id { break }
        if let found = leavingGuard(item, sides: sides) { return found }
      }
    }
    return nil
  }

  /// The guard a statement before the comparison makes, when it leaves unless the sides differ:
  /// `guard a != b else { return }`, `if a == b { return }`.
  private static func leavingGuard(_ item: CodeBlockItemSyntax, sides: (String, String))
    -> String?
  {
    if let guarded = item.item.as(GuardStmtSyntax.self) {
      return heldBy(guarded.conditions, sides: sides).map {
        described(guarded.conditions, $0, keyword: "guard", place: "before")
      }
    }
    let branch =
      item.item.as(ExpressionStmtSyntax.self)?.expression.as(IfExprSyntax.self)
      ?? item.item.as(IfExprSyntax.self)
    guard let branch, branch.elseBody == nil, leaves(branch.body),
      let only = single(branch.conditions), let differ = implied(only, when: false, sides: sides)
    else { return nil }
    return "the if \(plain(differ)) before it"
  }

  /// The condition among `conditions`, all of which hold, that makes the sides differ.
  private static func heldBy(_ conditions: ConditionElementListSyntax, sides: (String, String))
    -> ExprSyntax?
  {
    for element in conditions {
      if case .expression(let condition) = element.condition,
        let differ = implied(condition, when: true, sides: sides)
      {
        return differ
      }
    }
    return nil
  }

  /// `the if a != b around it`, or `the a != b in the if around it` when the `if` tests more.
  private static func described(
    _ conditions: ConditionElementListSyntax, _ differ: ExprSyntax, keyword: String,
    place: String
  ) -> String {
    if let only = single(conditions), plain(unparenthesized(only)) == plain(differ) {
      return "the \(keyword) \(plain(differ)) \(place) it"
    }
    return "the \(plain(differ)) in the \(keyword) \(place) it"
  }

  /// The one expression `conditions` tests, when it tests one.
  private static func single(_ conditions: ConditionElementListSyntax) -> ExprSyntax? {
    guard conditions.count == 1, case .expression(let condition) = conditions.first?.condition
    else { return nil }
    return condition
  }

  /// The `!=` (when `truth` is true) or `==` (when false) on the two sides that `condition`
  /// having that truth proves, through `&&`, `||` and `!`.
  private static func implied(_ condition: ExprSyntax, when truth: Bool, sides: (String, String))
    -> ExprSyntax?
  {
    let condition = unparenthesized(condition)
    if let not = condition.as(PrefixOperatorExprSyntax.self), not.operator.text == "!" {
      return implied(not.expression, when: !truth, sides: sides)
    }
    guard let infix = condition.as(InfixOperatorExprSyntax.self), let written = operatorText(infix)
    else { return nil }
    switch (written, truth) {
    case ("&&", true), ("||", false):
      return implied(infix.leftOperand, when: truth, sides: sides)
        ?? implied(infix.rightOperand, when: truth, sides: sides)
    case ("!=", true), ("==", false):
      let these = (
        plain(unparenthesized(infix.leftOperand)), plain(unparenthesized(infix.rightOperand))
      )
      let same = these == sides || (these.1, these.0) == sides
      return same ? condition : nil
    default:
      return nil
    }
  }

  /// Whether `block` always leaves before its end: its last statement returns, throws, breaks or
  /// continues.
  private static func leaves(_ block: CodeBlockSyntax) -> Bool {
    guard let last = block.statements.last?.item else { return false }
    return last.is(ReturnStmtSyntax.self) || last.is(ThrowStmtSyntax.self)
      || last.is(BreakStmtSyntax.self) || last.is(ContinueStmtSyntax.self)
  }

  // MARK: Words

  static func operatorText(_ node: InfixOperatorExprSyntax) -> String? {
    node.operator.as(BinaryOperatorExprSyntax.self)?.operator.text
  }

  static func unparenthesized(_ expression: ExprSyntax) -> ExprSyntax {
    if let tuple = expression.as(TupleExprSyntax.self), tuple.elements.count == 1,
      let only = tuple.elements.first, only.label == nil
    {
      return unparenthesized(only.expression)
    }
    return expression
  }

  /// The expression's text with its comments and runs of white space made one space.
  static func plain(_ expression: some SyntaxProtocol) -> String {
    expression.trimmedDescription.split(whereSeparator: \.isWhitespace).joined(separator: " ")
  }

  static func isIntegerLiteral(_ expression: ExprSyntax) -> Bool {
    if let negative = expression.as(PrefixOperatorExprSyntax.self), negative.operator.text == "-" {
      return negative.expression.is(IntegerLiteralExprSyntax.self)
    }
    return expression.is(IntegerLiteralExprSyntax.self)
  }
}

/// What a comparison gives when its left side is less than its right, or greater: the two cases a
/// guard that the sides differ leaves.
enum Truth {
  enum Side { case less, greater }

  static let ordered: Set<String> = ["<", "<=", ">", ">=", "==", "!="]

  static func holds(_ written: String, _ side: Side) -> Bool? {
    switch written {
    case "<", "<=": return side == .less
    case ">", ">=": return side == .greater
    case "!=": return true
    case "==": return false
    default: return nil
    }
  }

  /// What a mutant's replacement gives on each side: another comparison, or `true` or `false`.
  static func of(_ replacement: String) -> ((Side) -> Bool)? {
    switch replacement {
    case "true": return { _ in true }
    case "false": return { _ in false }
    default:
      guard ordered.contains(replacement) else { return nil }
      return { holds(replacement, $0) ?? false }
    }
  }
}

/// What a declaration proves of the names it reads: which hold a whole number that can't change.
struct Proof {
  let declaration: Syntax

  /// Whether `expression` is a whole number that can't change in the declaration.
  func wholeNumber(_ expression: ExprSyntax) -> Bool {
    if let name = expression.as(DeclReferenceExprSyntax.self), name.argumentNames == nil {
      let text = name.baseName.text
      switch bindings(of: text) {
      case 1: return boundOnceAsAnInteger(text)
      case 0: return storedLet(text, in: enclosingType) && selfCantChange
      default: return false
      }
    }
    guard let member = expression.as(MemberAccessExprSyntax.self), let base = member.base else {
      return false
    }
    let field = member.declName.baseName.text
    if base.is(DeclReferenceExprSyntax.self),
      base.as(DeclReferenceExprSyntax.self)?.baseName
        .tokenKind == .keyword(.self)
    {
      return storedLet(field, in: enclosingType) && selfCantChange
    }
    guard let owner = base.as(DeclReferenceExprSyntax.self), bindings(of: owner.baseName.text) == 1,
      let typeName = boundType(owner.baseName.text)
    else { return false }
    return storedLet(field, in: declaredType(named: typeName))
  }

  // MARK: Bindings

  /// How many times the declaration binds `name`: its parameters, and every pattern, closure
  /// parameter and nested function's parameter in it.
  private func bindings(of name: String) -> Int {
    var count = 0
    for node in nodes(in: declaration) {
      if let parameter = node.as(FunctionParameterSyntax.self),
        (parameter.secondName ?? parameter.firstName).text == name
      {
        count += 1
      } else if let pattern = node.as(IdentifierPatternSyntax.self), pattern.identifier.text == name
      {
        count += 1
      } else if let shorthand = node.as(ClosureShorthandParameterSyntax.self),
        shorthand.name.text == name
      {
        count += 1
      } else if let parameter = node.as(ClosureParameterSyntax.self),
        (parameter.secondName ?? parameter.firstName).text == name
      {
        count += 1
      }
    }
    return count
  }

  /// Whether `name`, bound once, is a parameter of an integer type that isn't `inout`, or a `let`
  /// with an integer type written.
  private func boundOnceAsAnInteger(_ name: String) -> Bool {
    boundType(name).map { Guarded.integers.contains($0) } ?? false
  }

  /// The type written where `name` is bound once, as a parameter that isn't `inout` or a `let`.
  private func boundType(_ name: String) -> String? {
    for node in nodes(in: declaration) {
      if let parameter = node.as(FunctionParameterSyntax.self),
        (parameter.secondName ?? parameter.firstName).text == name
      {
        return parameter.type.is(IdentifierTypeSyntax.self)
          || parameter.type.is(MemberTypeSyntax.self)
          ? parameter.type.trimmedDescription : nil
      }
      if let binding = node.as(PatternBindingSyntax.self),
        binding.pattern.as(IdentifierPatternSyntax.self)?.identifier.text == name,
        let declared = binding.parent?.parent?.as(VariableDeclSyntax.self),
        declared.bindingSpecifier.tokenKind == .keyword(.let),
        let type = binding.typeAnnotation?.type
      {
        return type.trimmedDescription
      }
    }
    return nil
  }

  // MARK: Types

  /// The type the declaration is a member of, when it's declared in a struct, class, enum or
  /// actor (not an extension, whose stored properties are elsewhere).
  private var enclosingType: MemberBlockSyntax? {
    var current = declaration.parent
    while let node = current {
      if let type = node.asProtocol(DeclGroupSyntax.self), !node.is(ExtensionDeclSyntax.self) {
        return type.memberBlock
      }
      if node.is(ExtensionDeclSyntax.self) { return nil }
      current = node.parent
    }
    return nil
  }

  /// Whether `self` can't change in the declaration: it isn't an initializer, which gives the
  /// stored properties their values, or a `mutating` method, which can replace `self` whole.
  private var selfCantChange: Bool {
    if declaration.is(InitializerDeclSyntax.self) { return false }
    if let function = declaration.as(FunctionDeclSyntax.self) {
      return !function.modifiers.contains { $0.name.tokenKind == .keyword(.mutating) }
    }
    return declaration.is(AccessorDeclSyntax.self)
      && declaration.as(AccessorDeclSyntax.self)?.accessorSpecifier.tokenKind == .keyword(.get)
  }

  /// The members of the one type the file declares named `name`; `nil` when it declares none or
  /// more than one.
  private func declaredType(named name: String) -> MemberBlockSyntax? {
    let root = declaration.root
    let found = nodes(in: root).compactMap { node -> MemberBlockSyntax? in
      guard let group = node.asProtocol(DeclGroupSyntax.self), !node.is(ExtensionDeclSyntax.self)
      else { return nil }
      let named =
        node.as(StructDeclSyntax.self)?.name.text ?? node.as(ClassDeclSyntax.self)?.name.text
        ?? node.as(ActorDeclSyntax.self)?.name.text
      return named == name ? group.memberBlock : nil
    }
    return found.count == 1 ? found.first : nil
  }

  /// Whether `members` declare `name` a stored `let` instance property with an integer type
  /// written.
  private func storedLet(_ name: String, in members: MemberBlockSyntax?) -> Bool {
    guard let members else { return false }
    for member in members.members {
      guard let variable = member.decl.as(VariableDeclSyntax.self),
        variable.bindingSpecifier.tokenKind == .keyword(.let),
        !variable.modifiers.contains(where: { $0.name.tokenKind == .keyword(.static) })
      else { continue }
      for binding in variable.bindings
      where binding.pattern.as(IdentifierPatternSyntax.self)?.identifier.text == name {
        guard binding.accessorBlock == nil, let type = binding.typeAnnotation?.type else {
          return false
        }
        return Guarded.integers.contains(type.trimmedDescription)
      }
    }
    return false
  }
}

/// `root` and every node under it, in the order they're written.
private func nodes(in root: Syntax) -> [Syntax] {
  var found: [Syntax] = []
  var pending = [root]
  while let node = pending.popLast() {
    found.append(node)
    pending.append(contentsOf: node.children(viewMode: .sourceAccurate).reversed())
  }
  return found
}
