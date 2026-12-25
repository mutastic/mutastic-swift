import Testing

@testable import Parcels

@MainActor @Test func aHeavyParcelIsOverTheLimit() {
  #expect(Parcel(weight: 5).isHeavy(over: 4))
  #expect(!Parcel(weight: 5).isHeavy(over: 9))
}

@Test func onlyAnEvenWeightHasAHalf() {
  #expect(half(4) == 2)
  #expect(half(3) == nil)
}

@Test func theTotalAddsEveryWeight() { #expect(total(1, 2, extra: 4) == 6) }

@Test func theFeeIsByTheItem() { #expect(fee(9, items: 4) == 12) }
