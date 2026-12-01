import Suggestions
import Testing

@Test func longHiresPayDouble() {
  #expect(Rates(base: 10).fee(days: 10) == 20)
  #expect(Rates(base: 10).fee(days: 2) == 10)
}
