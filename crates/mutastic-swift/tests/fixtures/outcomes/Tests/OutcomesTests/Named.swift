import Testing
@testable import Outcomes

@Suite struct Named {
  @Test("twice \u{202E}doubles") func doubles() { #expect(twice(2) == 4) }
}
