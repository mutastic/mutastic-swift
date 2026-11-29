# Xcode runs

What `xcodebuild`, `xcrun xcresulttool`, `xcrun xccov` and `xcrun simctl` print, recorded from
real runs on a Mac, so the Xcode readers can be built and tested on Linux, where none of them run.
Recorded with Xcode 26.6 (17F113) on macOS 26.5, Apple silicon, on 29 Nov 2026.

Each folder has a README with the command behind every file. A `.txt` file starts with its command
as `# <command>`, then the command's stdout; a `.stderr.txt` beside it is the same command's
stderr, with the same first line. JSON and `.xctestrun` files are as the tools wrote them, with no
added line, so they parse; their commands are in the folder's README. No `.xcresult` bundle is kept:
only the JSON that `xcresulttool` and `xccov` print from it.

Paths are rewritten: the folder the runs were made in is `/Users/you/work`, and the home folder is
`/Users/you`. The Mac's device id is `00008112-0000000000000000`.

| Folder | What |
|---|---|
| `outcomes-xcode/` | Our own project, in `project/`: the SwiftPM `outcomes/` fixture's outcomes as an Xcode framework with one test bundle, both test libraries, crashes and A2 |
| `kingfisher/` | onevcat/Kingfisher at 4203444ccbf4: build-for-testing, enumeration, one class's run, coverage |
| `clean-architecture-swiftui/` | nalexn/clean-architecture-swiftui at 9eca97b8cfff, on the iPhone 17 simulator: A2, the simulators, the destinations |
| `listings/` | `xcodebuild -version`, and `xcodebuild -list -json` for Kingfisher, NetNewsWire and Alamofire |
| `rectangle/` | rxhanson/Rectangle at adbc8a056036: the build that fails under Xcode 26.6 (A5) |

Two things hold in every run here, so a reader can't miss them:

- **The verdict is on stderr.** `** TEST EXECUTE FAILED **`, `** TEST BUILD FAILED **` and the
  `Failing tests:` list go to stderr; `** TEST EXECUTE SUCCEEDED **` and `** TEST BUILD
  SUCCEEDED **` go to stdout. A failed `xcodebuild` exits 65.
- **`test-without-building` without `-derivedDataPath`** still makes a fresh
  `~/Library/Developer/Xcode/DerivedData/<Project>-<hash>/` for its logs, a new one each run. The
  runs after `outcomes-xcode/` pass `-derivedDataPath DD` to keep them in the work folder.
