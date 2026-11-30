- **A package's `mutastic.yaml` is read.** It was looked for above nothing and never found, so
  its rules, operators and build arguments went unused, and a mistyped key such as `rulez:` or an
  operator such as `strem` ran without a word. It's now read, applied and checked as the other
  editions read it, and a mistake in it is refused with its line.
