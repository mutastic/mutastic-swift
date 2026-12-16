- **A test in an XCTest class declared inside another type runs on macOS.** XCTest on macOS finds
  such a class only by its Objective-C runtime name, `_TtCC9ShopTests13SurchargeCase5Inner`, and
  mutastic selected it by its Swift name, `ShopTests.SurchargeCase.Inner`, so in a SwiftPM package
  its tests never ran and every mutant they reach read as one no test reaches. The same held for a
  class named with `@objc(…)`. The test now runs by its runtime name and is still shown by its
  Swift name. Xcode projects already ran it.
