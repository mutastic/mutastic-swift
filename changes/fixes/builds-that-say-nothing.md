- **A build that fails and prints nothing no longer ends the run at once.** mutastic builds once more,
  with `--verbose`, so SwiftPM says what stopped it. If that prints nothing either, it says how the
  build ended, such as `signal: 9 (SIGKILL)` when the system stopped it. It used to say only "the build
  failed without an error to blame:".
