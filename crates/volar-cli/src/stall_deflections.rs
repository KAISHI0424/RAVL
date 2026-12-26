//! `volar stall --control NAME=LIST` with several deflections (T3049): the
//! largest lift and where stall starts at each, as a table with a row per
//! deflection. Each deflection is a [`StallTable`] of its own, so a row holds
//! what a run with that one deflection prints.

use std::fmt::Write as _;

use serde_json::{Value, json};
use volar_geom::mesh::Mesh;

use crate::modes_json::number;
use crate::stall_table::{StallTable, csv_cell};

/// The columns after the control's.
const HEADER: &str = "CLmax,alpha_CLmax,alpha_stall,strip,failed,message";

/// The sweeps of one control's deflections.
#[derive(Debug, Clone)]
pub struct StallDeflections {
    /// The control's name.
    pub control: String,
    /// Its deflections (degrees), in the order given.
    pub deflections: Vec<f64>,
    /// Each deflection's sweep; the message of one outside a flap table.
    pub tables: Vec<Result<StallTable, String>>,
}

/// The angles of `alphas` (degrees) without a solution, and the first one's
/// reason, or `None` when every state solved.
fn unsolved(table: &StallTable, alphas: &[f64]) -> Option<String> {
    let failures = table.sweep.points.iter().zip(alphas);
    let failures: Vec<(f64, String)> = failures
        .filter_map(|(p, a)| Some((*a, p.solution.as_ref().err()?.to_string())))
        .collect();
    let (_, why) = failures.first()?;
    let angles: Vec<String> = failures.iter().map(|(a, _)| a.to_string()).collect();
    Some(format!("no solution at alpha {}: {why}", angles.join(", ")))
}

impl StallDeflections {
    /// Whether every state of every deflection solved.
    #[must_use]
    pub fn solved(&self) -> bool {
        let mut tables = self.tables.iter();
        tables.all(|t| t.as_ref().is_ok_and(|t| t.failed() == 0))
    }

    /// The table: a row per deflection with the largest lift coefficient,
    /// its angle, the angle where stall starts and the strip (from 1) it
    /// starts on (both empty when no strip stalls), how many states of
    /// `alphas` (degrees) did not solve, and at which angles and why. A
    /// deflection outside a flap table has only its message.
    #[must_use]
    pub fn csv(&self, alphas: &[f64]) -> String {
        let mut out = format!("{},{HEADER}\n", csv_cell(&self.control));
        for (deflection, table) in self.deflections.iter().zip(&self.tables) {
            let _ = match table {
                Ok(t) => {
                    let (cl, at) = t.clmax.map_or_else(Default::default, |(cl, a)| {
                        (cl.to_string(), a.to_degrees().to_string())
                    });
                    let (start, strip) = t.start().map_or_else(Default::default, |(a, i)| {
                        (a.to_degrees().to_string(), (i + 1).to_string())
                    });
                    let message = csv_cell(&unsolved(t, alphas).unwrap_or_default());
                    let failed = t.failed();
                    writeln!(
                        out,
                        "{deflection},{cl},{at},{start},{strip},{failed},{message}"
                    )
                }
                Err(e) => writeln!(out, "{deflection},,,,,,{}", csv_cell(e)),
            };
        }
        out
    }

    /// A line per deflection for stderr, and one more for each with states
    /// that did not solve.
    #[must_use]
    pub fn summary(&self, mesh: &Mesh, alphas: &[f64]) -> Vec<String> {
        let mut out = Vec::new();
        for (deflection, table) in self.deflections.iter().zip(&self.tables) {
            let at = self.at(*deflection);
            match table {
                Ok(t) => {
                    out.push(format!("{at}: {}", t.summary(mesh).join("; ")));
                    out.extend(unsolved(t, alphas).map(|e| format!("{at}: {e}")));
                }
                Err(e) => out.push(format!("{at}: {e}")),
            }
        }
        out
    }

    /// The control and `deflection` for a reader: `flap 10 deg`.
    #[must_use]
    pub fn at(&self, deflection: f64) -> String {
        format!("{} {deflection} deg", self.control)
    }

    /// The warnings of the deflections' own `notes`: one that every
    /// deflection has once, else each with its deflection.
    #[must_use]
    pub fn notes(&self, notes: impl Fn(&StallTable) -> Option<String>) -> Vec<String> {
        let all: Vec<(f64, Option<String>)> = self
            .deflections
            .iter()
            .zip(&self.tables)
            .filter_map(|(d, t)| Some((*d, notes(t.as_ref().ok()?))))
            .collect();
        match &all[..] {
            [(_, first), rest @ ..] if rest.iter().all(|(_, note)| note == first) => {
                first.iter().cloned().collect()
            }
            _ => all
                .into_iter()
                .filter_map(|(d, note)| Some(format!("{}: {}", self.at(d), note?)))
                .collect(),
        }
    }

    /// The table's parts of the JSON: `control` and `deflections`, each with
    /// its `deflection`, the `points`, `CLmax` and `onset` of its sweep
    /// ([`StallTable::json`]) and the `message` of one outside a flap table
    /// (whose `points` are empty).
    #[must_use]
    pub fn json(&self, mesh: &Mesh, alphas: &[f64]) -> Value {
        let rows = self.deflections.iter().zip(&self.tables).map(|(d, table)| {
            let mut row = match table {
                Ok(t) => t.json(mesh, alphas),
                Err(_) => json!({"points": [], "CLmax": null, "onset": null}),
            };
            row["deflection"] = number(*d);
            row["message"] = json!(table.as_ref().err());
            row
        });
        let rows: Vec<Value> = rows.collect();
        json!({"control": self.control, "deflections": rows})
    }
}
