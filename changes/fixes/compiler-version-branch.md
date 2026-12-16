- **Code under `#if compiler(>=…)` is mutated in the branch the project's Swift builds.** The site
  finder took every toolchain for Swift 6.3, so on Swift 6.2 a `#if compiler(>=6.3)` branch got
  mutants that no test could reach, and the `#else` branch that was built got none. It now decides
  by the version `swift --version` names.
