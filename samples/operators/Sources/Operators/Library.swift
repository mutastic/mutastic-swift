/// Whether a line of a file is a comment.
public func isComment(_ line: String) -> Bool {
  line.hasPrefix("#")
}

/// A discount, at most `cap`.
public func cappedDiscount(_ discount: Int, cap: Int) -> Int {
  min(discount, cap)
}

/// The latest of the orders, in the order they came.
public func latest(_ orders: [Int]) -> Int? {
  orders.last
}

/// Where a file's extension starts.
public func extensionStart(_ name: String) -> String.Index? {
  name.lastIndex(of: ".")
}
