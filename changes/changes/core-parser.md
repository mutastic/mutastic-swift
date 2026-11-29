- **The command line is read as every edition reads it.** The core's parser takes the line, the
  help, the variables that stand in for options, the directory and `mutastic.yaml`, so a mistyped
  command or option is named with the one meant and the line to run instead ("run has no option
  --thresold. There's one called --threshold."), `run --help` is written from the command's
  declaration, and a directory with no `Package.swift` is refused, naming it.
