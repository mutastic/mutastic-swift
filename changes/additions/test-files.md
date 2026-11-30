- **The report shows each test where it's written.** mutation.json's `testFiles` keys a SwiftPM
  package's tests by the file that holds them, with the file's source and each test's line and
  column, as the other editions do, so the HTML report shows and links them. The site finder's new
  `--declarations` finds them; an Xcode project's tests are left as they were.
