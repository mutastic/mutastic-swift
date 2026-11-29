# rectangle

[rxhanson/Rectangle](https://github.com/rxhanson/Rectangle) at
adbc8a0560367a6c0a56b2e8ae6f39a24740ab14 (MIT), saved by Xcode 27, built with Xcode 26.6: card A5.

| Files | Command | Exit |
|---|---|---|
| `build-for-testing.txt` (stdout), `build-for-testing.stderr.txt` | `xcodebuild build-for-testing -project Rectangle.xcodeproj -scheme Rectangle -destination platform=macOS -derivedDataPath DD CODE_SIGNING_ALLOWED=NO` | 65 |

Run in `/Users/you/work/rectangle`. The failure is actool's, on the Icon Composer icon: stdout has
`Could not open “AppIcon.icon”.`, then `error: Exception while running actool: *** -[__NSPlaceholderArray
initWithObjects:count:]: attempt to insert nil object from objects[0]` and a backtrace. stderr has
`** TEST BUILD FAILED **` and the failed command, `CompileAssetCatalogVariant thinned ...
Rectangle/AppIcon.icon Rectangle/Assets.xcassets (in target 'Rectangle' from project 'Rectangle')`.
Nothing in either names an Xcode version.
