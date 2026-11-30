- **Twins run once.** Two mutants at one place that always do the same are twins, as in the other
  editions: a returned comparison made `true` or `false` by mutastic/return-value and by
  mutastic/remove-conditional. One runs, and the other is skipped as `twin: same as <id>`, so the
  place counts once in the score; `verify`, `explain` and `ignore` of a twin act on the one that
  runs. mutastic/return-value now offers a returned comparison's `true` and `false` too, so a run
  of it alone still has them.
