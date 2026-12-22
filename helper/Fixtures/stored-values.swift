// A stored property's value is worked out when the value is made, not when the module compiles,
// so it's mutated as a local's is, in an `if`: every operator that changes an expression, and the
// statements of a closure it holds. Not an enum case's raw value, an attribute's arguments, or a
// value marked `@const`, which the compiler works out.
import Foundation

struct Limits {
  var retries = 3 + 1
  let ceiling = 10 * 4 - 2
  let mask: UInt8 = 0x0f & 0x3c
  let negated = -Limits.base
  static let base = 7
  static let strict = true
  let open = Limits.base > 2 && Limits.base <= 9
  let either = Limits.base == 2 || Limits.base != 9
  let loud = "abc".hasPrefix("a")
  let biggest = max(Limits.base, 2)
  let head = [3, 1, 2].first
  let place = ["a", "b"].firstIndex(of: "b")
  let any = [1, 2].contains(where: { $0 > 1 })
  let doubled = [1, 2].filter { $0 > 0 }.map { $0 * 2 }
  let fallback = Int("4") ?? 0
  let parsed = try? Limits.parse("5")
  let length = Limits.name?.count
  static let name: String? = "limits"
  lazy var later = retries + 1
  @Clamped var clamped = 20 - 5
  let a = 1 + 1, b = 2 - 2
  let tally: () -> Int = {
    var total = 0
    total += Limits.base
    return total
  }
  @const let folded = 2 + 3
  @available(*, deprecated, message: "use retries")
  var old = 0

  static func parse(_ text: String) throws -> Int {
    guard let value = Int(text) else { throw LimitError.notANumber }
    return value
  }
}

enum LimitError: Error {
  case notANumber
}

enum Level: Int {
  case low = 1
  case high = 2
}

@propertyWrapper
struct Clamped {
  var wrappedValue: Int
}

final class Counter {
  var count = Limits.base + 1
  static var shared = Counter()
}
