- **A `private` function no longer costs its test target every suggested test.** The run wrote a
  probe for each function a suggested test could call, `private` and `fileprivate` ones too, and a
  probe of one fails to build; so the build dropped every probe of that test target, and no missed
  mutant there got a test to add. Only functions a test can reach with `@testable import` are
  probed now: not `private` or `fileprivate`, nor in a type or extension that is, nor inside
  another function.
