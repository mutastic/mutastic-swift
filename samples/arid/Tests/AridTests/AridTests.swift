import Testing

@testable import Arid

@Test func savingGivesBackTheId() {
  #expect(Orders().save(7) == 7)
}

@Test func totalAddsTheAmounts() {
  #expect(Totals().total([3, 4]) == 7)
}

@Test func doubledHasEachNameTwice() {
  #expect(Names().doubled(["a", "b"]) == ["a", "a", "b", "b"])
}

@Test func counterCountsUp() {
  let counter = Counter()
  #expect(counter.next() == 1)
  #expect(counter.next() == 2)
}
