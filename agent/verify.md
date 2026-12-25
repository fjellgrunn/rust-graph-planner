# Verify fjell-graph-planner 0.1.0

## Reproduce from source

[Baseline 0.1.0 at dc9826402d19](https://github.com/fjellgrunn/rust-graph-planner/tree/dc9826402d19230949b8f58b5127aebbdc637501) · [Evidence file](https://github.com/fjellgrunn/rust-graph-planner/blob/dc9826402d19230949b8f58b5127aebbdc637501/tests/graph.rs)

Run source checks only from a clean, trusted checkout. An installed package may omit the test suite. Read the test file, fixtures, hooks and service requirements before running any commands. Installation may download dependencies and execute project build steps.

Use Rust 1.89+ and the checked lockfile. Inspect feature flags and ignored cases. Test optional drivers independently.

```sh
cargo test --locked --test graph
```

## Test the consumer separately

The following is a proposed application exercise. The linked source check covers one part of the problem. It cannot certify the consuming application.

1. Explain a query for three parents, each with a child page and a shared reference. Count unique targets and inspect planned batches against the adapter limit.
2. **Observe success.** Every batch fits the limit, and each parent keeps its own offset and page size. Compare the result with an in-memory reference.
3. **Break one assumption.** Set the expansion budget below the planned cost. Require rejection before the first callback and record the zero count.
4. **Check the boundary.** A bound on planned keys cannot guarantee database latency. The reader must also enforce authorization and its own fan-out limits.

Start with an assertion that fails for the intended reason. A missing tool, permission failure or skipped case cannot serve as that failure. Restore the correct implementation, repeat both checks and keep the failing fixture in the suite.

## Handoff

Include planned and observed counts, the page for each parent, and what happened when the limit was lowered.

Record the revision, runtime, command, exit status and skipped services. Separate the observed baseline, the observed application result and what remains unverified. Stop when the version or surface differs from the one reviewed. Request an updated source reference before proceeding.

[Integration](use.md) · [Machine contract](../FJELL_AGENT.json)
