// What a declaration proves of the names it reads, for the equivalence rules: which hold a whole
// number, of which type the source writes, and which can't change there. Only what the source
// says counts: a type that's inferred, a name bound twice, a property declared in an extension or
// another file, and nothing is proved.

import SwiftSyntax

struct Proof {
  let declaration: Syntax
  /// Whether a `var`, an `inout` parameter or a stored `var` will do: nothing runs between the
  /// comparison and what it decides.
  var changeable = false

  /// Whether `expression` is a whole number, and unless `changeable` one that can't change, in
  /// the declaration.
  func wholeNumber(_ expression: ExprSyntax) -> Bool {
    guard let type = integerType(of: expression), Guarded.integers.contains(type) else {
      return false
    }
    return changeable || !readsSelf(expression) || selfCantChange
  }

  /// Whether storing the value it holds back into `expression` does nothing more: a local or a
  /// parameter bound once, or a stored property that no observer, wrapper or subclass can see
  /// written.
  func storesNothingMore(_ expression: ExprSyntax) -> Bool {
    if let text = plainName(expression) {
      switch bindings(of: text) {
      case 1: return boundType(text) != nil
      case 0: return storedType(text, in: enclosingType) != nil && unobserved(text)
      default: return false
      }
    }
    guard let field = fieldOfSelf(expression) else { return false }
    return storedType(field, in: enclosingType) != nil && unobserved(field)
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

  /// The type written where `name` is bound once, as a parameter or a binding without a wrapper:
  /// unless `changeable`, one that isn't `inout` or a `let`.
  private func boundType(_ name: String) -> String? {
    let candidates = nodes(in: declaration).filter {
      boundName($0) == name || $0.is(ForStmtSyntax.self)
    }
    return candidates.lazy.compactMap {
      parameterType($0, name) ?? loopType($0, name) ?? bindingType($0, name)
    }.first
  }

  /// The type of the parameter `node`, when it's `name`'s: `inout` taken off when `changeable`.
  private func parameterType(_ node: Syntax, _ name: String) -> String? {
    guard let parameter = node.as(FunctionParameterSyntax.self), boundName(node) == name else {
      return nil
    }
    var type = parameter.type
    if changeable, let attributed = type.as(AttributedTypeSyntax.self), isInout(attributed) {
      type = attributed.baseType
    }
    guard type.is(IdentifierTypeSyntax.self) || type.is(MemberTypeSyntax.self) else { return nil }
    return type.trimmedDescription
  }

  private func isInout(_ type: AttributedTypeSyntax) -> Bool {
    type.attributes.isEmpty && type.specifiers.trimmedDescription == "inout"
  }

  /// The type written for a `for` loop's `name`, when `changeable`.
  private func loopType(_ node: Syntax, _ name: String) -> String? {
    guard changeable, let loop = node.as(ForStmtSyntax.self),
      loop.pattern.as(IdentifierPatternSyntax.self)?.identifier.text == name
    else { return nil }
    return loop.typeAnnotation?.type.trimmedDescription
  }

  /// The type written for `name` in the binding `node`, a `let` unless `changeable`.
  private func bindingType(_ node: Syntax, _ name: String) -> String? {
    guard let pattern = node.as(IdentifierPatternSyntax.self), pattern.identifier.text == name,
      let binding = pattern.parent?.as(PatternBindingSyntax.self),
      let declared = binding.parent?.parent?.as(VariableDeclSyntax.self),
      declared.attributes.isEmpty, binding.accessorBlock == nil,
      changeable || declared.bindingSpecifier.tokenKind == .keyword(.let)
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

  /// The type written for `name`, a stored instance property of `members`: unless `changeable`,
  /// a `let`.
  private func storedType(_ name: String, in members: MemberBlockSyntax?) -> String? {
    guard let variable = variable(name, in: members),
      changeable || variable.bindingSpecifier.tokenKind == .keyword(.let),
      let binding = variable.bindings.first(where: { binds($0, name) }),
      binding.accessorBlock == nil
    else { return nil }
    return binding.typeAnnotation?.type.trimmedDescription
  }

  /// Whether a write to `name`, a stored property of the type the declaration is in, reaches
  /// nothing but the value: no wrapper (`@Published`), and a type no subclass can add an observer
  /// in, a struct, an enum or a `final` class, or a property that's `final` or private.
  private func unobserved(_ name: String) -> Bool {
    let members = enclosingType
    guard let variable = variable(name, in: members), variable.attributes.isEmpty,
      let owner = members?.parent
    else { return false }
    if owner.is(StructDeclSyntax.self) || owner.is(EnumDeclSyntax.self) { return true }
    let finalClass = owner.as(ClassDeclSyntax.self)?.modifiers.contains { isSealing($0) } ?? false
    return finalClass || variable.modifiers.contains { isSealing($0) }
  }

  /// `final`, `private` or `fileprivate`: what keeps a subclass from overriding a property.
  private func isSealing(_ modifier: DeclModifierSyntax) -> Bool {
    let sealing: [Keyword] = [.final, .private, .fileprivate]
    return sealing.contains { modifier.name.tokenKind == .keyword($0) }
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
