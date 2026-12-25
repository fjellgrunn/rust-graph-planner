# Read planning in Rust · fjell-graph-planner 0.1.0

A short query can require many reads. Put an upper bound on work before any remote reader sees a key.

## Check the fit

A known, bounded point query with one storage call needs no separate planning stage.

A bound on planned keys cannot guarantee database latency. The reader must also enforce authorization and its own fan-out limits.

## Locate the implementation

Use Cargo.lock and cargo metadata to locate the selected crate source. Check the Git revision and active features, including transitive features. The expected entry in the distributed project is `AGENTS.md`. If an older artifact has no guide, compare the version and revision with the [reference checkout](https://github.com/fjellgrunn/rust-graph-planner/tree/dc9826402d19230949b8f58b5127aebbdc637501). Use the matching guide as an external reference.

Use a checked source revision and its lockfile. A version label alone does not establish registry availability.

## Start with the public surface

`explain`, `execute`, `memory`, `Reader`

Start with explain on the trusted domain, then use the memory reader as a reference. Test a real reader's partitioning and the zero-call budget failure before using it for remote requests.

Find the relevant definitions in [the source map](api.md). Inspect [the source example or test](https://github.com/fjellgrunn/rust-graph-planner/blob/dc9826402d19230949b8f58b5127aebbdc637501/tests/graph.rs) for concrete argument shapes. Confirm imports with the package's own exports. Avoid paths inside an implementation just because an example can reach them from its source checkout.

## Ask for a bounded change

Explain a query for three parents, each with a child page and a shared reference. Count unique targets and inspect planned batches against the adapter limit.

Keep application policy separate from what a library demonstrates. Every batch fits the limit, and each parent keeps its own offset and page size. Compare the result with an in-memory reference. Confirm the counterexample in [the verification guide](verify.md) before enabling the change.

## Give the agent a starting point

In a project-aware coding tool such as Claude Code, point to the exact installed directory. In ChatGPT, share the contract file, public declarations or cited test, and a small synthetic input. Omit customer data and credentials. Without a runner, ask for a test and label its result as predicted.

> Read the installed fjell-graph-planner manifest and FJELL_AGENT.json or the attached copies. State the revision and one reason to skip this dependency. Explain a query for three parents, each with a child page and a shared reference. Count unique targets and inspect planned batches against the adapter limit. First propose a failing check. Set the expansion budget below the planned cost. Require rejection before the first callback and record the zero count. Use only synthetic data. Ask before any external write or new service. Separate predictions from tests you actually ran. Include planned and observed counts, the page for each parent, and what happened when the limit was lowered.

[Read the machine contract](../FJELL_AGENT.json) · [Open the workflow](SKILL.md)
