// What a declaration proves of the names it reads, for the equivalence rules: which hold a whole
// number, of which type the source writes, and which can't change there. Only what the source
// says counts: a type that's inferred, a name bound twice, a property declared in an extension or
// another file, and nothing is proved.

import SwiftSyntax

struct Proof {
  let declaration: Syntax

  /// Whether `expression` is a whole number that can't change in the declaration.
  func wholeNumber(_ expression: ExprSyntax) -> Bool {
    guard let type = integerType(of: expression), Guarded.integers.contains(type) else {
      return false
    }
    return !readsSelf(expression) || selfCantChange
  }

  /// The type the source writes for `expression`: a name bound once, a stored property of the
  /// type the declaration is in, or one of a binding of a type this file declares.
  func integerType(of expression: ExprSyntax) -> String? {
    if let text = plainName(expression) {
      switch bindings(of: text) {
      case 1: return boundType(text)
      case 0: return storedType(text, in: enclosingType)
      default: return nil
      }
    }
    if let field = fieldOfSelf(expression) { return storedType(field, in: enclosingType) }
    guard let member = expression.as(MemberAccessExprSyntax.self),
      let owner = member.base.flatMap(plainName), bindings(of: owner) == 1,
      let typeName = boundType(owner)
    else { return nil }
    return storedType(member.declName.baseName.text, in: declaredType(named: typeName))
  }

  // MARK: Names

  /// `n`: a name alone, not a function's.
  private func plainName(_ expression: ExprSyntax) -> String? {
    guard let name = expression.as(DeclReferenceExprSyntax.self), name.argumentNames == nil,
      name.baseName.tokenKind != .keyword(.self)
    else { return nil }
    return name.baseName.text
  }

  /// `count` in `self.count`.
  private func fieldOfSelf(_ expression: ExprSyntax) -> String? {
    guard let member = expression.as(MemberAccessExprSyntax.self),
      member.base?.as(DeclReferenceExprSyntax.self)?.baseName.tokenKind == .keyword(.self)
    else { return nil }
    return member.declName.baseName.text
  }

  /// Whether `expression` reads a property of `self`: `self.count`, or `count` bound nowhere in
  /// the declaration.
  private func readsSelf(_ expression: ExprSyntax) -> Bool {
    fieldOfSelf(expression) != nil || plainName(expression).map { bindings(of: $0) == 0 } ?? false
  }

  // MARK: Bindings

  /// How many times the declaration binds `name`: its parameters, and every pattern, closure
  /// parameter and nested function's parameter in it.
  private func bindings(of name: String) -> Int {
    nodes(in: declaration).filter { boundName($0) == name }.count
  }

  /// The name `node` binds, when it binds one.
  private func boundName(_ node: Syntax) -> String? {
    if let parameter = node.as(FunctionParameterSyntax.self) {
      return (parameter.secondName ?? parameter.firstName).text
    }
    if let parameter = node.as(ClosureParameterSyntax.self) {
      return (parameter.secondName ?? parameter.firstName).text
    }
    return node.as(IdentifierPatternSyntax.self)?.identifier.text
      ?? node.as(ClosureShorthandParameterSyntax.self)?.name.text
  }

  /// The type written where `name` is bound once, as a parameter that isn't `inout` or a `let`
  /// without a wrapper.
  private func boundType(_ name: String) -> String? {
    nodes(in: declaration).lazy.filter { boundName($0) == name }
      .compactMap { parameterType($0, name) ?? bindingType($0, name) }.first
  }

  /// The type of the parameter `node`, when it's `name`'s and isn't `inout`.
  private func parameterType(_ node: Syntax, _ name: String) -> String? {
    guard let parameter = node.as(FunctionParameterSyntax.self), boundName(node) == name else {
      return nil
    }
    let type = parameter.type
    guard type.is(IdentifierTypeSyntax.self) || type.is(MemberTypeSyntax.self) else { return nil }
    return type.trimmedDescription
  }

  /// The type written for `name` in the binding `node`, a `let`.
  private func bindingType(_ node: Syntax, _ name: String) -> String? {
    guard let pattern = node.as(IdentifierPatternSyntax.self), pattern.identifier.text == name,
      let binding = pattern.parent?.as(PatternBindingSyntax.self),
      let declared = binding.parent?.parent?.as(VariableDeclSyntax.self),
      declared.attributes.isEmpty, binding.accessorBlock == nil,
      declared.bindingSpecifier.tokenKind == .keyword(.let)
    else { return nil }
    return binding.typeAnnotation?.type.trimmedDescription
  }

  // MARK: Types

  /// The type the declaration is a member of, when it's declared right in a struct, class, enum
  /// or actor: not an extension, nor inside another function.
  private var enclosingType: MemberBlockSyntax? {
    var current = declaration.parent
    while let node = current {
      if let type = node.asProtocol(DeclGroupSyntax.self), !node.is(ExtensionDeclSyntax.self) {
        return type.memberBlock
      }
      if hidesTheType(node) { return nil }
      current = node.parent
    }
    return nil
  }

  /// An extension, whose stored properties are elsewhere, or an outer function, whose locals can
  /// hide the type's names.
  private func hidesTheType(_ node: Syntax) -> Bool {
    let hiding: [SyntaxProtocol.Type] = [
      ExtensionDeclSyntax.self, FunctionDeclSyntax.self, InitializerDeclSyntax.self,
      AccessorDeclSyntax.self, ClosureExprSyntax.self,
    ]
    return hiding.contains { node.is($0) }
  }

  /// Whether `self` can't change in the declaration: it isn't an initializer, which gives the
  /// stored properties their values, or a `mutating` method, which can replace `self` whole.
  private var selfCantChange: Bool {
    if let function = declaration.as(FunctionDeclSyntax.self) {
      return !function.modifiers.contains { $0.name.tokenKind == .keyword(.mutating) }
    }
    return declaration.as(AccessorDeclSyntax.self)?.accessorSpecifier.tokenKind == .keyword(.get)
  }

  /// The members of the one type the file declares named `name`; `nil` when it declares none or
  /// more than one.
  private func declaredType(named name: String) -> MemberBlockSyntax? {
    let found = nodes(in: declaration.root).compactMap { node -> MemberBlockSyntax? in
      let named =
        node.as(StructDeclSyntax.self)?.name.text ?? node.as(ClassDeclSyntax.self)?.name.text
        ?? node.as(ActorDeclSyntax.self)?.name.text
      guard named == name else { return nil }
      return node.asProtocol(DeclGroupSyntax.self)?.memberBlock
    }
    return found.count == 1 ? found.first : nil
  }

  /// The type written for `name`, a stored `let` instance property of `members`.
  private func storedType(_ name: String, in members: MemberBlockSyntax?) -> String? {
    guard let variable = variable(name, in: members),
      variable.bindingSpecifier.tokenKind == .keyword(.let),
      let binding = variable.bindings.first(where: { binds($0, name) }),
      binding.accessorBlock == nil
    else { return nil }
    return binding.typeAnnotation?.type.trimmedDescription
  }

  /// The instance property `name` that `members` declare, if they do.
  private func variable(_ name: String, in members: MemberBlockSyntax?) -> VariableDeclSyntax? {
    members?.members.lazy.compactMap { $0.decl.as(VariableDeclSyntax.self) }
      .first { variable in
        let isStatic = variable.modifiers.contains { $0.name.tokenKind == .keyword(.static) }
        return !isStatic && variable.bindings.contains { binds($0, name) }
      }
  }

  private func binds(_ binding: PatternBindingSyntax, _ name: String) -> Bool {
    binding.pattern.as(IdentifierPatternSyntax.self)?.identifier.text == name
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
