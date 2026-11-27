import Foundation
import Pricing
import Testing

/// A small order's total, from a file beside the tests, as test data often is.
func smallOrder() throws -> Int {
  let url = try #require(Bundle.module.url(forResource: "orders", withExtension: "txt"))
  let text = try String(contentsOf: url, encoding: .utf8)
  return try #require(Int(text.trimmingCharacters(in: .whitespacesAndNewlines)))
}

@Test func smallOrdersPayFullPrice() throws {
  #expect(Pricing().discount(total: try smallOrder()) == 0)
}

// Only far from the edge: `>=` turning into `>` goes unnoticed.
@Test func bigOrdersGetTenPercentOff() {
  #expect(Pricing().discount(total: 250) == 25)
}

// Through the test seam, and right at the edge.
@Test func shippingIsFreeFromTheThreshold() {
  let pricing = Pricing(freeShippingFrom: 40)
  #expect(pricing.shipping(total: 40) == 0)
  #expect(pricing.shipping(total: 39) == 5)
}
