import XCTest

@testable import Outcomes

// XCTest classes declared inside other types. On macOS XCTest selects each by its Objective-C
// runtime name, `_TtCC13OutcomesTests5Outer5Inner`, not by `OutcomesTests.Outer.Inner`, the name
// its listing gives: selected by that, none of them ran. Only on Apple's platforms: SwiftPM's test
// discovery on Linux names a nested class without the types around it, so the package doesn't
// build there.
#if canImport(ObjectiveC)
  final class Outer: XCTestCase {
    func testOuter() { XCTAssertEqual(twice(1), 2) }

    final class Inner: XCTestCase {
      func testInner() { XCTAssertEqual(twice(2), 4) }

      final class Deeper: XCTestCase {
        func testDeeper() { XCTAssertEqual(twice(3), 6) }
      }
    }
  }

  struct Holder {
    final class InStruct: XCTestCase {
      func testInStruct() { XCTAssertEqual(twice(4), 8) }
    }
  }

  enum Space {
    final class InEnum: XCTestCase {
      func testInEnum() { XCTAssertEqual(twice(5), 10) }
    }
  }

  extension Space {
    final class InExtension: XCTestCase {
      func testInExtension() { XCTAssertEqual(twice(6), 12) }
    }
  }

  final class Café: XCTestCase {
    final class Crème: XCTestCase {
      func testAccented() { XCTAssertEqual(twice(7), 14) }
    }
  }

  // Named for the Objective-C runtime: XCTest selects and prints each by that name alone.
  @objc(RenamedOuter) final class Renamed: XCTestCase {
    func testRenamed() { XCTAssertEqual(twice(8), 16) }

    @objc(RenamedInner) final class Inner: XCTestCase {
      func testRenamedInner() { XCTAssertEqual(twice(9), 18) }
    }
  }
#endif
