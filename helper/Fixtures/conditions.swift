// mutastic/remove-conditional and mutastic/other-comparison on conditions that aren't comparisons,
// in each statement that has a condition; an optional binding never binds.
struct Door {
  var isOpen: Bool
  var isLocked: Bool

  func greeting(member: Bool) -> String {
    if member {
      return "welcome back"
    }
    return "welcome"
  }

  mutating func close() {
    while isOpen && !isLocked {
      isOpen = false
    }
    repeat {
      isLocked = true
    } while !isLocked
  }

  func name(of user: String?) -> String {
    if let user, !user.isEmpty {
      return user
    }
    guard let first = user?.first else { return "?" }
    return String(first)
  }
}
