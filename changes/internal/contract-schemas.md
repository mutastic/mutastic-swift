- **The contract check holds the events and mutation.json to their schemas.** As mutastic-rs's
  does, `tests/contract.rs` checks every event an error case and a run write against
  `mutastic.events/v1`, mutation.json against the mutation-testing report schema and mutastic's
  additions, `mutastic.report/v1`, and each copy in `tests/schema` against the hash the contract
  gives.
