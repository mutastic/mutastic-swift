import Testing
import Transfers

@Test func smallAmountsAreWithin() {
  #expect(withinLimit(100))
}

@Test func theLimitItselfIsWithin() {
  #expect(withinLimit(0x12E7177))
}

@Test func oneOverTheLimitIsNot() {
  #expect(!withinLimit(0x12E7177 + 1))
}
