import XCTest
@testable import Outcomes

final class XCTestCrash: XCTestCase {
  func testTraps() {
    let values: [Int] = []
    _ = values[twice(0)]
  }
}
