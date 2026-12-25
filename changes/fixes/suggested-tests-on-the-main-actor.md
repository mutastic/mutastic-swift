- **A function on the main actor gets a suggested test.** mutastic tries each function with a small
  probe before it suggests a test, and one probe that didn't compile, as a call to a `@MainActor`
  function didn't, left a whole target without suggestions. Such a function's suggested test is now
  `@MainActor @Test`, also where the target puts everything on the main actor, and a probe that
  doesn't compile costs only its own function's suggestions.
