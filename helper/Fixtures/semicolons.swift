// Statements on one line, joined by `;`: each arm is its statement, and the `;` stays after it.
struct Counter {
  var count = 0

  mutating func add(_ n: Int) -> Int { count += n; return count }

  mutating func twice(_ n: Int) { count += n; count *= 2; print(count) }
}
