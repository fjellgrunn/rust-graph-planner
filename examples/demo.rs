use fjell_graph_planner::{execute, memory};
use fjell_schema::domain;
use serde_json::{Value as V, json};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let load = |n: &str| -> Result<V, Box<dyn std::error::Error>> {
        Ok(serde_json::from_str(&std::fs::read_to_string(format!(
            "fixtures/ledger{n}.json"
        ))?)?)
    };
    let d = domain(&load("")?)?;
    let mut reader = memory(&d, &load("-items")?, |_| true)?;
    let result = execute(
        &d,
        &load("-readers")?,
        &load("-query")?,
        &mut reader,
        &json!({}),
    )?;
    println!("{}", serde_json::to_string_pretty(&result)?);
    Ok(())
}
