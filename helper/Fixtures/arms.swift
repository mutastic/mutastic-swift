// The arms: each mutant is written in a whole statement, a local's value or a condition. A
// declaration, a `defer` and an `async let` are never put inside an `if`, so their sites are
// written in the arm inside them or not at all. Accessors are bodies of their own: what's in a
// `_read`, `set` or `_modify` is mutated there, never the accessor block itself, which an `if`
// would turn into a getter (the swift-log "get-only property" errors).
public struct Logger {
  @usableFromInline
  final class Storage {
    @usableFromInline var handler: Int
    init(handler: Int) { self.handler = handler }
    @usableFromInline func copy() -> Storage { Storage(handler: handler) }
  }

  @usableFromInline var storage: Storage

  @inlinable
  public var handler: Int {
    _read { yield storage.handler }
    set {
      if !isKnownUniquelyReferenced(&storage) {
        storage = storage.copy()
      }
      storage.handler = newValue
    }
    _modify {
      if !isKnownUniquelyReferenced(&storage) {
        storage = storage.copy()
      }
      yield &storage.handler
    }
  }

  public var level: Int {
    get { handler + 1 }
    set { handler = newValue - 1 }
  }

  func work(values: [Int]) async -> Int {
    let doubled = values.map { $0 * 2 }
    var total = 0
    defer { total = total - 1 }
    func half(_ value: Int) -> Int { value / 2 }
    async let later = compute(values.count + 1)
    let kind = if total > 10 { "big" } else { "small" }
    for value in doubled where value > 1 {
      total += half(value)
    }
    return await later + total + kind.count
  }

  func compute(_ value: Int) async -> Int { value }
}
