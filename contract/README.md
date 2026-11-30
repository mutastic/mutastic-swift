# The contract's pins

The editions' contract, `docs/public/contract/v1.json` in [mutastic/mutastic](https://github.com/mutastic/mutastic),
states each behaviour every edition shares once, and each edition's own in its binding block:
this edition's is `editions.swift`. `crates/mutastic-swift/tests/contract.rs` holds the Swift
edition to it, as mutastic-rs's `tests/contract.rs` holds the Rust edition: it runs the built
binary on a copy of `samples/pricing` as a person does, and compares its command line, help,
errors, summary, agent format, events, report, twins and arid rules with the contract. A
difference the contract doesn't record fails, naming the item; so does a recorded one that has
gone, so the list only shrinks.

[`source.json`](source.json) says where the contract is. The commit the check reads it at is the
newest pin in [`pins/`](pins), the one furthest along that repository's main, fetched once and kept
under the target directory. Each pull request that needs a later contract adds a pin of its own,
so none conflicts with another's; mutastic-rs's
[contract/README.md](https://github.com/mutastic/mutastic-rs/blob/main/contract/README.md) says
why, and how a pin is read.

```sh
just pin-contract swift-binding            # mutastic main, as it is now
just pin-contract swift-binding 1f83d4d    # a commit, or a branch
just contract                              # the check, at the newest pin
```

The pin logic is the contract's shared tooling, `docs/scripts/contract.mjs` in mutastic, which
`scripts/pin-contract.sh` fetches and runs. It needs node and jq. While a change to the contract
is being written, `MUTASTIC_CONTRACT=<file> just contract` checks against a working copy instead.

## What this edition claims

This edition follows every shared entry, fills each slot (a difference with `each`) with its
binding's `says`, and keeps only the deviations that name `swift`: `engine` for good, `dated`
until a release, or `pending`, with the issue that tracks it and the release it's planned for.
No release goes out with a pending entry whose release has gone by
(`node docs/scripts/contract.mjs release swift <X.Y.Z>`).
