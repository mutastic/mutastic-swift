// What a test needs to call a function that holds a site: its parameters and what it gives back,
// and for a method, the type it's on and how that type is made. The engine records the whole
// numbers a test passes it, and writes a suggested test that calls it. ARCHITECTURE.md's "A
// function" documents the JSON.

import SwiftIfConfig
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
  /// Its name as code outside it writes it: `Outer.Inner` for a type nested in another, or in an
  /// extension of one.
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
  /// A test can't call it, even with `@testable import`: it's `private` or `fileprivate`, or a
  /// type or extension it's in is, or it's declared inside a function or a closure.
  public let isHidden: Bool
  /// The global actor it's on, as its own attribute or that of a type or extension it's in says:
  /// `MainActor`; `nonisolated` when it says that; none when neither does, and the target decides.
  public let isolation: String?
  /// It throws, or is `async`: a call needs `try` or `await`.
  public let effects: [String]
  public let owner: Owner?
  /// The byte after its body's `{`, where a recorder of its parameters goes.
  public let bodyOpen: Int
  /// Where its body's one expression starts, when the body returns it without a `return`:
  /// `{ total / 10 }`. A recorder goes there, with a `return`, so the expression stays the result.
  public let returnsAt: Int?
  /// Its parameters a card's fix may name as inputs, by the name the body uses: each that isn't
  /// `inout` and that the body neither assigns nor binds again (`Inputs`).
  public let inputs: [String]
}

enum Signatures {
  /// The signature of each function in `file` that starts at one of `starts`, in the order
  /// written. Overloads that differ only in a type have one name, so a name doesn't tell them apart.
  static func of(
    _ file: some SyntaxProtocol, starts: Set<Int>, source: Source, regions: ConfiguredRegions
  ) -> [Signature] {
    guard !starts.isEmpty else { return [] }
    let closed = ClosedTypes(viewMode: .sourceAccurate)
    closed.walk(file)
    let finder = FunctionFinder(
      starts: starts, source: source, closed: closed.names, regions: regions)
    finder.walk(file)
    return finder.found
  }

  /// Whether `modifiers` close a declaration to the file or less: `private`, `fileprivate`.
  static func closes(_ modifiers: DeclModifierListSyntax) -> Bool {
    modifiers.contains { ["private", "fileprivate"].contains($0.name.text) && $0.detail == nil }
  }

  static func parameters(_ list: FunctionParameterListSyntax) -> [Parameter] {
    list.map { parameter in
      let label = parameter.firstName.text
      return Parameter(
        label: label == "_" ? nil : label,
        name: (parameter.secondName ?? parameter.firstName).text,
        // A variadic `Int...` is an array in the body, not a number.
        type: parameter.type.trimmedDescription + (parameter.ellipsis?.text ?? ""),
        hasDefault: parameter.defaultValue != nil)
    }
  }
}

private final class FunctionFinder: SyntaxVisitor {
  let starts: Set<Int>
  let source: Source
  var found: [Signature] = []
  /// The types the file declares `private` or `fileprivate`, whose extensions a test can't reach.
  let closed: Set<String>
  /// Which `#if` branches the build compiles.
  let regions: ConfiguredRegions

  init(starts: Set<Int>, source: Source, closed: Set<String>, regions: ConfiguredRegions) {
    self.starts = starts
    self.source = source
    self.closed = closed
    self.regions = regions
    super.init(viewMode: .sourceAccurate)
  }

  override func visit(_ node: FunctionDeclSyntax) -> SyntaxVisitorContinueKind {
    guard starts.contains(source.span(node).start), let body = node.body else {
      return .visitChildren
    }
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
        name: Scopes.name(of: node),
        base: node.name.text,
        parameters: Signatures.parameters(node.signature.parameterClause.parameters),
        returns: returns,
        isStatic: modifiers.contains("static") || modifiers.contains("class"),
        isPublic: modifiers.contains("public") || modifiers.contains("open"),
        isHidden: hidden(Syntax(node)),
        isolation: isolation(of: node),
        effects: effects,
        owner: owner(of: Syntax(node)),
        bodyOpen: source.span(body.leftBrace).end,
        returnsAt: returns == nil ? nil : implicitlyReturned(body).map { source.span($0).start },
        inputs: Inputs.of(node)))
    return .visitChildren
  }

  /// What `function` says of the actor it runs on, or else the type or extension it's in says. A
  /// nested type isn't on the actor of the one around it.
  private func isolation(of function: FunctionDeclSyntax) -> String? {
    func said(_ modifiers: DeclModifierListSyntax, _ attributes: AttributeListSyntax) -> String? {
      if modifiers.contains(where: { $0.name.text == "nonisolated" }) { return "nonisolated" }
      return attributes.lazy.compactMap { $0.as(AttributeSyntax.self) }
        .map(\.attributeName.trimmedDescription).first { $0 == "MainActor" }
    }
    if let own = said(function.modifiers, function.attributes) { return own }
    var ancestor = function.parent
    while let around = ancestor {
      if let type = around.asProtocol(DeclGroupSyntax.self) {
        return said(type.modifiers, type.attributes)
      }
      ancestor = around.parent
    }
    return nil
  }

  /// Whether a test can't reach `node`, even with `@testable import`: it, or a type or extension
  /// it's in, is `private` or `fileprivate`, or extends such a type, or a function's body or a
  /// closure holds it.
  private func hidden(_ node: Syntax) -> Bool {
    if let function = node.as(FunctionDeclSyntax.self), Signatures.closes(function.modifiers) {
      return true
    }
    var ancestor = node.parent
    while let around = ancestor {
      if around.is(CodeBlockSyntax.self) || around.is(ClosureExprSyntax.self) { return true }
      if let type = around.asProtocol(DeclGroupSyntax.self), Signatures.closes(type.modifiers) {
        return true
      }
      let extended = around.as(ExtensionDeclSyntax.self)?.extendedType.trimmedDescription
      if let extended, closed.contains(extended) { return true }
      ancestor = around.parent
    }
    return false
  }

  /// The one expression `body` holds and returns without a `return`, if it's that: an `if` or a
  /// `switch` that is the body's value counts, as Swift returns it too. One whose branches
  /// `return` is statements, not a value: a `return` before it wouldn't build. An `#if` is read as
  /// the statements of the branch the build compiles, as Swift reads it.
  private func implicitlyReturned(_ body: CodeBlockSyntax) -> Syntax? {
    let built = built(body.statements)
    guard built.count == 1, let item = built.first,
      let expression = Self.expression(item), yields(expression)
    else { return nil }
    return Syntax(expression)
  }

  /// `statements` as the build compiles them: each `#if` gives those of its active branch.
  private func built(_ statements: CodeBlockItemListSyntax) -> [CodeBlockItemSyntax] {
    statements.flatMap { item -> [CodeBlockItemSyntax] in
      guard case .decl(let declaration) = item.item,
        let choice = declaration.as(IfConfigDeclSyntax.self)
      else { return [item] }
      guard case .statements(let active) = regions.activeClause(for: choice)?.elements else {
        return []
      }
      return built(active)
    }
  }

  /// The expression `item` is, written as a statement or not.
  private static func expression(_ item: CodeBlockItemSyntax) -> ExprSyntax? {
    switch item.item {
    case .expr(let expression): return expression
    case .stmt(let statement): return statement.as(ExpressionStmtSyntax.self)?.expression
    default: return nil
    }
  }

  /// Whether `expression` gives a value as Swift's `if` and `switch` expressions do: an `if` has
  /// an `else`, and each branch is one expression that gives a value too, or a `throw`. A
  /// `return`, `break` or `continue` in a branch makes it statements.
  private func yields(_ expression: ExprSyntax) -> Bool {
    if let choice = expression.as(IfExprSyntax.self) {
      guard branch(choice.body.statements), let otherwise = choice.elseBody else { return false }
      switch otherwise {
      case .ifExpr(let next): return yields(ExprSyntax(next))
      case .codeBlock(let block): return branch(block.statements)
      }
    }
    if let choice = expression.as(SwitchExprSyntax.self) {
      return choice.cases.allSatisfy { element in
        guard case .switchCase(let arm) = element else { return false }
        return branch(arm.statements)
      }
    }
    return true
  }

  /// Whether `statements`, a branch of an `if` or a `switch`, give it a value.
  private func branch(_ statements: CodeBlockItemListSyntax) -> Bool {
    let built = built(statements)
    guard built.count == 1, let item = built.first else { return false }
    if case .stmt(let statement) = item.item, statement.is(ThrowStmtSyntax.self) { return true }
    guard let expression = Self.expression(item) else { return false }
    return yields(expression)
  }

  /// The type `node` is declared in, directly: not one a closure or another function holds it in.
  private func owner(of node: Syntax) -> Owner? {
    guard let members = node.parent?.parent, members.is(MemberBlockItemListSyntax.self),
      let declaration = members.parent?.parent
    else { return nil }
    if let type = declaration.as(StructDeclSyntax.self) {
      return Owner(
        kind: "struct", name: qualified(type.name.text, declaration),
        initializers: initializers(type.memberBlock, memberwise: true))
    }
    if let type = declaration.as(ClassDeclSyntax.self) {
      return Owner(
        kind: "class", name: qualified(type.name.text, declaration),
        initializers: initializers(type.memberBlock))
    }
    if let type = declaration.as(EnumDeclSyntax.self) {
      return Owner(
        kind: "enum", name: qualified(type.name.text, declaration),
        initializers: initializers(type.memberBlock))
    }
    if let type = declaration.as(ActorDeclSyntax.self) {
      return Owner(
        kind: "actor", name: qualified(type.name.text, declaration),
        initializers: initializers(type.memberBlock))
    }
    if let type = declaration.as(ExtensionDeclSyntax.self) {
      return Owner(
        kind: "extension", name: type.extendedType.trimmedDescription,
        initializers: initializers(type.memberBlock))
    }
    return nil
  }

  /// `name`, of `declaration`, after the types and extensions it's in: `Outer.Inner`.
  private func qualified(_ name: String, _ declaration: Syntax) -> String {
    var names = [name]
    var ancestor = declaration.parent
    while let around = ancestor {
      let group = around.isProtocol(DeclGroupSyntax.self)
      if let type = around.as(ExtensionDeclSyntax.self) {
        names.insert(type.extendedType.trimmedDescription, at: 0)
      } else if group, let type = around.asProtocol(NamedDeclSyntax.self) {
        names.insert(type.name.text, at: 0)
      }
      ancestor = around.parent
    }
    return names.joined(separator: ".")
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

/// The names of the types a file declares `private` or `fileprivate`: an extension of one is as
/// closed as the type, though it says nothing itself.
private final class ClosedTypes: SyntaxVisitor {
  var names: Set<String> = []

  override func visit(_ node: StructDeclSyntax) -> SyntaxVisitorContinueKind {
    note(node.name.text, node.modifiers)
  }

  override func visit(_ node: ClassDeclSyntax) -> SyntaxVisitorContinueKind {
    note(node.name.text, node.modifiers)
  }

  override func visit(_ node: EnumDeclSyntax) -> SyntaxVisitorContinueKind {
    note(node.name.text, node.modifiers)
  }

  override func visit(_ node: ActorDeclSyntax) -> SyntaxVisitorContinueKind {
    note(node.name.text, node.modifiers)
  }

  private func note(_ name: String, _ mods: DeclModifierListSyntax) -> SyntaxVisitorContinueKind {
    if Signatures.closes(mods) { names.insert(name) }
    return .visitChildren
  }
}
