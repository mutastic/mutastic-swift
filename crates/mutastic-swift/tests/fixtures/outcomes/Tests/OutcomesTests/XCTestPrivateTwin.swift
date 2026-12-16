import XCTest

@testable import Outcomes

// The other private class named Twin, beside XCTestPrivate.swift's.
private final class Twin: XCTestCase {
  func testTwin() { XCTAssertEqual(twice(15), 30) }
}
