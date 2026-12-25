public struct Parcel {
  public var weight: Int
  public init(weight: Int) { self.weight = weight }

  public func isHeavy(over limit: Int) -> Bool { weight > limit }
}

/// Off the main actor, so what asks which mutant is live must be too.
nonisolated public func half(_ weight: Int) -> Int? {
  guard weight % 2 == 0 else { return nil }
  return weight / 2
}

nonisolated public func total(_ weights: Int..., extra: Int) -> Int {
  weights.reduce(extra, +) - 1
}

nonisolated public func fee(_: Int, items: Int) -> Int { items * 3 }
