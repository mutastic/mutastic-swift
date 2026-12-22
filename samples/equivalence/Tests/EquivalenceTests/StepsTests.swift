import Equivalence
import Testing

@Test func stepsGoBothWays() {
  #expect(direction(3) == 1)
  #expect(direction(-2) == -1)
  #expect(direction(0) == 0)
}

@Test func theHigherIsFound() {
  #expect(higher(4, 9) == 9)
  #expect(higher(9, 4) == 9)
}

@Test func aBasketWithItemsHasThem() {
  #expect(hasItems(count: 2))
  #expect(!hasItems(count: 0))
}

@Test func anOrderOverTheLimitIsSignedFor() {
  #expect(isSignedFor(101))
  #expect(!isSignedFor(100))
}
