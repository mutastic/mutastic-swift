import XCTest

@testable import Hosted

final class ShippingTests: XCTestCase {
  func testSmallOrdersPay() {
    XCTAssertEqual(shipping(total: 10), 5)
  }
}
