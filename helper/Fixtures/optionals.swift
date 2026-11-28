// optional/no-default and optional/always-default on `??`, and Swift's own: swift/try-nil and
// swift/chain-nil, which give `nil` through the runtime's `__mutastic.none`.
struct Profile {
  var nickname: String?
  var address: Address?

  func display(fallback: String) -> String {
    nickname ?? fallback
  }

  func city() -> String? {
    let city = address?.city
    return city
  }

  func load(_ text: String) -> Int? {
    let parsed = try? Int(parsing: text)
    return parsed
  }

  func isHome(_ other: Address?) -> Bool {
    if address?.city == nil { return false }
    return address?.city == other?.city
  }
}

struct Address {
  var city: String
}

extension Int {
  init(parsing text: String) throws {
    self = Int(text) ?? 0
  }
}
