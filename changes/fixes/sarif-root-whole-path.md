- **SARIF's `%SRCROOT%` is the package's whole path.** A run from the package's directory, naming
  none, wrote `file:///./`, so a reader resolving results against it, as Jenkins' Warnings NG
  does, looked for `/./Sources/…` and couldn't show an issue's source. It's now the repository's
  root, or the package's where there's none, as an absolute `file:///…/` URI, as the other editions
  write it.
