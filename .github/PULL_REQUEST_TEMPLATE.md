## What and why

<!-- What this changes, and why: what was wrong or missing. -->

## Checked

- [ ] `just check` passes
- [ ] A test that fails without the change
- [ ] A file in `changes/` if someone using mutastic would notice, not an edit to `CHANGELOG.md`
- [ ] Linux-only if it can be: Xcode and macOS code only under `crates/*/src/xcode/` or
      `helper/Sources/**/Darwin*`, with fixtures recorded on a Mac,
      and the nightly run on this branch by hand: `gh workflow run nightly.yml --ref <branch>`
