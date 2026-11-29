import XCTest
@testable import Outcomes

final class OutcomesXCTests: XCTestCase {
  func testPasses() { XCTAssertEqual(twice(2), 4) }
  func testFails() { XCTAssertEqual(1, 2) }
  func testSkipped() throws { throw XCTSkip("not yet") }
  func testCrashes() { fatalError("crashes on purpose") }
}
