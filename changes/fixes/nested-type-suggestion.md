- **A method of a nested type gets a suggested test that builds.** Its call named the type alone,
  `Inner()`, which a test can't name, so the probe failed to build and every other suggestion in
  that test target was dropped with it. It now names the type in full, `Outer.Inner()`, an
  extension of one too.
