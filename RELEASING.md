# Releasing mutastic for Swift

A release is a version tag, `v<version>`, matching the version in `Cargo.toml`. The release
workflow (`.github/workflows/release.yml`) builds the Swift edition for each target from it, checks
each archive installs and runs, drafts the release, with notes written for it
([Release notes](#release-notes)) and a summary for its approver, and publishes it once they
approve. Nothing is published anywhere else: the Swift edition is fetched from this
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
   - the release notes, `release-notes/X.Y.Z.md`, written from that section
     ([Release notes](#release-notes));
   - the docs' lines that print the version, or name the folder it installs to (`docs/install.md`,
     `docs/running.md` and their captures under `docs/output/`), moved to `X.Y.Z`.

   Before it merges, check: `scripts/changelog.sh check --for X.Y.Z` (X.Y.Z has entries, and a
   patch no scoring change), `scripts/changelog.sh notes X.Y.Z` (the notes, as the release
   publishes them), `sh scripts/test-changelog.sh`, `just docs-check`, and the contract's
   release rule at the newest pin, `node contract.mjs release swift X.Y.Z` (fetched as
   `scripts/pin-contract.sh` fetches it): no pending entry past its target. The section names no
   private project. CI fails a pull request that edits `CHANGELOG.md` unless it's a release.
2. **Merge it** with `just merge <number>`, as any pull request.
3. **Run every system on the merge commit,** as pull requests run on no Mac:
   `gh workflow run nightly.yml --ref main`. The release workflow stops at once unless it passed on
   the commit that was tagged (`scripts/full-run.sh`).
   Run the corpus on it too, real packages each pinned to a commit, and read its table:
   `gh workflow run corpus.yml --ref main` ([CONTRIBUTING.md](CONTRIBUTING.md#the-corpus)).
4. **Tag the merge commit** `vX.Y.Z` and push the tag. The workflow's `version` job checks the tag
   is `Cargo.toml`'s version, that `CHANGELOG.md` has its section and that the release notes keep
   their rules (`scripts/changelog.sh notes X.Y.Z`), before anything is built.
5. **The workflow builds and checks** each target: macOS on Apple silicon and Intel, built on Apple
   silicon with the Xcode the workflow pins; Linux on x86_64 and arm64, in the official Swift image
   with the oldest C library, so what's built runs on the newer ones. Each archive,
   `mutastic-swift-<version>-<os>-<arch>.tar.gz` from `scripts/package.sh`, is checked against
   `SHA256SUMS` on a machine of its target, installed as the first-use fetch installs it, and run on
   `samples/pricing` (`scripts/installed-check.sh`).
6. **The draft.** Once every archive has run, the `draft` job drafts the release and writes the
   summary its approver reads: the version, each asset with GitHub's digest held to `SHA256SUMS`,
   and the notes.
7. **Brian approves** the `release` environment's deployment, after reading the summary. The
   `publish` job checks the release is still a draft, publishes it as the latest release, and starts
   `release-verify.yml`.
8. **Release verify** downloads what the release serves, on a machine of each target, and runs it as
   step 5 did. A failure is fixed forward, in a patch: anyone who fetched the release has it.
   `gh workflow run release-verify.yml -f version=X.Y.Z` checks one already out.
9. **The docs.** docs.mutastic.io shows the Swift edition's pages at the release its pin in the Java
   repository names (`docs/swift-edition.json` there): move it to the new release there.

Run by hand (`gh workflow run release.yml`), the release workflow builds and checks the archives the
same way and keeps them as the run's artifacts, with no release.

## Release notes

The changelog is the complete record: every change, said plainly and exactly. The release notes are
what a developer reads on the release's page: the few changes they'll feel, said warmly. So they're
written for each release, as `release-notes/X.Y.Z.md` in the release commit, and the release
publishes that file, never the changelog's section. `scripts/changelog.sh notes X.Y.Z` prints them,
with a link to the changelog's section after, and fails when the file is missing, has no item, or
names a pull request, an issue or a decision by number; `scripts/changelog.sh check` holds every
file in `release-notes/` to the same.

Write them from the changelog's section (`scripts/changelog.sh preview X.Y.Z`), for someone who
uses mutastic and has never seen this repository:

- **Benefit first, for something new.** Say what the reader can now do, not how it works, and vary
  the voice: "Now you can …", "Meet …", "Your failing test now …".
- **Before and after, for a fix.** "Previously …; now …".
- **Only shipped bugs.** A fix is in the notes only if its bug was in a release someone could
  install. A bug made and fixed between two releases gets no line, so compare with the release
  before this one, not with `main` last week.
- **Curated, not complete.** The changes a reader will feel, the most felt first; the changelog has
  the rest. Leave out what only someone working on mutastic sees.
- **Plain words.** No file names, issue or pull request numbers, decision numbers, contract ids or
  card names. Name a type, setting or command where the reader needs it to use the change.
- **Warm and short.** Each item is a bold headline of a few words, then one or two sentences. An
  optional sentence above the items can say what the release is about.

The same change, in both registers:

Changelog, `changes/fixes/compiler-conditions-follow-the-toolchain.md`:

```markdown
- **Code under `#if compiler(>=…)` is mutated in the branch the project's Swift builds.** The site
  finder took every toolchain for Swift 6.3, so on Swift 6.2 a `#if compiler(>=6.3)` branch got
  mutants that no test could reach, and the `#else` branch that was built got none. It now decides
  by the version `swift --version` names.
```

Release notes, `release-notes/X.Y.Z.md`:

```markdown
- **Mutants where your Swift builds.** Previously, on Swift 6.2, a `#if compiler(>=6.3)` branch
  got mutants no test could reach while the branch you build got none; now mutastic follows the
  version `swift --version` names.
```
