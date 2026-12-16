import XCTest

@testable import Hosted

final class HandlingCase: XCTestCase {
  final class Inner: XCTestCase {
    func testAddsThree() {
      XCTAssertEqual(handling(items: 2), 5)
    }
  }
}
