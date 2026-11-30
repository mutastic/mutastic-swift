// What a test needs to call a function that holds a site: its parameters and what it gives back,
// and for a method, the type it's on and how that type is made. The engine records the whole
// numbers a test passes it, and writes a suggested test that calls it. ARCHITECTURE.md's "A
// function" documents the JSON.

import SwiftSyntax

/// A parameter as a call writes it: its argument label (none for `_`), its name inside the body,
/// its type as written, and whether it has a default.
public struct Parameter: Codable, Equatable, Sendable {
  public let label: String?
  public let name: String
  public let type: String
  public let hasDefault: Bool
}

/// The type a method is on, and the ways a test can make one.
public struct Owner: Codable, Equatable, Sendable {
  /// `struct`, `class`, `enum`, `actor` or `extension`.
  public let kind: String
  public let name: String
  /// Each initializer the type declares in this file, by its parameters. For a struct that
  /// declares none, its memberwise initializer, from its stored properties.
  public let initializers: [[Parameter]]
}

/// A function that holds a site.
public struct Signature: Codable, Equatable, Sendable {
  /// The scope's name, as a site's `scope` gives it: `Pricing.discount(total:)`.
  public let name: String
  /// Its own name, as a call writes it: `discount`.
  public let base: String
  public let parameters: [Parameter]
  /// The type it gives back as written, or none for `Void`.
  public let returns: String?
  /// It's `static` or `class`: called on the type, not on a value of it.
  public let isStatic: Bool
  /// It's `public` or `open`: code outside its module can call it with any input.
  public let isPublic: Bool
  /// It throws, or is `async`: a call needs `try` or `await`.
  public let effects: [String]
  public let owner: Owner?
  /// The byte after its body's `{`, where a recorder of its parameters goes.
  public let bodyOpen: Int
  /// Where its body's one expression starts, when the body returns it without a `return`:
  /// `{ total / 10 }`. A recorder goes there, with a `return`, so the expression stays the result.
  public let returnsAt: Int?
}

enum Signatures {
  /// The signature of each function in `file` whose scope is one of `names`, in the order written.
  static func of(_ file: SourceFileSyntax, names: Set<String>, source: Source) -> [Signature] {
    guard !names.isEmpty else { return [] }
    let finder = FunctionFinder(names: names, source: source)
    finder.walk(file)
    return finder.found
  }

  static func parameters(_ list: FunctionParameterListSyntax) -> [Parameter] {
    list.map { parameter in
      let label = parameter.firstName.text
      return Parameter(
        label: label == "_" ? nil : label,
        name: (parameter.secondName ?? parameter.firstName).text,
        type: parameter.type.trimmedDescription,
        hasDefault: parameter.defaultValue != nil)
    }
  }
}

private final class FunctionFinder: SyntaxVisitor {
  let names: Set<String>
  let source: Source
  var found: [Signature] = []
  var seen: Set<String> = []

  init(names: Set<String>, source: Source) {
    self.names = names
    self.source = source
    super.init(viewMode: .sourceAccurate)
  }

  override func visit(_ node: FunctionDeclSyntax) -> SyntaxVisitorContinueKind {
    let name = Scopes.name(of: node)
    guard names.contains(name), !seen.contains(name), let body = node.body else {
      return .visitChildren
    }
    seen.insert(name)
    var returns = node.signature.returnClause?.type.trimmedDescription
    if let type = returns, ["Void", "()"].contains(type) { returns = nil }
    let modifiers = node.modifiers.map(\.name.text)
    let effects =
      node.signature.effectSpecifiers.map { specifiers in
        [specifiers.asyncSpecifier?.text, specifiers.throwsClause?.throwsSpecifier.text]
          .compactMap { $0 }
      } ?? []
    found.append(
      Signature(
        name: name,
        base: node.name.text,
        parameters: Signatures.parameters(node.signature.parameterClause.parameters),
        returns: returns,
        isStatic: modifiers.contains("static") || modifiers.contains("class"),
        isPublic: modifiers.contains("public") || modifiers.contains("open"),
        effects: effects,
        owner: owner(of: Syntax(node)),
        bodyOpen: source.span(body.leftBrace).end,
        returnsAt: returns == nil ? nil : implicitlyReturned(body).map { source.span($0).start }))
    return .visitChildren
  }

  /// The one expression `body` holds and returns without a `return`, if it's that: an `if` or a
  /// `switch` that is the body's value counts, as Swift returns it too.
  private func implicitlyReturned(_ body: CodeBlockSyntax) -> Syntax? {
    guard body.statements.count == 1, let item = body.statements.first else { return nil }
    switch item.item {
    case .expr(let expression): return Syntax(expression)
    case .stmt(let statement):
      guard let expression = statement.as(ExpressionStmtSyntax.self) else { return nil }
      return Syntax(expression)
    default: return nil
    }
  }

  /// The type `node` is declared in, directly: not one a closure or another function holds it in.
  private func owner(of node: Syntax) -> Owner? {
    guard let members = node.parent?.parent, members.is(MemberBlockItemListSyntax.self),
      let declaration = members.parent?.parent
    else { return nil }
    if let type = declaration.as(StructDeclSyntax.self) {
      return Owner(
        kind: "struct", name: type.name.text,
        initializers: initializers(type.memberBlock, memberwise: true))
    }
    if let type = declaration.as(ClassDeclSyntax.self) {
      return Owner(
        kind: "class", name: type.name.text, initializers: initializers(type.memberBlock))
    }
    if let type = declaration.as(EnumDeclSyntax.self) {
      return Owner(kind: "enum", name: type.name.text, initializers: initializers(type.memberBlock))
    }
    if let type = declaration.as(ActorDeclSyntax.self) {
      return Owner(
        kind: "actor", name: type.name.text, initializers: initializers(type.memberBlock))
    }
    if let type = declaration.as(ExtensionDeclSyntax.self) {
      return Owner(
        kind: "extension", name: type.extendedType.trimmedDescription,
        initializers: initializers(type.memberBlock))
    }
    return nil
  }

  /// The initializers `block` declares; a struct's memberwise one when it declares none.
  private func initializers(_ block: MemberBlockSyntax, memberwise: Bool = false) -> [[Parameter]] {
    let declared = block.members.compactMap { $0.decl.as(InitializerDeclSyntax.self) }
      .filter { $0.optionalMark == nil }
      .map { Signatures.parameters($0.signature.parameterClause.parameters) }
    if !declared.isEmpty || !memberwise { return declared }
    return [stored(block)]
  }

  /// A struct's stored properties, as its memberwise initializer takes them: a `let` with a value
  /// isn't one of its parameters, and a `var` with one has a default.
  private func stored(_ members: MemberBlockSyntax) -> [Parameter] {
    members.members.compactMap { $0.decl.as(VariableDeclSyntax.self) }
      .filter { variable in
        !variable.modifiers.contains { ["static", "class", "lazy"].contains($0.name.text) }
      }
      .flatMap { variable -> [Parameter] in
        let constant = variable.bindingSpecifier.text == "let"
        return variable.bindings.compactMap { binding in
          guard binding.accessorBlock == nil, let type = binding.typeAnnotation?.type,
            let name = binding.pattern.as(IdentifierPatternSyntax.self)?.identifier.text,
            !(constant && binding.initializer != nil)
          else { return nil }
          return Parameter(
            label: name, name: name, type: type.trimmedDescription,
            hasDefault: binding.initializer != nil)
        }
      }
  }
}
