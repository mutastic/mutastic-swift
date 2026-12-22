// What the finder prints: each file's sites, in the shape ARCHITECTURE.md documents for the
// engine ("The site finder's JSON"). Every offset is a byte in the file as it is on disk, counted
// from 0, so the engine can cut the file without decoding it.

/// The version of the JSON below. It changes when a field's meaning does, so an engine built
/// against one version refuses another rather than misreading it.
public let schemaVersion = 1

/// A range of bytes in the file: `start` is the first, `end` the one after the last.
public struct Span: Codable, Equatable, Hashable, Sendable {
  public let start: Int
  public let end: Int

  public init(start: Int, end: Int) {
    self.start = start
    self.end = end
  }

  func contains(_ other: Span) -> Bool {
    start <= other.start && other.end <= end
  }
}

/// How the engine writes a mutant's arm, the code its switch chooses between.
public enum Shape: String, Codable, Sendable {
  /// A whole statement: `if __mutastic.on(7) { S' } else { S }`.
  case statement
  /// A `let` or `var`'s value, a local's, a stored property's or a global's:
  /// `let x = if __mutastic.on(7) { E' } else { E }`.
  case initializer
  /// A condition of an `if`, `guard`, `while` or `repeat`, or a call's argument that is a `Bool`
  /// by its operator, which is always a `Bool`, or a default argument, which its parameter's type
  /// types: `(__mutastic.on(7) ? (C') : (C))`. The only place a ternary is written.
  case condition
  /// No arm: the replacement is written in place, and holds its own switch as `{n}`.
  case insert
}

/// The code a mutant's switch chooses between: the bytes the engine copies, once as written and
/// once with the mutant's change.
public struct Arm: Codable, Equatable, Sendable {
  public let shape: Shape
  public let start: Int
  public let end: Int

  public init(shape: Shape, span: Span) {
    self.shape = shape
    self.start = span.start
    self.end = span.end
  }

  var span: Span { Span(start: start, end: end) }
}

/// The declaration whose body holds a site: a function, an initializer, an accessor; or the value
/// outside a body it's in, a stored property's or a global's, or a default argument's. Its name is
/// stable across edits elsewhere in the file, for the mutant's id; its bytes let the settle loop
/// blame a compiler error outside every arm on the mutants of the declaration it's in.
public struct Scope: Codable, Equatable, Sendable {
  /// `function`, `initializer`, `deinitializer`, `subscript` or `accessor`; `variable` for a
  /// stored property's or a global's value, and `case` for an enum case's default argument.
  public let kind: String
  /// `Pricing.discount(total:)`, `Logger.handler.set`: the types it's in, and its own name.
  public let name: String
  public let start: Int
  public let end: Int
  /// The body is compiled into its callers (`@inlinable`, `@_transparent`,
  /// `@_alwaysEmitIntoClient`), so it can only reach declarations that are public or
  /// `@usableFromInline`: the switch's too.
  public let inlinable: Bool
}

/// One mutant: a change at one place, the arm it's written in, and the declaration it's in.
public struct Site: Codable, Equatable, Sendable {
  /// The operator's id: `mutastic/boundary`.
  public let operatorID: String
  /// Where the change is shown, both counted from 1: the caret's first character. The column
  /// counts characters (Unicode scalars), not bytes.
  public let line: Int
  public let column: Int
  /// The bytes the change replaces, and what was there and goes there instead.
  public let start: Int
  public let end: Int
  public let original: String
  public let replacement: String
  /// The bytes to put a caret under: the operator, for a change to one.
  public let caret: Span
  public let arm: Arm
  public let scope: Scope
  /// The innermost closure the site is in, when it's in one. Swift types a closure with the call
  /// it's passed to, so a mutant that doesn't compile inside one can fail on that call, outside
  /// every arm: the closure's bytes are where to look for it.
  public let closure: Span?
  /// What the change is about, when `original` doesn't say: the binding an `insert` stops.
  public let subject: String?
  /// Why the mutant is made but not run, in the contract's words: `arid: only writes output`.
  public let arid: String?
  /// Why the mutant is made but not run as it can't change what the code does, in the contract's
  /// words: `equivalent: differs only when a is b. That can't happen because …`.
  public let equivalent: String?

  enum CodingKeys: String, CodingKey {
    case operatorID = "operator"
    case line, column, start, end, original, replacement, caret, arm, scope, closure, subject
    case arid, equivalent
  }
}

/// Why a whole file has no sites.
public struct FileSkip: Codable, Equatable, Sendable {
  /// `apple-double`, `generated`, `not-utf8` or `unreadable`.
  public let code: String
  /// The reason, in a sentence, for a person.
  public let reason: String

  public init(code: String, reason: String) {
    self.code = code
    self.reason = reason
  }
}

/// What the finder says about one file.
public struct FileSites: Codable, Equatable, Sendable {
  public let schema: Int
  public let file: String
  public let sites: [Site]
  /// Set when the whole file was skipped, with no sites.
  public let skipped: FileSkip?
  /// Mutants not made because their code is in an `#if` branch this build doesn't compile.
  public let inactive: Int
  /// Mutants not made because the declaration they're in doesn't parse, or because an operator
  /// in their expression isn't known, so its precedence, and the expression's shape, isn't.
  public let unparsed: Int
  /// The signature of each function that holds a site, for a test that calls it.
  public let functions: [Signature]

  init(file: String, sites: [Site], inactive: Int, unparsed: Int, functions: [Signature] = []) {
    self.schema = schemaVersion
    self.file = file
    self.sites = sites
    self.skipped = nil
    self.inactive = inactive
    self.unparsed = unparsed
    self.functions = functions
  }

  /// A file that couldn't be read at all.
  public static func unreadable(_ file: String) -> FileSites {
    FileSites(file: file, skipped: FileSkip(code: "unreadable", reason: "it can't be read"))
  }

  init(file: String, skipped: FileSkip) {
    self.schema = schemaVersion
    self.file = file
    self.sites = []
    self.skipped = skipped
    self.inactive = 0
    self.unparsed = 0
    self.functions = []
  }
}
