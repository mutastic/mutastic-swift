- **A call of the project's own function that only writes output is arid.** `logSaved(id)`, whose
  body is only `print(…)` or a logger's call, was counted at every call site while the print inside
  it was skipped. Its removal is now made and marked `arid: only calls a function that only writes
  output`, and the code in its arguments `arid: only feeds a function that only writes output`,
  left out of the score with the other arid mutants, as in the other editions. A function qualifies
  only when it gives back nothing, can't throw, wait or be overridden, and every function by its
  name only writes output; the call's values must have no side effect. `mutastic.yaml` names the
  rule `mutastic:output`, which brings them back.
