// The file as bytes, which every offset in the JSON counts, and the lines and columns a person
// reads.

import SwiftSyntax

struct Source {
  let bytes: [UInt8]
  /// The offset each line starts at, the first line's 0.
  private let lineStarts: [Int]

  init(bytes: [UInt8]) {
    self.bytes = bytes
    var starts = [0]
    for (offset, byte) in bytes.enumerated() where byte == UInt8(ascii: "\n") {
      starts.append(offset + 1)
    }
    self.lineStarts = starts
  }

  /// A node's bytes, without the whitespace and comments around it.
  func span(_ node: some SyntaxProtocol) -> Span {
    Span(
      start: node.positionAfterSkippingLeadingTrivia.utf8Offset,
      end: node.endPositionBeforeTrailingTrivia.utf8Offset
    )
  }

  /// The text of `span`, exactly as the file has it.
  func text(_ span: Span) -> String {
    Source.decoded(bytes[span.start..<span.end])
  }

  /// `bytes` as text, each byte that isn't UTF-8 replaced. A file is checked before it's parsed,
  /// so in one, none is.
  static func decoded(_ bytes: some Collection<UInt8>) -> String {
    // swiftlint:disable:next optional_data_string_conversion - replacing, never failing, is the point
    String(decoding: bytes, as: UTF8.self)
  }

  func text(_ node: some SyntaxProtocol) -> String {
    text(span(node))
  }

  /// The line and column of `offset`, both from 1; the column counts characters.
  func place(_ offset: Int) -> (line: Int, column: Int) {
    var low = 0
    var high = lineStarts.count - 1
    while low < high {
      let middle = (low + high + 1) / 2
      if lineStarts[middle] <= offset { low = middle } else { high = middle - 1 }
    }
    let before = Source.decoded(bytes[lineStarts[low]..<offset])
    return (low + 1, before.unicodeScalars.count + 1)
  }
}
