// Where each function in a file is declared, by the name a scope gives it: for the report, which
// shows each test where it's written. A test is a function, so a test's name in a run, with its
// module taken off, is one of these.

import SwiftParser
import SwiftSyntax

/// A function's name, `Suite.bigOrders()`, and where its name is written, both from 1.
public struct Declaration: Codable, Equatable, Sendable {
  public let name: String
  public let line: Int
  public let column: Int
}

/// A file's function declarations, in the order they're written.
public struct FileDeclarations: Codable, Equatable, Sendable {
  public let schema: Int
  public let file: String
  public let declarations: [Declaration]
  /// Set when the file couldn't be read.
  public let unreadable: Bool?

  init(file: String, declarations: [Declaration], unreadable: Bool? = nil) {
    self.schema = schemaVersion
    self.file = file
    self.declarations = declarations
    self.unreadable = unreadable
  }

  public static func unreadable(_ file: String) -> FileDeclarations {
    FileDeclarations(file: file, declarations: [], unreadable: true)
  }
}

/// Every function declared in `bytes`, `#if` branches and all: a test in a branch the build
/// leaves out never runs, so it's never looked for.
public func declarations(in bytes: [UInt8], file: String) -> FileDeclarations {
  let source = Source(bytes: bytes)
  let finder = DeclarationFinder(source: source)
  finder.walk(Parser.parse(source: Source.decoded(bytes)))
  return FileDeclarations(file: file, declarations: finder.found)
}

private final class DeclarationFinder: SyntaxVisitor {
  let source: Source
  var found: [Declaration] = []

  init(source: Source) {
    self.source = source
    super.init(viewMode: .sourceAccurate)
  }

  override func visit(_ node: FunctionDeclSyntax) -> SyntaxVisitorContinueKind {
    let place = source.place(node.name.positionAfterSkippingLeadingTrivia.utf8Offset)
    found.append(Declaration(name: Scopes.name(of: node), line: place.line, column: place.column))
    return .visitChildren
  }
}
