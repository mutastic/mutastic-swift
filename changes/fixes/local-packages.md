- **A package that depends on one beside it runs.** `.package(path: "../Shared")` was looked for from
  mutastic's copy of the package, where there's no such directory, and the build failed. Manifests
  for Swift tools older than 5.6 still have the limit.
