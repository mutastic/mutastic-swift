# listings

Each run in a shallow checkout of its project at its corpus pin.

| File | Command | In | Exit | Seconds |
|---|---|---|---|---|
| `xcodebuild-version.txt` | `xcodebuild -version` | | 0 | 1 |
| `kingfisher-list.json` | `xcodebuild -list -json -workspace Kingfisher.xcworkspace` | onevcat/Kingfisher at 4203444ccbf4 | 0 | 1 |
| `netnewswire-list.json` | `xcodebuild -list -json -project NetNewsWire.xcodeproj` | Ranchero-Software/NetNewsWire at 2c50ffcc3cd3 | 0 | 15 |
| `alamofire-list.json` | `xcodebuild -list -json -workspace Alamofire.xcworkspace` | Alamofire/Alamofire at dea4bab91767 | 0 | under 1 |

None came near the 10-minute limit (A9). A workspace's listing has `workspace.schemes` only; a
project's has `project.configurations`, `schemes` and `targets`. NetNewsWire's lists 27 schemes,
most of them its local packages', against 8 targets. Kingfisher's lists the Demo project's schemes
too, as the workspace holds both projects. Alamofire's scheme names have spaces
(`Alamofire macOS`).
