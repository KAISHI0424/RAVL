//! The JSON of `volar sweep --summary CSV --best COLUMN` (T2601), shared by
//! the program and the Python module's `volar.sweep_best` (T2620).

use serde_json::{Map, Value, json};
use volar_aero::sweep::{BestRows, SweepFileTable};

/// The rows `found` in `table` by the output `column` as one JSON object
/// (docs/schema/sweep-best.schema.json). A NaN is null.
///
/// # Panics
/// If `found` holds a row `table` does not have, or one that failed: it
/// must be [`volar_aero::sweep::best_rows`]' answer for `table`.
#[must_use]
pub fn best_json(table: &SweepFileTable, column: &str, greatest: bool, found: &BestRows) -> Value {
    let by_name = |names: &[String], values: &[f64]| -> Value {
        let pairs = names.iter().zip(values);
        pairs
            .map(|(n, v)| (n.clone(), json!(v)))
            .collect::<Map<_, _>>()
            .into()
    };
    let rows: Vec<Value> = found
        .rows
        .iter()
        .map(|&k| {
            let r = &table.rows[k];
            let outputs = r.result.as_ref().expect("a solved row");
            json!({
                "row": k + 1,
                "parameters": by_name(&table.parameters, &r.values),
                "outputs": by_name(&table.outputs, outputs),
            })
        })
        .collect();
    json!({"column": column, "greatest": greatest, "per": found.per, "rows": rows})
}
