- **A check of a C call's result is arid.** `precondition(err == 0, …)` after `let err =
  pthread_mutex_init(…)` checks that the C library didn't fail, which no test can make it do, so
  its mutants, and the check's own removal, were misses no test could catch: most of swift-log's
  in `Locks.swift`. They're made and marked `arid: only checks a C call's result`, and left out of
  the score with the other arid mutants. A C call is told by its shape (a free function named in
  lower case with an underscore, or a few POSIX names), so a check of Swift's own values stays.
  `mutastic.yaml` names the rule `mutastic:c-results`, as the other editions do.
