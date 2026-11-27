// A placeholder for the site finder: it parses a file, folds its operators by precedence, and
// lists each infix operator it finds. The engine's operators come later; this proves the parse,
// the fold and the JSON on every platform.

import SwiftOperators
import SwiftParser
import SwiftSyntax

/// One place in the source where an operator was found.
public struct Site: Codable, Equatable, Sendable {
  /// The operator as written: `>=`.
  public let text: String
  /// Where it is, both counted from 1.
  public let line: Int
  public let column: Int

  public init(text: String, line: Int, column: Int) {
    self.text = text
    self.line = line
    self.column = column
  }
}

/// What the finder says about one file.
public struct FileSites: Codable, Equatable, Sendable {
  public let file: String
  public let sites: [Site]
}

/// Finds the infix operators in `source`, after folding them by precedence: outermost first, as
/// the tree holds them.
public func sites(in source: String, file: String) -> FileSites {
  let tree = Parser.parse(source: source)
  let folded = OperatorTable.standardOperators.foldAll(tree) { _ in }
  let converter = SourceLocationConverter(fileName: file, tree: folded)
  let finder = OperatorFinder(converter: converter)
  finder.walk(folded)
  return FileSites(file: file, sites: finder.found)
}

/// Walks a folded tree and keeps each infix operator's text and place.
private final class OperatorFinder: SyntaxVisitor {
  private let converter: SourceLocationConverter
  private(set) var found: [Site] = []

  init(converter: SourceLocationConverter) {
    self.converter = converter
    super.init(viewMode: .sourceAccurate)
  }

  override func visit(_ node: InfixOperatorExprSyntax) -> SyntaxVisitorContinueKind {
    let place = node.operator.startLocation(converter: converter)
    found.append(
      Site(text: node.operator.trimmedDescription, line: place.line, column: place.column)
    )
    return .visitChildren
  }
}
