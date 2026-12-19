# Releasing mutastic for Swift

A release is a version tag, `v<version>`, matching the version in `Cargo.toml`. The release
workflow (`.github/workflows/release.yml`) builds the Swift edition for each target from it, checks
each archive installs and runs, drafts the release with a summary for its approver, and publishes
it once they approve. Nothing is published anywhere else: the Swift edition is fetched from this
repository's releases.

The Swift edition is numbered as the release train it ships on, so every edition shares version
numbers. The `mutastic` command, which every edition installs, fetches the newest Swift edition of
its own major and minor version the first time it runs in a Swift project, checked against the
release's `SHA256SUMS`. So a Swift patch, `X.Y.1`, reaches everyone on `mutastic X.Y.*` with no
release of the command, and may ship alone; a minor version, `X.Y.0`, waits for the command's
`X.Y.0` in the other editions, as the Java edition's
[RELEASING.md](https://github.com/mutastic/mutastic/blob/main/RELEASING.md#the-release-train) says.

**Who decides.** Brian decides a release. Agents never cut one on their own: when asked, they
prepare the release commit. Approving the `release` environment, which publishes, is Brian's alone.

## The release, in order

1. **The release commit,** on a branch from `main`, its pull request titled
   `chore(release): version X.Y.Z`:
   - the version in `Cargo.toml`, and `Cargo.lock` with it (`just lock`);
   - the changelog: `scripts/changelog.sh release X.Y.Z` gathers the entries waiting in `changes/`
     into a section of `CHANGELOG.md` and deletes them ([changes/README.md](changes/README.md));
     add a line above the section saying what the release is for;
   - the docs' lines that print the version, or name the folder it installs to (`docs/install.md`,
     `docs/running.md` and their captures under `docs/output/`), moved to `X.Y.Z`.

   Before it merges, check: `scripts/changelog.sh check --for X.Y.Z` (X.Y.Z has entries, and a
   patch no scoring change), `sh scripts/test-changelog.sh`, `just docs-check`, and the contract's
   release rule at the newest pin, `node contract.mjs release swift X.Y.Z` (fetched as
   `scripts/pin-contract.sh` fetches it): no pending entry past its target. The section names no
   private project. CI fails a pull request that edits `CHANGELOG.md` unless it's a release.
2. **Merge it** with `just merge <number>`, as any pull request.
3. **Tag the merge commit** `vX.Y.Z` and push the tag. The workflow's `version` job checks the tag
   is `Cargo.toml`'s version and that `CHANGELOG.md` has its section, the release's notes, before
   anything is built.
4. **The workflow builds and checks** each target: macOS on Apple silicon and Intel, built on Apple
   silicon with the Xcode the workflow pins; Linux on x86_64 and arm64, in the official Swift image
   with the oldest C library, so what's built runs on the newer ones. Each archive,
   `mutastic-swift-<version>-<os>-<arch>.tar.gz` from `scripts/package.sh`, is checked against
   `SHA256SUMS` on a machine of its target, installed as the first-use fetch installs it, and run on
   `samples/pricing` (`scripts/installed-check.sh`).
5. **The draft.** Once every archive has run, the `draft` job drafts the release and writes the
   summary its approver reads: the version, each asset with GitHub's digest held to `SHA256SUMS`,
   and the notes.
6. **Brian approves** the `release` environment's deployment, after reading the summary. The
   `publish` job checks the release is still a draft, publishes it as the latest release, and starts
   `release-verify.yml`.
7. **Release verify** downloads what the release serves, on a machine of each target, and runs it as
   step 4 did. A failure is fixed forward, in a patch: anyone who fetched the release has it.
   `gh workflow run release-verify.yml -f version=X.Y.Z` checks one already out.
8. **The docs.** docs.mutastic.io shows the Swift edition's pages at the release its pin in the Java
   repository names (`docs/swift-edition.json` there): move it to the new release there.

Run by hand (`gh workflow run release.yml`), the release workflow builds and checks the archives the
same way and keeps them as the run's artifacts, with no release.
