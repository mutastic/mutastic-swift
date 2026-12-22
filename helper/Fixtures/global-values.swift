// A global's value, and a `static` one, is worked out the first time it's read, not when the
// module compiles, so it's mutated as a local's is, in an `if`, `#if` branches and all.
let base = 4
let limit = base * 2 + 1
let flag = false
let within = base >= 2 && base < 8
let name = "limit".hasSuffix("t")
let fallback = Int("3") ?? base
nonisolated(unsafe) var counter = -base

#if DEBUG
  let debugLimit = base - 1
#else
  let releaseLimit = base + 1
#endif

func twice() -> Int {
  let local = limit * 2
  return local
}
