/// A receipt's text, with or without its prices.
public func receipt(items: [String], prices: Bool) -> String {
  items.joined(separator: prices ? ", priced " : ", ")
}

/// The receipt a customer is given: with its prices.
public func customerReceipt(items: [String]) -> String {
  receipt(items: items, prices: true)
}
