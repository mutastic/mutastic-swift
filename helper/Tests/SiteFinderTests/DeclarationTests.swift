// Each function's declaration, by the name a site's scope gives it: the report finds a test's
// file and line by the name a run shows it, with its module taken off.

import SiteFinder
import Testing

private func found(_ text: String) -> [String: [Int]] {
  var byName: [String: [Int]] = [:]
  for declaration in declarations(in: Array(text.utf8), file: "F.swift").declarations {
    byName[declaration.name] = [declaration.line, declaration.column]
  }
  return byName
}

@Test func aTopLevelTestIsItsNameWithItsLabels() {
  let text = """
    import Testing

    @Test func smallOrders() {}
    @Test(arguments: [1, 2]) func each(total: Int) {}
    """
  #expect(found(text) == ["smallOrders()": [3, 12], "each(total:)": [4, 31]])
}

@Test func aSuitesTestsAreNamedInsideItsTypes() {
  let text = """
    struct Pricing {
      @Test func bigOrders() {}
      struct Shipping {
        @Test func free() {}
      }
    }
    extension Pricing {
      @Test func more() {}
    }
    final class PricingTests: XCTestCase {
      func testSmall() {}
    }
    """
  #expect(
    found(text) == [
      "Pricing.bigOrders()": [2, 14],
      "Pricing.Shipping.free()": [4, 16],
      "Pricing.more()": [8, 14],
      "PricingTests.testSmall()": [11, 8],
    ])
}

@Test func aFunctionInAnotherIsNamedInsideIt() {
  #expect(
    found("func outer() {\n  func inner() {}\n}\n") == [
      "outer()": [1, 6], "outer().inner()": [2, 8],
    ])
}
