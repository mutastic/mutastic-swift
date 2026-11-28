// mutastic/remove-void-call and mutastic/remove-discarded-call: a call statement removed. Not a
// call to a function that never returns, an initializer's delegation, or a closure's only
// expression, which may be what it gives back. Nor the call ending a guard's `else`, or any block
// of a declaration that gives back a value: it compiles there only because it never returns, as
// `fail` doesn't, which may be declared in another file.
final class Cart {
  var items: [String] = []
  var saved = 0

  init(items: [String]) {
    self.items = items
    validate()
  }

  convenience init() {
    self.init(items: [])
  }

  func add(_ item: String) {
    items.append(item)
    items.sort()
    _ = save()
    items.forEach { item in remember(item) }
  }

  @discardableResult
  func save() -> Int {
    saved += 1
    return saved
  }

  func remember(_ item: String) {}

  func validate() {}

  func kind(_ code: Int) -> String {
    switch code {
    case 0: return "none"
    default: fatalError("unknown code")
    }
  }

  func name(_ code: Int) -> String {
    switch code {
    case 0: return "none"
    default: fail("unknown code \(code)")
    }
  }

  func check(_ code: Int) {
    guard code > 0 else { fail("negative") }
    validate()
  }

  func fail(_ message: String) -> Never { fatalError(message) }
}
