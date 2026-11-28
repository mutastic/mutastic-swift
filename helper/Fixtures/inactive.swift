// `#if` branches the build doesn't compile get no mutants; they're counted as inactive. The
// fixtures are found as Linux builds them, with DEBUG set.
func platformName() -> String {
  #if os(Linux)
    return "Linux" + suffix(1 + 1)
  #else
    return "other" + suffix(2 + 2)
  #endif
}

func suffix(_ count: Int) -> String {
  #if canImport(Darwin)
    let size = count * 2
  #elseif DEBUG
    let size = count * 3
  #else
    let size = count * 4
  #endif
  return String(size)
}
