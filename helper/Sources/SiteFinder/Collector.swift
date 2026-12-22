// Where the operators' finds become sites: each is placed in its declaration and its arm, checked
// against the build's `#if` branches and the parse, marked arid or not, and kept once.

import SwiftIfConfig
import SwiftSyntax

/// One change an operator wants to make, before it's placed.
struct Candidate {
  let operatorID: String
  /// The node the change is to: its declaration, arm and aridity are found from it.
  let node: Syntax
  /// The bytes replaced, and what replaces them.
  let edit: Span
  let replacement: String
  /// The bytes to underline; the edit's when `nil`.
  var caret: Span?
  /// The arm, when the operator decides it: an `insert`.
  var arm: Arm?
  var subject: String?
  /// The change relies on the expression's precedence, which an unknown operator leaves unsure.
  var folded = false
}

final class Collector {
  let source: Source
  private let regions: ConfiguredRegions
  /// Operators SwiftOperators couldn't place, by their bytes.
  private let unfolded: [Span]
  private(set) var sites: [Site] = []
  private(set) var inactive = 0
  private(set) var unparsed = 0
  private var made: Set<String> = []
  /// Changes another operator makes in the same words, so they're made once.
  private var suppressed: Set<String> = []

  /// The project's functions that only write output, whose calls are arid.
  private let output: OutputFunctions

  init(
    source: Source, regions: ConfiguredRegions, unfolded: [Span],
    output: OutputFunctions = .none
  ) {
    self.source = source
    self.regions = regions
    self.unfolded = unfolded
    self.output = output
  }

  /// The declaration `node` is in, if it's in a body.
  func enclosing(_ node: some SyntaxProtocol) -> Enclosing? {
    Scopes.enclosing(Syntax(node), source: source)
  }

  /// Keeps `operatorID`'s change of `edit` to `replacement` from being made.
  func suppress(_ operatorID: String, _ edit: Span, _ replacement: String) {
    suppressed.insert(key(operatorID, edit, replacement))
  }

  func add(_ candidate: Candidate) {
    guard let enclosing = enclosing(candidate.node) else { return }
    if regions.isActive(candidate.node) != .active {
      inactive += 1
      return
    }
    if enclosing.node.hasError || (candidate.folded && isUnfolded(candidate.node)) {
      unparsed += 1
      return
    }
    guard let arm = candidate.arm ?? Arms.arm(for: candidate.node, source: source) else { return }
    let identity = key(candidate.operatorID, candidate.edit, candidate.replacement)
    guard !suppressed.contains(identity), made.insert(identity).inserted else { return }
    let caret = candidate.caret ?? candidate.edit
    let place = source.place(caret.start)
    let arid = Arid.reason(for: candidate.node, output: output)
    sites.append(
      Site(
        operatorID: candidate.operatorID, line: place.line, column: place.column,
        start: candidate.edit.start, end: candidate.edit.end,
        original: source.text(candidate.edit), replacement: candidate.replacement,
        caret: caret, arm: arm, scope: enclosing.scope,
        closure: closure(around: candidate.node, below: enclosing.node),
        subject: candidate.subject,
        arid: arid,
        equivalent: arid == nil ? equivalence(of: candidate, in: enclosing.node) : nil
      )
    )
  }

  /// Why `candidate` can't change what the code does, by the first rule that proves it.
  private func equivalence(of candidate: Candidate, in declaration: Syntax) -> String? {
    Guarded.reason(for: candidate, in: declaration) ?? Edge.reason(for: candidate, in: declaration)
      ?? Decided.reason(for: candidate, in: declaration)
      ?? NeverNegative.reason(for: candidate, in: declaration)
  }

  /// Sites in the order they're read: by place, then by operator and replacement.
  var ordered: [Site] {
    sites.sorted {
      ($0.caret.start, $0.start, $0.end, $0.operatorID, $0.replacement)
        < ($1.caret.start, $1.start, $1.end, $1.operatorID, $1.replacement)
    }
  }

  /// The bytes of the innermost closure between `node` and its declaration.
  private func closure(around node: Syntax, below declaration: Syntax) -> Span? {
    var current = node.parent
    while let ancestor = current, ancestor.id != declaration.id {
      if ancestor.is(ClosureExprSyntax.self) { return source.span(ancestor) }
      current = ancestor.parent
    }
    return nil
  }

  /// Whether the operators around `node` include one SwiftOperators couldn't place.
  private func isUnfolded(_ node: Syntax) -> Bool {
    var root = node
    while let parent = root.parent, parent.is(InfixOperatorExprSyntax.self) { root = parent }
    let span = source.span(root)
    return unfolded.contains { span.contains($0) }
  }

  private func key(_ operatorID: String, _ edit: Span, _ replacement: String) -> String {
    "\(operatorID)\u{0}\(edit.start)\u{0}\(edit.end)\u{0}\(replacement)"
  }
}
