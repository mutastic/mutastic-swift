//! The switch the arms ask which mutant is live: one file, written into each module the build
//! mutates, beside its own sources.

/// The runtime's file name, in a module's source directory.
pub const FILE: &str = "__mutastic.swift";

/// The runtime for a build of `mutants` mutants, numbered from 1. `on` and `none` are
/// `@usableFromInline internal`, so an `@inlinable` body can call them (swift-log's are). The live
/// mutant is read once, from `MUTASTIC_ACTIVE`, with the C library's `getenv`: Foundation isn't
/// every module's to import.
///
/// With `MUTASTIC_RECORD` naming a file, as the core's coverage pass runs each test, `on` writes
/// `h N` there the first time mutant `N` is reached, and `seen` writes `s N name=value…` for each
/// call of function `N` a recorder is in, flushed at once, so a test that crashes has
/// said what it reached. Each number's flag is a byte of its own, set without a lock: two threads
/// that reach one site at once may both write its line, which the reader reads as one.
pub fn source(mutants: usize) -> String {
    format!("{HEADER}{}", gated(TEMPLATE)).replace("{COUNT}", &(mutants + 1).to_string())
}

/// The runtime with no mutants, for a test of the arms alone.
pub fn empty() -> String {
    format!("{HEADER}{}", gated(TEMPLATE_EMPTY))
}

/// Where Swift code mutastic writes marks an expression `unsafe`.
const UNSAFE: &str = "{unsafe}";

/// `marked` twice: for Swift 6.2 and later, each expression [`UNSAFE`] marks marked `unsafe`, so a
/// target with strict memory safety and warnings as errors builds it; and, for older Swift, which
/// has no `unsafe` and doesn't parse a branch for a later compiler, unmarked.
pub fn gated(marked: &str) -> String {
    format!(
        "// Swift 6.2's strict memory safety asks for each unsafe expression to say so.\n\
         #if compiler(>=6.2)\n{}#else\n{}#endif\n",
        marked.replace(UNSAFE, "unsafe "),
        marked.replace(UNSAFE, "")
    )
}

const HEADER: &str = r#"// Written by mutastic into its own copy of this module: your source has none of this.
#if canImport(Darwin)
  import Darwin
#elseif canImport(Glibc)
  import Glibc
#elseif canImport(Musl)
  import Musl
#elseif canImport(ucrt)
  import ucrt
#endif

"#;

const TEMPLATE_EMPTY: &str = r#"@usableFromInline
internal enum __mutastic {
  /// The live mutant's number, 0 for none, read once per process.
  static let active: Int = {
    guard let raw = {unsafe}getenv("MUTASTIC_ACTIVE") else { return 0 }
    return Int({unsafe}String(cString: raw)) ?? 0
  }()

  /// Whether mutant `n` is the live one.
  @usableFromInline
  internal static func on(_ n: Int) -> Bool { n == active }

  /// Records nothing: a build with no mutants has no coverage pass.
  @usableFromInline
  internal static func seen(_ n: Int, _ values: @autoclosure () -> [(String, String)]) {}

  /// `nil`, typed as `value` is, without working `value` out.
  @usableFromInline
  internal static func none<T>(_ value: @autoclosure () throws -> T?) rethrows -> T? { nil }
}
"#;

const TEMPLATE: &str = r#"@usableFromInline
internal enum __mutastic {
  /// The live mutant's number, 0 for none, read once per process.
  static let active: Int = {
    guard let raw = {unsafe}getenv("MUTASTIC_ACTIVE") else { return 0 }
    return Int({unsafe}String(cString: raw)) ?? 0
  }()

  /// How many numbers a flag is kept for: every mutant's, and 0.
  static let count = {COUNT}

  /// Where the sites a test reaches are written, when the coverage pass asks: `MUTASTIC_RECORD`.
  nonisolated(unsafe) static let record: UnsafeMutablePointer<FILE>? = {
    guard let path = {unsafe}getenv("MUTASTIC_RECORD") else { return nil }
    return {unsafe}fopen(path, "a")
  }()

  /// `count` zeros, kept for the life of the process.
  static func zeros<T: FixedWidthInteger>(_ count: Int) -> UnsafeMutablePointer<T> {
    let made = UnsafeMutablePointer<T>.allocate(capacity: count)
    {unsafe}made.initialize(repeating: 0, count: count)
    return {unsafe}made
  }

  /// Writes `text` to `file`, flushed at once, so a test that crashes has said what it reached.
  static func write(_ text: String, to file: UnsafeMutablePointer<FILE>) {
    {unsafe}fputs(text, file)
    {unsafe}fflush(file)
  }

  /// Whether each number has been written, a byte each.
  nonisolated(unsafe) static let reached: UnsafeMutablePointer<UInt8> = {unsafe}zeros(count)

  /// Whether mutant `n` is the live one; and, while the coverage pass records, `n` reached.
  @usableFromInline
  internal static func on(_ n: Int) -> Bool {
    if let file = {unsafe}record, n > 0, n < count, {unsafe}reached[n] == 0 {
      {unsafe}reached[n] = 1
      {unsafe}write("h \(n)\n", to: file)
    }
    return n == active
  }

  /// How many distinct calls are recorded, and how many calls on, the recording has cost a test
  /// enough time that the line `b` says so, as every edition's runtime does.
  static let kept = 4096
  static let busy = 100_000

  /// The hash of each call's line written, by its hash's slot: a call already written isn't again.
  nonisolated(unsafe) static let written: UnsafeMutablePointer<Int> = {unsafe}zeros(kept)
  /// How many calls of a recorder there have been, and how many lines they wrote.
  nonisolated(unsafe) static let calls: UnsafeMutablePointer<Int> = {unsafe}zeros(1)
  nonisolated(unsafe) static let lines: UnsafeMutablePointer<Int> = {unsafe}zeros(1)

  /// While the coverage pass records, function `n`'s whole-number arguments, by their names:
  /// `s 7 total=50`, once for each different call, up to `kept` lines. `values` is worked out only
  /// then, so a recorder costs a run that doesn't record one check. Counted without a lock, as
  /// `reached` is: two threads at once may write a line twice, which the reader reads as one.
  @usableFromInline
  internal static func seen(_ n: Int, _ values: @autoclosure () -> [(String, String)]) {
    guard let file = {unsafe}record else { return }
    {unsafe}calls.pointee += 1
    if {unsafe}calls.pointee == busy {
      {unsafe}write("b\n", to: file)
    }
    guard {unsafe}lines.pointee < kept else { return }
    var line = "s \(n)"
    for (name, value) in values() { line += " \(name)=\(value)" }
    let hash = line.hashValue | 1
    let slot = Int(UInt(bitPattern: hash) % UInt(kept))
    guard {unsafe}written[slot] != hash else { return }
    {unsafe}written[slot] = hash
    {unsafe}lines.pointee += 1
    {unsafe}write(line + "\n", to: file)
  }

  /// `nil`, typed as `value` is, without working `value` out.
  @usableFromInline
  internal static func none<T>(_ value: @autoclosure () throws -> T?) rethrows -> T? { nil }
}
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_runtime_keeps_a_flag_for_every_mutant() {
        let runtime = source(22);
        assert!(runtime.contains("static let count = 23"), "{runtime}");
        assert!(runtime.contains("MUTASTIC_RECORD"));
        assert!(!runtime.contains("{COUNT}"));
    }

    #[test]
    fn swift_6_2_reads_each_unsafe_expression_marked_and_older_swift_unmarked() {
        for runtime in [source(3), empty()] {
            let (newer, older) = runtime
                .split_once("#if compiler(>=6.2)\n")
                .and_then(|(_, branches)| branches.split_once("#else\n"))
                .unwrap_or_else(|| panic!("no branch for Swift 6.2: {runtime}"));
            assert!(
                newer.contains("guard let raw = unsafe getenv(\"MUTASTIC_ACTIVE\")"),
                "{newer}"
            );
            assert!(
                older.contains("guard let raw = getenv(\"MUTASTIC_ACTIVE\")"),
                "{older}"
            );
            assert!(!older.contains("unsafe "), "{older}");
            assert!(runtime.ends_with("#endif\n"), "{runtime}");
            assert!(!runtime.contains(UNSAFE), "{runtime}");
        }
    }
}
