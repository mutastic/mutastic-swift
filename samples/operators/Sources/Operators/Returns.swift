/// A quantity that doesn't read as a number.
public struct BadQuantity: Error {}

/// The quantity in `text`, or a refusal.
public func quantity(_ text: String) throws -> Int {
  guard let value = Int(text) else {
    throw BadQuantity()
  }
  return value
}

/// The quantity, twice: one for the customer, one for the warehouse.
public func doubled(_ text: String) throws -> Int {
  let each = try quantity(text)
  return each * 2
}

/// The quantity, or nothing when it doesn't read.
public func maybeQuantity(_ text: String) -> Int? {
  let value = try? quantity(text)
  return value
}
