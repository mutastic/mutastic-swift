- **A package that needs an argument to build gets it.** What follows `--` on the line goes to
  `swift build`, `mutastic run -- -Xswiftc -DPOSTGRES --traits Redis`, as do `MUTASTIC_BUILD_ARGS`
  and `mutastic.yaml`'s `build:` `args:` when nothing is typed, the first given used whole. An
  option that fights how mutastic builds, such as `-c release`, `--triple` or `--scratch-path`, is
  refused by name. The commands mutastic offers end in what was typed; a record of a run with other
  arguments is never compared with this one, and shares built with other defines or traits aren't
  put together.
