// mutastic/remove-void-call and mutastic/remove-discarded-call: a call statement removed. Not a
// call to a function that never returns, an initializer's delegation, or a closure's only
// expression, which may be what it gives back.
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
}
