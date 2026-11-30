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
    TEMPLATE.replace("{COUNT}", &(mutants + 1).to_string())
}

/// The runtime with no mutants, for a test of the arms alone.
pub const SOURCE: &str = TEMPLATE_EMPTY;

const TEMPLATE_EMPTY: &str = r#"// Written by mutastic into its own copy of this module: your source has none of this.
#if canImport(Darwin)
  import Darwin
#elseif canImport(Glibc)
  import Glibc
#elseif canImport(Musl)
  import Musl
#elseif canImport(ucrt)
  import ucrt
#endif

@usableFromInline
internal enum __mutastic {
  /// The live mutant's number, 0 for none, read once per process.
  static let active: Int = {
    guard let raw = getenv("MUTASTIC_ACTIVE") else { return 0 }
    return Int(String(cString: raw)) ?? 0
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

const TEMPLATE: &str = r#"// Written by mutastic into its own copy of this module: your source has none of this.
#if canImport(Darwin)
  import Darwin
#elseif canImport(Glibc)
  import Glibc
#elseif canImport(Musl)
  import Musl
#elseif canImport(ucrt)
  import ucrt
#endif

@usableFromInline
internal enum __mutastic {
  /// The live mutant's number, 0 for none, read once per process.
  static let active: Int = {
    guard let raw = getenv("MUTASTIC_ACTIVE") else { return 0 }
    return Int(String(cString: raw)) ?? 0
  }()

  /// How many numbers a flag is kept for: every mutant's, and 0.
  static let count = {COUNT}

  /// Where the sites a test reaches are written, when the coverage pass asks: `MUTASTIC_RECORD`.
  nonisolated(unsafe) static let record: UnsafeMutablePointer<FILE>? = {
    guard let path = getenv("MUTASTIC_RECORD") else { return nil }
    return fopen(path, "a")
  }()

  /// Whether each number has been written, a byte each.
  nonisolated(unsafe) static let reached: UnsafeMutablePointer<UInt8> = {
    let flags = UnsafeMutablePointer<UInt8>.allocate(capacity: count)
    flags.initialize(repeating: 0, count: count)
    return flags
  }()

  /// Whether mutant `n` is the live one; and, while the coverage pass records, `n` reached.
  @usableFromInline
  internal static func on(_ n: Int) -> Bool {
    if let file = record, n > 0, n < count, reached[n] == 0 {
      reached[n] = 1
      fputs("h \(n)\n", file)
      fflush(file)
    }
    return n == active
  }

  /// How many distinct calls are recorded, and how many calls on, the recording has cost a test
  /// enough time that the line `b` says so, as every edition's runtime does.
  static let kept = 4096
  static let busy = 100_000

  /// The hash of each call's line written, by its hash's slot: a call already written isn't again.
  nonisolated(unsafe) static let written: UnsafeMutablePointer<Int> = {
    let slots = UnsafeMutablePointer<Int>.allocate(capacity: kept)
    slots.initialize(repeating: 0, count: kept)
    return slots
  }()
  nonisolated(unsafe) static var calls = 0
  nonisolated(unsafe) static var lines = 0

  /// While the coverage pass records, function `n`'s whole-number arguments, by their names:
  /// `s 7 total=50`, once for each different call, up to `kept` lines. `values` is worked out only
  /// then, so a recorder costs a run that doesn't record one check. Counted without a lock, as
  /// `reached` is: two threads at once may write a line twice, which the reader reads as one.
  @usableFromInline
  internal static func seen(_ n: Int, _ values: @autoclosure () -> [(String, String)]) {
    guard let file = record else { return }
    calls += 1
    if calls == busy {
      fputs("b\n", file)
      fflush(file)
    }
    guard lines < kept else { return }
    var line = "s \(n)"
    for (name, value) in values() { line += " \(name)=\(value)" }
    let hash = line.hashValue | 1
    let slot = Int(UInt(bitPattern: hash) % UInt(kept))
    guard written[slot] != hash else { return }
    written[slot] = hash
    lines += 1
    fputs(line + "\n", file)
    fflush(file)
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
}
