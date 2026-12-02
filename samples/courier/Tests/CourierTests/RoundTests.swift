import Courier
import Foundation
import Testing

@Test func aRound() {
  // The van takes a while to get round.
  Thread.sleep(forTimeInterval: 1.5)
  #expect(postage(grams: 500, fragile: false) == 3)
  #expect(postage(grams: 2000, fragile: true) == 7)
  #expect(handOver(signature: false) == "left in the porch")
}
