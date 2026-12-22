- **A boundary the test before it already decides is skipped as `equivalent:`.** In
  `a > 0 || a > 2`, `a > 2` made `a >= 2` differs only when `a` is 2, where `a > 0` already holds,
  so no test could catch it. The same goes for an `&&` whose earlier test fails at the edge, and
  for an earlier condition of the same `if`, `guard` or `while`. Proved from the source, for a
  whole number that can't change compared with integer literals; the Java and Rust editions have it
  too. Scores can go up; no id changes.
