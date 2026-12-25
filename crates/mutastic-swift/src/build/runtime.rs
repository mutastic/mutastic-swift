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
/// that reach one site at once may both write its line, which the reader reads as one. A line is
/// put together on the stack, and a call is known by a hash of its numbers, so recording one
/// allocates nothing once the process's first record has made the flags.
pub fn source(mutants: usize) -> String {
    format!("{HEADER}{}", gated(TEMPLATE)).replace("{COUNT}", &(mutants + 1).to_string())
}

/// The runtime with no mutants, for a test of the arms alone.
pub fn empty() -> String {
    format!("{HEADER}{}", gated(TEMPLATE_EMPTY))
}

/// Where Swift code mutastic writes marks an expression `unsafe`.
const UNSAFE: &str = "{unsafe}";

/// Where Swift code mutastic writes marks an expression `unsafe` that Swift 6.4 no longer takes for
/// one, and warns of when it's marked.
const UNSAFE_BEFORE_6_4: &str = "{unsafe<6.4}";

/// Where Swift code mutastic writes marks a type that holds unsafe pointers, but uses them safely,
/// `@safe`.
const SAFE: &str = "{safe}";

/// Where Swift code mutastic writes marks a type `nonisolated`: a target may put all it declares on
/// the main actor by default, from Swift 6.2, and the code that asks which mutant is live runs
/// anywhere.
const NONISOLATED: &str = "{nonisolated}";

/// `marked` three times: for Swift 6.4 and later, and for 6.2 and 6.3, each expression [`UNSAFE`]
/// marks marked `unsafe`, one [`UNSAFE_BEFORE_6_4`] marks only for 6.2 and 6.3, and each type
/// [`SAFE`] marks `@safe` and one [`NONISOLATED`] marks `nonisolated`, so a target with strict memory safety and warnings as errors builds it;
/// and, for older Swift, which has neither and doesn't parse a branch for a later compiler,
/// unmarked.
pub fn gated(marked: &str) -> String {
    let written = |before_6_4: &str, unsafe_: &str, safe: &str, nonisolated: &str| {
        marked
            .replace(UNSAFE_BEFORE_6_4, before_6_4)
            .replace(UNSAFE, unsafe_)
            .replace(SAFE, safe)
            .replace(NONISOLATED, nonisolated)
    };
    format!(
        "// Swift 6.2's strict memory safety asks for each unsafe expression to say so.\n\
         #if compiler(>=6.4)\n{}#elseif compiler(>=6.2)\n{}#else\n{}#endif\n",
        written("", "unsafe ", "@safe ", "nonisolated "),
        written("unsafe ", "unsafe ", "@safe ", "nonisolated "),
        written("", "", "", "")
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
{nonisolated}internal enum __mutastic {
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
  internal static func seen(
    _ n: Int, _ hash: @autoclosure () -> UInt64, _ values: (inout Line) -> Void
  ) {}

  /// Nothing, as nothing is recorded.
  @usableFromInline
  internal static func mix<T: BinaryInteger>(_ hash: UInt64, _ value: T) -> UInt64 { 0 }

  /// What a recorder writes its arguments to; here, nowhere.
  @usableFromInline
  {nonisolated}internal struct Line {
    @usableFromInline
    internal mutating func put<T: BinaryInteger>(_ name: StaticString, _ value: T) {}
  }

  /// `nil`, typed as `value` is, without working `value` out.
  @usableFromInline
  internal static func none<T>(_ value: @autoclosure () throws -> T?) rethrows -> T? { nil }
}
"#;

const TEMPLATE: &str = r#"@usableFromInline
{nonisolated}internal enum __mutastic {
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

  /// A line put together in a buffer on the stack, and written to its file as the buffer fills and
  /// at its end, so writing it allocates nothing.
  @usableFromInline
  {safe}{nonisolated}internal struct Line {
    let file: UnsafeMutablePointer<FILE>
    let bytes: UnsafeMutableBufferPointer<UInt8>
    var count = 0

    /// Adds ` name=value`, the value as its digits, as `String(describing:)` writes them.
    @usableFromInline
    internal mutating func put<T: BinaryInteger>(_ name: StaticString, _ value: T) {
      byte(32)
      name.withUTF8Buffer { utf8 in
        let units = utf8.count
        // `while`, not `for` over a range: on macOS a debug build's range allocates as it steps.
        var index = 0
        while index < units {
          byte({unsafe}utf8[index])
          index += 1
        }
      }
      byte(61)
      number(value)
    }

    /// Adds `value`'s digits, after a `-` when it's negative.
    mutating func number<T: BinaryInteger>(_ value: T) {
      if value < 0 { byte(45) }
      let magnitude = UInt64(truncatingIfNeeded: value.magnitude)
      var place: UInt64 = 1
      while magnitude / place >= 10 { place *= 10 }
      repeat {
        byte(48 + UInt8(magnitude / place % 10))
        place /= 10
      } while place > 0
    }

    mutating func byte(_ byte: UInt8) {
      let capacity = {unsafe}bytes.count
      if count == capacity { flush() }
      {unsafe}bytes[count] = byte
      count += 1
    }

    mutating func flush() {
      {unsafe}fwrite(bytes.baseAddress, 1, count, file)
      count = 0
    }
  }

  /// Writes the line `fill` puts together to `file`, flushed at once, so a test that crashes has
  /// said what it reached.
  static func write(to file: UnsafeMutablePointer<FILE>, _ fill: (inout Line) -> Void) {
    {unsafe<6.4}withUnsafeTemporaryAllocation(of: UInt8.self, capacity: 512) { bytes in
      var line = {unsafe}Line(file: file, bytes: bytes)
      fill(&line)
      line.byte(10)
      line.flush()
      {unsafe}fflush(file)
    }
  }

  /// Whether each number has been written, a byte each.
  nonisolated(unsafe) static let reached: UnsafeMutablePointer<UInt8> = {unsafe}zeros(count)

  /// Whether mutant `n` is the live one; and, while the coverage pass records, `n` reached.
  @usableFromInline
  internal static func on(_ n: Int) -> Bool {
    if let file = {unsafe}record, n > 0, n < count, {unsafe}reached[n] == 0 {
      {unsafe}reached[n] = 1
      {unsafe}write(to: file) { line in
        line.byte(104)
        line.byte(32)
        line.number(n)
      }
    }
    return n == active
  }

  /// How many distinct calls are recorded, and how many calls on, the recording has cost a test
  /// enough time that the line `b` says so, as every edition's runtime does.
  static let kept = 4096
  static let busy = 100_000

  /// The hash of each call whose line is written, 0 for none, in twice as many slots as lines are
  /// kept, so the table is never more than half full: a call already written is found by its
  /// numbers' hash, and isn't written again.
  static let slots = 2 * kept
  nonisolated(unsafe) static let written: UnsafeMutablePointer<UInt64> = {unsafe}zeros(slots)
  /// How many calls of a recorder there have been, and how many lines they wrote.
  nonisolated(unsafe) static let calls: UnsafeMutablePointer<Int> = {unsafe}zeros(1)
  nonisolated(unsafe) static let lines: UnsafeMutablePointer<Int> = {unsafe}zeros(1)

  /// The hash of a call of function `hash` with `value` among its arguments, mixed in turn:
  /// `mix(mix(7, total), items)`.
  @usableFromInline
  internal static func mix<T: BinaryInteger>(_ hash: UInt64, _ value: T) -> UInt64 {
    var mixed = (hash &* 0x9e37_79b9_7f4a_7c15) ^ UInt64(truncatingIfNeeded: value)
    mixed ^= mixed >> 29
    mixed = mixed &* 0xbf58_476d_1ce4_e5b9
    return mixed ^ (mixed >> 32)
  }

  /// Whether the call with `hash` is met for the first time, keeping it if so.
  static func first(_ hash: UInt64) -> Bool {
    let hash = max(hash, 1)
    var slot = Int(hash % UInt64(slots))
    // `while`, not `for` over a range, as `Line.put` steps.
    var tried = 0
    while tried < slots {
      if {unsafe}written[slot] == hash { return false }
      if {unsafe}written[slot] == 0 {
        {unsafe}written[slot] = hash
        return true
      }
      slot = (slot + 1) % slots
      tried += 1
    }
    return false
  }

  #if canImport(Darwin) || canImport(Glibc) || canImport(Musl)
    /// What `seen`'s counts and its table of calls written are kept under: Swift Testing runs a
    /// target's tests side by side in one process.
    nonisolated(unsafe) static let lock: UnsafeMutablePointer<pthread_mutex_t> = {
      let made = UnsafeMutablePointer<pthread_mutex_t>.allocate(capacity: 1)
      {unsafe}pthread_mutex_init(made, nil)
      return {unsafe}made
    }()

    /// `body`, while no other thread runs a `locked` body.
    static func locked(_ body: () -> Void) {
      {unsafe}pthread_mutex_lock(lock)
      defer { {unsafe}pthread_mutex_unlock(lock) }
      body()
    }
  #endif
  // Not `#else`: the runtime as a whole is split at its `#else`, the branch for older Swift.
  #if !(canImport(Darwin) || canImport(Glibc) || canImport(Musl))
    /// `body`, on a platform the Swift edition doesn't run tests on.
    static func locked(_ body: () -> Void) { body() }
  #endif

  /// While the coverage pass records, function `n`'s whole-number arguments, by their names:
  /// `s 7 total=50`, once for each different call, up to `kept` lines. `hash` is worked out only
  /// then, so a recorder costs a run that doesn't record one check, and `values` writes its line
  /// only for a call not seen before. Counted under `lock`, unlike `reached`: two threads at once
  /// could each miss the other's count, and one could skip a call whose slot the other had just
  /// taken, leaving out a value a test passed.
  @usableFromInline
  internal static func seen(
    _ n: Int, _ hash: @autoclosure () -> UInt64, _ values: (inout Line) -> Void
  ) {
    guard let file = {unsafe}record else { return }
    locked {
      {unsafe}calls.pointee += 1
      if {unsafe}calls.pointee == busy {
        {unsafe}write(to: file) { line in line.byte(98) }
      }
      guard {unsafe}lines.pointee < kept, first(hash()) else { return }
      {unsafe}lines.pointee += 1
      {unsafe}write(to: file) { line in
        line.byte(115)
        line.byte(32)
        line.number(n)
        values(&line)
      }
    }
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

    /// Swift Testing runs a target's tests side by side in one process: `seen`'s counts and its
    /// table of calls written are kept under a lock, or a count or a value a test passed is lost.
    #[test]
    fn the_recorder_counts_and_dedupes_under_a_lock() {
        let runtime = source(3);
        let seen = runtime
            .split_once("internal static func seen(")
            .map(|(_, rest)| rest)
            .and_then(|rest| rest.split_once("\n  }\n"))
            .map(|(body, _)| body)
            .unwrap_or_else(|| panic!("no seen: {runtime}"));
        let (before, under) = seen
            .split_once("locked {")
            .unwrap_or_else(|| panic!("seen takes no lock: {seen}"));
        assert!(!before.contains("calls.pointee"), "{seen}");
        assert!(under.contains("calls.pointee += 1"), "{seen}");
        assert!(under.contains("first(hash())"), "{seen}");
        assert!(under.contains("lines.pointee += 1"), "{seen}");
        assert!(runtime.contains("pthread_mutex_lock(lock)"), "{runtime}");
    }

    /// Swift 6.4 warns of `unsafe` before a call 6.2 asks for it on, so each has a branch.
    #[test]
    fn each_swift_reads_the_unsafe_expressions_it_asks_for() {
        for (runtime, allocates) in [(source(3), true), (empty(), false)] {
            let (newest, rest) = runtime
                .split_once("#if compiler(>=6.4)\n")
                .and_then(|(_, branches)| branches.split_once("#elseif compiler(>=6.2)\n"))
                .unwrap_or_else(|| panic!("no branches for Swift 6.4 and 6.2: {runtime}"));
            let (newer, older) = rest
                .split_once("#else\n")
                .unwrap_or_else(|| panic!("no branch for older Swift: {runtime}"));
            for marked in [newest, newer] {
                assert!(
                    marked.contains("guard let raw = unsafe getenv(\"MUTASTIC_ACTIVE\")"),
                    "{marked}"
                );
            }
            assert!(
                !newest.contains("unsafe withUnsafeTemporaryAllocation("),
                "{newest}"
            );
            assert_eq!(
                newer.contains("unsafe withUnsafeTemporaryAllocation("),
                allocates,
                "{newer}"
            );
            assert!(
                older.contains("guard let raw = getenv(\"MUTASTIC_ACTIVE\")"),
                "{older}"
            );
            assert!(!older.contains("unsafe "), "{older}");
            for (branch, marked) in [(newest, true), (newer, true), (older, false)] {
                assert_eq!(
                    branch.contains("nonisolated internal enum __mutastic"),
                    marked,
                    "{branch}"
                );
            }
            assert!(runtime.ends_with("#endif\n"), "{runtime}");
            assert!(!runtime.contains("{unsafe"), "{runtime}");
            assert!(!runtime.contains("{nonisolated"), "{runtime}");
        }
    }
}
