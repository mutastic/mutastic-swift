// The values outside a body that are mutated as a body is: a stored property's or a global's
// value, and a default argument. Swift works each out when it's read, the first time for a global
// or a `static`, each time for an instance's property or a call that leaves the argument out, never
// when the module compiles: so a switch there is turned at run time as in a body. A stored or
// global value is written as a local's is, `let x = if on(n) { E' } else { E }`; a default
// argument can't be an `if`, so it's written as a condition is, in a ternary, typed by its
// parameter's type.
//
// A value Swift must know when it compiles isn't one of these, and gets no sites: an enum case's
// raw value and an attribute's arguments, which aren't a binding's or a parameter's, and a binding
// marked `@const` or `@section`, which the compiler folds.

import SwiftSyntax

/// What a value outside a body belongs to.
enum ValueOwner {
  /// A stored property's or a global's value: `let limit = 2 + 3`.
  case stored(VariableDeclSyntax, PatternBindingSyntax)
  /// A function's, an initializer's or a subscript's default argument: `retries: Int = 3`.
  case argument(FunctionParameterSyntax, owner: Syntax)
  /// An enum case's associated value's default: `case retry(times: Int = 3)`.
  case caseArgument(EnumCaseParameterSyntax, owner: EnumCaseElementSyntax)
}

enum Values {
  /// What `clause` gives a value to, when it's a value outside a body a switch can stand in.
  static func owner(of clause: InitializerClauseSyntax) -> ValueOwner? {
    guard let holder = clause.parent else { return nil }
    if let binding = holder.as(PatternBindingSyntax.self) {
      guard let variable = binding.parent?.parent?.as(VariableDeclSyntax.self),
        isStored(variable), !isFolded(variable)
      else { return nil }
      return .stored(variable, binding)
    }
    if let parameter = holder.as(FunctionParameterSyntax.self) {
      return declaration(taking: parameter).map { .argument(parameter, owner: $0) }
    }
    if let parameter = holder.as(EnumCaseParameterSyntax.self) {
      return parameter.ancestor(EnumCaseElementSyntax.self).map {
        .caseArgument(parameter, owner: $0)
      }
    }
    return nil
  }

  /// Whether `variable` is a stored property or a global: a member of a type, or a declaration
  /// of the file's, maybe in `#if` branches, not a local in a body.
  static func isStored(_ variable: VariableDeclSyntax) -> Bool {
    var current = variable.parent
    while let node = current {
      if node.is(MemberBlockSyntax.self) || node.is(SourceFileSyntax.self) { return true }
      let between =
        node.is(MemberBlockItemSyntax.self) || node.is(MemberBlockItemListSyntax.self)
        || node.is(CodeBlockItemSyntax.self) || node.is(CodeBlockItemListSyntax.self)
        || node.is(IfConfigClauseSyntax.self) || node.is(IfConfigClauseListSyntax.self)
        || node.is(IfConfigDeclSyntax.self)
      guard between else { return false }
      current = node.parent
    }
    return false
  }

  /// The arm a value outside a body is written in, when `child` is the whole of one: a stored
  /// or global value's, as a local's is, or a default argument's, in a ternary.
  static func arm(child: Syntax, parent: Syntax) -> Shape? {
    guard let clause = parent.as(InitializerClauseSyntax.self), clause.value.id == child.id,
      let owner = owner(of: clause)
    else { return nil }
    if case .stored(let variable, _) = owner {
      // `async let` starts a task with its value, which an `if` can't be: top-level code's can.
      return variable.modifiers.contains { $0.name.tokenKind == .keyword(.async) }
        ? nil : .initializer
    }
    return .condition
  }

  /// The attributes and modifiers that make a binding's value one the compiler works out.
  private static let folding: Set<String> = ["const", "_const", "section", "_section"]

  private static func isFolded(_ variable: VariableDeclSyntax) -> Bool {
    let attributes = variable.attributes.contains { element in
      guard case .attribute(let attribute) = element else { return false }
      return folding.contains(attribute.attributeName.trimmedDescription)
    }
    return attributes || variable.modifiers.contains { folding.contains($0.name.text) }
  }

  /// The function, initializer or subscript whose parameter `parameter` is; not a macro's, whose
  /// arguments it reads as syntax.
  private static func declaration(taking parameter: FunctionParameterSyntax) -> Syntax? {
    guard let clause = parameter.parent?.parent?.as(FunctionParameterClauseSyntax.self),
      let owner = clause.parent
    else { return nil }
    if owner.is(SubscriptDeclSyntax.self) { return owner }
    guard let signature = owner.as(FunctionSignatureSyntax.self), let declaration = signature.parent
    else { return nil }
    let takes =
      declaration.is(FunctionDeclSyntax.self) || declaration.is(InitializerDeclSyntax.self)
    return takes ? declaration : nil
  }
}

extension SyntaxProtocol {
  /// The nearest node of `type` above this one.
  func ancestor<T: SyntaxProtocol>(_ type: T.Type) -> T? {
    var current = parent
    while let node = current {
      if let found = node.as(type) { return found }
      current = node.parent
    }
    return nil
  }
}
