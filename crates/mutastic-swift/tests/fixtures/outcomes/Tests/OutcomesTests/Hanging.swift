import Foundation
import Testing
import XCTest

// Tests that never end, for the time limit: run only when selected, and killed.
@Suite struct Hanging {
  @Test func hangs() {
    while true { Thread.sleep(forTimeInterval: 1) }
  }
}

final class XCTestHanging: XCTestCase {
  func testHangs() {
    while true { Thread.sleep(forTimeInterval: 1) }
  }
}
