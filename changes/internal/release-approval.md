- **A release waits for its approver, as mutastic-rs's does.** A tag drafts the release, with a
  summary for the approver: each asset, its digest held to `SHA256SUMS`, and the notes. The
  `publish` job runs in the `release` environment, so it waits for its required reviewer, refuses
  without one, then publishes the draft as the latest release and starts `release-verify.yml`,
  which fetches each archive from the release on a machine of its target and lists
  `samples/pricing`'s mutants with it.
