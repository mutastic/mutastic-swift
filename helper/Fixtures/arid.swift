// Arid: a call that only writes output, and a failed check's message, are made and marked with
// the reason the engine skips them. Its arguments are arid too.
import Logging
import os

struct Shipper {
  let logger = Logger(label: "shipper")
  static let log = os.Logger(subsystem: "shop", category: "ship")

  func ship(count: Int, weight: Int) {
    print("shipping \(count + 1)")
    debugPrint(count)
    NSLog("shipping %d", count)
    os_log("shipped %d", count * 2)
    logger.info("shipped \(count - 1)")
    Self.log.debug("done")
    assert(count > 0, "count \(count + 1) must be positive")
    precondition(weight < 100, "weight \(weight * 2) too heavy")
    send(count + 1)
  }

  func send(_ count: Int) {}
}
