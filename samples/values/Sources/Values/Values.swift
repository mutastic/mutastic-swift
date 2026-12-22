/// How many times a delivery is tried, before anything is set.
public let firstTries = 2 + 1

/// The heaviest parcel a bike takes, in kilos, as the depot sets it at start-up.
public let bikeLimit = firstTries * 10

/// A courier's rules: each stored value is worked out when a courier is made.
public struct Courier {
  public var tries = firstTries - 1
  public let express = true
  /// The hour the last round leaves: six, or the depot's closing time if that's earlier.
  public let lastRound = min(18, 20)

  public init() {}

  /// The fee for a parcel, `extra` for each try past the first, and 5 more if it's insured.
  public func fee(weight: Int, extra: Int = 4 * 2, insured: Bool = false) -> Int {
    let base = weight * 2
    return base + extra * tries + (insured ? 5 : 0)
  }
}
