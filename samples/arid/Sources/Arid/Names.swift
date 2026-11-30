/// Capacity: the room an array starts with, which changes nothing it holds.
public struct Names {
  public init() {}

  public func doubled(_ names: [String]) -> [String] {
    var out: [String] = []
    out.reserveCapacity(names.count * 2)
    for name in names {
      out.append(name)
      out.append(name)
    }
    return out
  }
}
