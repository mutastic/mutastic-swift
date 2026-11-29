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
/// `h N` there the first time mutant `N` is reached, flushed at once, so a test that crashes has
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
