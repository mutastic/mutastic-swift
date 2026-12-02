import Foundation

/// Hands a parcel over: one that needs a signature waits for someone to come to the door.
public func handOver(signature: Bool) -> String {
  if signature {
    Thread.sleep(forTimeInterval: 6)
    return "signed for"
  }
  return "left in the porch"
}
