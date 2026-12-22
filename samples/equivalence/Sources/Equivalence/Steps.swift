/// Which way a step moves: -1 back, 0 not at all, 1 forward.
public func direction(_ step: Int) -> Int {
  guard step != 0 else { return 0 }
  return step > 0 ? 1 : -1
}

/// The higher of two scores.
public func higher(_ first: Int, _ second: Int) -> Int {
  first > second ? first : second
}

/// Whether a basket of `count` items has any.
public func hasItems(count: UInt) -> Bool {
  count > 0
}

/// Whether an order of `total` is signed for: over 100 now, over 250 before that.
public func isSignedFor(_ total: Int) -> Bool {
  total > 100 || total > 250
}
