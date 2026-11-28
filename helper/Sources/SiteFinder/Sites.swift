// The site finder: it parses a Swift file with SwiftParser, folds its operators by precedence with
// SwiftOperators, and lists every mutant the operators make, each with the arm the engine writes
// it in. ARCHITECTURE.md documents the JSON.

import SwiftIfConfig
import SwiftOperators
import SwiftParser
import SwiftSyntax

/// The sites in `bytes`, the contents of `file`, as `configuration` builds it. Never traps: a file
/// that can't be read as Swift is skipped with its reason.
public func sites(
  in bytes: [UInt8],
  file: String,
  configuration: Configuration = .host
) -> FileSites {
  if let skip = FileSkips.reason(path: file, bytes: bytes) {
    return FileSites(file: file, skipped: skip)
  }
  let parsed = Parser.parse(source: Source.decoded(bytes))
  if let skip = FileSkips.generatedByHeader(parsed) {
    return FileSites(file: file, skipped: skip)
  }
  var table = OperatorTable.standardOperators
  // The file's own operators; one declared elsewhere is unknown, and its expression unfolded.
  table.addSourceFile(parsed) { _ in }
  var unfolded: [Span] = []
  let folded = table.foldAll(parsed) { error in
    if let place = place(of: error) { unfolded.append(place) }
  }
  let source = Source(bytes: bytes)
  let collector = Collector(
    source: source,
    regions: folded.configuredRegions(in: configuration),
    unfolded: unfolded
  )
  SiteVisitor(collector: collector).walk(folded)
  return FileSites(
    file: file, sites: collector.ordered, inactive: collector.inactive,
    unparsed: collector.unparsed)
}

/// The sites in `text`: for tests and fixtures.
public func sites(in text: String, file: String) -> FileSites {
  sites(in: Array(text.utf8), file: file)
}

/// The bytes of the operator a folding error is about.
private func place(of error: OperatorError) -> Span? {
  let syntax: Syntax
  switch error {
  case .missingOperator(_, let referencedFrom), .missingGroup(_, let referencedFrom):
    syntax = referencedFrom
  case .incomparableOperators(let leftOperator, _, _, _):
    syntax = Syntax(leftOperator)
  case .groupAlreadyExists, .operatorAlreadyExists:
    return nil
  }
  return Span(
    start: syntax.positionAfterSkippingLeadingTrivia.utf8Offset,
    end: syntax.endPositionBeforeTrailingTrivia.utf8Offset
  )
}
