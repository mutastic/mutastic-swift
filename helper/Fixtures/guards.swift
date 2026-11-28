// swift/remove-guard: a guard that binds nothing is removed. Its condition's "always true" is the
// same mutant, so it isn't made twice. A guard that binds, or checks `#available`, is never
// removed or put inside an `if`: what it gives holds for the code after it.
func ship(weight: Int, address: String?) -> String {
  guard weight > 0 else { return "nothing" }
  guard let address else { return "nowhere" }
  guard weight < 100, !address.isEmpty else { return "too heavy" }
  return address
}
