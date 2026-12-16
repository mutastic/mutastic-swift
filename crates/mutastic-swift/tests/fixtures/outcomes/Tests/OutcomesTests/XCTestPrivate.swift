import XCTest

@testable import Outcomes

// Private XCTest classes. Each is listed with the address of the context it's private to,
// `OutcomesTests.(unknown context at $10119b70c).Hidden`, which moves from run to run. On macOS
// XCTest selects each by a runtime name with this file's discriminator, which doesn't. On Linux
// SwiftPM's test discovery skips them, so they're never listed there.
private final class Hidden: XCTestCase {
  func testHidden() { XCTAssertEqual(twice(10), 20) }
}

fileprivate final class FileHidden: XCTestCase {
  func testFileHidden() { XCTAssertEqual(twice(11), 22) }
}

final class Keeper: XCTestCase {
  func testKeeper() { XCTAssertEqual(twice(12), 24) }

  private final class Kept: XCTestCase {
    func testKept() { XCTAssertEqual(twice(13), 26) }
  }
}

// One of two private classes by this name, the other in XCTestPrivateTwin.swift: which is which
// can't be told from the listing, so neither is run.
private final class Twin: XCTestCase {
  func testTwin() { XCTAssertEqual(twice(14), 28) }
}
