import Testing
import Values

@Test func aDeliveryIsTriedThreeTimes() {
  #expect(firstTries == 3)
}

@Test func bikesTakeParcelsUpToThirtyKilos() {
  #expect(bikeLimit == 30)
}

@Test func aCourierRetriesTwiceAndRunsAnExpressLastRoundAtSix() {
  let courier = Courier()
  #expect(courier.tries == 2)
  #expect(courier.express)
  #expect(courier.lastRound == 18)
}

@Test func theFeeChargesEightForEachRetry() {
  #expect(Courier().fee(weight: 3) == 22)
}

@Test func anInsuredParcelCostsFiveMore() {
  #expect(Courier().fee(weight: 3, insured: true) == 27)
}

@Test func aParcelIsUninsuredUnlessSaidSo() {
  #expect(Courier().fee(weight: 3) == Courier().fee(weight: 3, insured: false))
}
