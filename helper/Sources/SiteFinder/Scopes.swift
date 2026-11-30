// The declaration a site is in. Only bodies are mutated: a function's, an initializer's, an
// accessor's, and the closures inside them. Never a stored property's value, a default argument,
// a type, or a macro's arguments, where no statement can hold a switch.

import SwiftSyntax

/// A site's declaration, with what the operators need to know about it.
struct Enclosing {
  let scope: Scope
  let node: Syntax
  /// The type its body gives back, when the declaration writes one: a function's `-> Int`, a
  /// getter's property type.
  let returnType: TypeSyntax?
  /// An initializer, where a write to a property may be its first, which can't be removed.
  let isInitializer: Bool
}

enum Scopes {
  /// The declaration whose body holds `node`, or `nil` when it isn't in one.
  static func enclosing(_ node: Syntax, source: Source) -> Enclosing? {
    var child = node
    while let parent = child.parent {
      if parent.is(MacroExpansionExprSyntax.self) || parent.is(MacroExpansionDeclSyntax.self) {
        return nil
      }
      if let body = bodyOwner(parent, child: child) {
        return make(body, source: source)
      }
      if parent.is(MemberBlockSyntax.self) || parent.is(SourceFileSyntax.self) {
        return nil
      }
      child = parent
    }
    return nil
  }

  /// What `parent` is, when `child` is its body.
  private static func bodyOwner(_ parent: Syntax, child: Syntax) -> Owner? {
    if let function = parent.as(FunctionDeclSyntax.self), function.body?.id == child.id {
      return .function(function)
    }
    if let initializer = parent.as(InitializerDeclSyntax.self), initializer.body?.id == child.id {
      return .initializer(initializer)
    }
    if let deinitializer = parent.as(DeinitializerDeclSyntax.self) {
      return deinitializer.body?.id == child.id ? .deinitializer(deinitializer) : nil
    }
    if let accessor = parent.as(AccessorDeclSyntax.self), accessor.body?.id == child.id {
      return .accessor(accessor)
    }
    if let block = parent.as(AccessorBlockSyntax.self), case .getter = block.accessors {
      return .getter(block)
    }
    return nil
  }

  private enum Owner {
    case function(FunctionDeclSyntax)
    case initializer(InitializerDeclSyntax)
    case deinitializer(DeinitializerDeclSyntax)
    case accessor(AccessorDeclSyntax)
    case getter(AccessorBlockSyntax)
  }

  private static func make(_ owner: Owner, source: Source) -> Enclosing {
    let node: Syntax
    let kind: String
    let own: String
    var returnType: TypeSyntax?
    var attributes: [AttributeListSyntax] = []
    switch owner {
    case .function(let function):
      (node, kind) = (Syntax(function), "function")
      own = function.name.text + labels(function.signature.parameterClause.parameters)
      returnType = function.signature.returnClause?.type
      attributes = [function.attributes]
    case .initializer(let initializer):
      (node, kind) = (Syntax(initializer), "initializer")
      own = "init" + labels(initializer.signature.parameterClause.parameters)
      attributes = [initializer.attributes]
    case .deinitializer(let deinitializer):
      (node, kind, own) = (Syntax(deinitializer), "deinitializer", "deinit")
      attributes = [deinitializer.attributes]
    case .accessor(let accessor):
      let storage = Storage(of: Syntax(accessor))
      (node, kind) = (Syntax(accessor), "accessor")
      own = storage.name + "." + accessor.accessorSpecifier.text
      let reads = ["get", "_read", "read"].contains(accessor.accessorSpecifier.text)
      returnType = reads ? storage.type : nil
      attributes = [accessor.attributes] + storage.attributes
    case .getter(let block):
      let storage = Storage(of: Syntax(block))
      (node, kind, own) = (Syntax(block), "accessor", storage.name + ".get")
      returnType = storage.type
      attributes = storage.attributes
    }
    // `-> Void` gives nothing back.
    if let type = returnType, ["Void", "()"].contains(type.trimmedDescription) { returnType = nil }
    let span = source.span(node)
    let scope = Scope(
      kind: kind, name: (outerNames(node) + [own]).joined(separator: "."),
      start: span.start, end: span.end, inlinable: attributes.contains(where: inlines)
    )
    let isInitializer = kind == "initializer"
    return Enclosing(
      scope: scope, node: node, returnType: returnType, isInitializer: isInitializer)
  }

  /// A function's name as a scope names it: the types it's in and its own name with its labels,
  /// `PricingTests.Suite.bigOrders()`, so a test's declaration is found by the name a run shows.
  static func name(of function: FunctionDeclSyntax) -> String {
    let own = function.name.text + labels(function.signature.parameterClause.parameters)
    return (outerNames(Syntax(function)) + [own]).joined(separator: ".")
  }

  /// `(total:)`, `(_:_:)`: the argument labels, as Swift names a function.
  private static func labels(_ parameters: FunctionParameterListSyntax) -> String {
    "(" + parameters.map { $0.firstName.text + ":" }.joined() + ")"
  }

  /// The types and declarations `node` is inside, outermost first.
  private static func outerNames(_ node: Syntax) -> [String] {
    var names: [String] = []
    var current = node.parent
    while let ancestor = current {
      if let name = declarationName(ancestor) { names.insert(name, at: 0) }
      current = ancestor.parent
    }
    return names
  }

  private static func declarationName(_ node: Syntax) -> String? {
    if let function = node.as(FunctionDeclSyntax.self) {
      return function.name.text + labels(function.signature.parameterClause.parameters)
    }
    if let named = node.asProtocol(NamedDeclSyntax.self), !node.is(MacroDeclSyntax.self) {
      return named.name.text
    }
    if let initializer = node.as(InitializerDeclSyntax.self) {
      return "init" + labels(initializer.signature.parameterClause.parameters)
    }
    if let extensionDecl = node.as(ExtensionDeclSyntax.self) {
      return extensionDecl.extendedType.trimmedDescription
    }
    return nil
  }

  /// The attributes that compile a body into its callers.
  private static let inliningAttributes: Set<String> = [
    "inlinable", "_transparent", "_alwaysEmitIntoClient", "backDeployed",
  ]

  private static func inlines(_ list: AttributeListSyntax) -> Bool {
    list.contains { element in
      guard case .attribute(let attribute) = element else { return false }
      return inliningAttributes.contains(attribute.attributeName.trimmedDescription)
    }
  }
}

/// The property or subscript an accessor belongs to.
private struct Storage {
  var name = "?"
  var type: TypeSyntax?
  var attributes: [AttributeListSyntax] = []

  init(of node: Syntax) {
    var current = node.parent
    while let ancestor = current {
      if let binding = ancestor.as(PatternBindingSyntax.self) {
        name = binding.pattern.trimmedDescription
        type = binding.typeAnnotation?.type
        if let variable = binding.parent?.parent?.as(VariableDeclSyntax.self) {
          attributes = [variable.attributes]
        }
        return
      }
      if let subscriptDecl = ancestor.as(SubscriptDeclSyntax.self) {
        let parameters = subscriptDecl.parameterClause.parameters
        name = "subscript(" + parameters.map { $0.firstName.text + ":" }.joined() + ")"
        type = subscriptDecl.returnClause.type
        attributes = [subscriptDecl.attributes]
        return
      }
      current = ancestor.parent
    }
  }
}
