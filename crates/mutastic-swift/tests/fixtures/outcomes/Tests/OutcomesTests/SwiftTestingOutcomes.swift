import Testing
@testable import Outcomes

@Suite struct Outcomes {
  @Test func passes() { #expect(twice(2) == 4) }
  @Test func fails() { #expect(twice(2) == 5) }
  @Test(.disabled("not yet")) func skipped() {}
  @Test(arguments: [1, 2, 3]) func parameterized(n: Int) { #expect(twice(n) != 4) }
}

@Suite struct Crashing {
  @Test func traps() {
    let values: [Int] = []
    _ = values[0]
  }
}
