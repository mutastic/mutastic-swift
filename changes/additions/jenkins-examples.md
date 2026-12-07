- **Running in CI shows Jenkins too.** Each of its examples has a Jenkins one beside GitHub Actions
  and GitLab CI: a declarative `Jenkinsfile` for a Multibranch Pipeline in Swift's image, which
  runs a pull request's changed lines and the whole package on other branches, keeps the build and
  the record in the workspace, splits a run into shares with `matrix` and `stash`, archives the
  reports and reads `mutation.sarif` with the Warnings NG plugin, against the target branch's build
  that `discoverGitReferenceBuild()` finds, so a pull request's new issues are its own
  (`docs/ci.md`, #178).
