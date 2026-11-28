import XCTest
@testable import Outcomes

final class XCTestOutcomes: XCTestCase {
  func testPasses() { XCTAssertEqual(twice(2), 4) }
  func testFails() { XCTAssertEqual(twice(2), 5) }
  func testSkipped() throws { throw XCTSkip("not yet") }
}
