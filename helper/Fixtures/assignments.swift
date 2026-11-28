// mutastic/remove-assignment and mutastic/remove-field-write. Not a write that may be its
// variable's first value: a local declared without one, or a property an initializer sets.
struct Counter {
  var count: Int
  var history: [Int] = []

  init(start: Int) {
    count = start
    self.history = [start]
  }

  mutating func bump(by step: Int) {
    var next = count
    next = count + step
    count = next
    history[0] = next
    let label: String
    label = "bumped"
    print(label)
    next = .zero
  }
}
