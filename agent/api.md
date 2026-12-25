# Source map · fjell-graph-planner 0.1.0

Check `fjell-graph-planner` in Cargo.lock. The default crate name in source is `fjell_graph_planner`. Check for a local dependency rename in Cargo.toml.

## Start here

- [`explain`](https://github.com/fjellgrunn/rust-graph-planner/blob/dc9826402d19230949b8f58b5127aebbdc637501/src/lib.rs#L276) · declaration
- [`execute`](https://github.com/fjellgrunn/rust-graph-planner/blob/dc9826402d19230949b8f58b5127aebbdc637501/src/lib.rs#L421) · declaration
- [`memory`](https://github.com/fjellgrunn/rust-graph-planner/blob/dc9826402d19230949b8f58b5127aebbdc637501/src/lib.rs#L447) · declaration
- [`Reader`](https://github.com/fjellgrunn/rust-graph-planner/blob/dc9826402d19230949b8f58b5127aebbdc637501/src/lib.rs#L21) · declaration

Start with explain on the trusted domain, then use the memory reader as a reference. Test a real reader's partitioning and the zero-call budget failure before using it for remote requests.

Use these anchors to inspect the declarations and the relevant examples in a single revision. A file path is a reference for reading source. It does not grant a supported deep import. Confirm argument and return types before editing the caller.

## Read a check before implementing

- [`matches_graph_api`](https://github.com/fjellgrunn/rust-graph-planner/blob/dc9826402d19230949b8f58b5127aebbdc637501/tests/graph.rs#L10)
- [`preflight`](https://github.com/fjellgrunn/rust-graph-planner/blob/dc9826402d19230949b8f58b5127aebbdc637501/tests/graph.rs#L47)
- [`policy_and_paging`](https://github.com/fjellgrunn/rust-graph-planner/blob/dc9826402d19230949b8f58b5127aebbdc637501/tests/graph.rs#L71)
- [`reject_bad_reader_and_query`](https://github.com/fjellgrunn/rust-graph-planner/blob/dc9826402d19230949b8f58b5127aebbdc637501/tests/graph.rs#L125)
- [`field_literal_and_graph_mode`](https://github.com/fjellgrunn/rust-graph-planner/blob/dc9826402d19230949b8f58b5127aebbdc637501/tests/graph.rs#L144)
- [`one_snapshot_per_query`](https://github.com/fjellgrunn/rust-graph-planner/blob/dc9826402d19230949b8f58b5127aebbdc637501/tests/graph.rs#L167)

The [reference file](https://github.com/fjellgrunn/rust-graph-planner/blob/dc9826402d19230949b8f58b5127aebbdc637501/tests/graph.rs) comes from `dc9826402d19230949b8f58b5127aebbdc637501`. Its SHA-256 is `1d99345bcce79bf967eb37a25258f8008299a8bd1919a7689b73ee0a54ed7809`. Compare the complete file at that commit with the recorded bytes if there is a version discrepancy.

## Catch the wrong result

Set the expansion budget below the planned cost. Require rejection before the first callback and record the zero count.

[Run the source checks](verify.md) · [Plan an integration](use.md)
