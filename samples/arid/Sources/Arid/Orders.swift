/// Output: a line printed for whoever reads the console, and the arithmetic in it.
public struct Orders {
  public init() {}

  public func save(_ id: Int) -> Int {
    print("saved order \(id + 1)")
    return id
  }
}
