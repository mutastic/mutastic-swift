//! The switch the arms ask which mutant is live: one file, written into each module the build
//! mutates, beside its own sources.

/// The runtime's file name, in a module's source directory.
pub const FILE: &str = "__mutastic.swift";

/// The runtime. `on` and `none` are `@usableFromInline internal`, so an `@inlinable` body can call
/// them (swift-log's are). The live mutant is read once, from `MUTASTIC_ACTIVE`, with the C
/// library's `getenv`: Foundation isn't every module's to import.
pub const SOURCE: &str = r#"// Written by mutastic into its own copy of this module: your source has none of this.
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
