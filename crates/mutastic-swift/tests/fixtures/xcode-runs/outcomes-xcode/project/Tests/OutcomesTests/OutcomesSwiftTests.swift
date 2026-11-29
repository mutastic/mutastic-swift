import Testing
@testable import Outcomes

@Suite struct OutcomesSwiftTests {
  @Test func passes() { #expect(twice(2) == 4) }
  @Test func fails() { #expect(1 == 2) }
  @Test(.disabled("not yet")) func skipped() {}
  @Test func crashes() { fatalError("crashes on purpose") }
  @Test func knownIssue() {
    withKnownIssue("twice is known to be wrong here") { #expect(twice(2) == 5) }
  }
}
