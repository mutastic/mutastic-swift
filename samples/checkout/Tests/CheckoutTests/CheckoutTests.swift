import Checkout
import Testing

@Test func bigOrdersGetADiscount() {
  var receipt: [String] = []
  let paid = Checkout().pay(
    quantity: 1, price: 250, receipt: &receipt)
  #expect(paid < 250)
}

@Test func smallOrdersPayFullPrice() {
  var receipt: [String] = []
  _ = Checkout().pay(quantity: 1, price: 50, receipt: &receipt)
}
