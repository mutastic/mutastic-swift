- **The Swift edition has its docs.** `docs/` has getting started, installing, running on a
  package or an Xcode project, how the tests are run, Xcode projects, a page for each operator
  family with the anchors a card's link opens, the commands reference, troubleshooting and the
  differences from the Java edition, written to move into the Swift section of docs.mutastic.io.
  Every block of output is a capture in `docs/output/`, which `cargo test --test docs` runs again
  and fails on while mutastic prints anything else.
