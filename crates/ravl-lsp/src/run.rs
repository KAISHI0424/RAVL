//! Running a case from the editor (T118, Phase 7 milestone M3): the
//! `ravl/run` request solves run case N of an open `.avl` file by running
//! the `ravl` program (`ravl solve FILE --case N --json --quiet`) on the
//! file as saved, so the answer is exactly what `ravl solve --json` prints
//! (schema in `docs/cli-json.md`), with its companion `.run` and `.mass`
//! files and `AFILE`/`BFILE` names resolved as the command resolves them.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Value, json};

/// The request that runs a case.
pub const METHOD: &str = "ravl/run";

/// The `ravl` program the server runs: `RAVL_CLI` when set, else `ravl`
/// beside the server's own executable (the extension bundles both), else
/// the first `ravl` on `PATH`.
pub fn cli_path() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("RAVL_CLI").filter(|p| !p.is_empty()) {
        return Some(PathBuf::from(p));
    }
    let exe = format!("ravl{}", std::env::consts::EXE_SUFFIX);
    if let Some(dir) = std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(Path::to_path_buf))
    {
        let p = dir.join(&exe);
        if p.is_file() {
            return Some(p);
        }
    }
    std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
        .map(|d| d.join(&exe))
        .find(|p| p.is_file())
}

/// The `ravl/run` answer for run case `case` (from 1) of the `.avl` file
/// at `avl`, run with the program `cli`: `{"schema": 1, "ok", "result",
/// "error", "stale"}`. `ok` is true when `ravl solve` succeeds; `result`
/// is its JSON (also when it fails after printing some, as a trim that
/// fails does), `error` its error output (null when empty), and `stale`
/// whether the editor's text differs from the file on disk (`text`), which
/// is what was solved.
pub fn run_case(cli: Option<&Path>, avl: &Path, case: usize, text: &str) -> Value {
    let stale = std::fs::read(avl)
        .map(|disk| ravl_io::text::decode(&disk).text != text)
        .unwrap_or(true);
    let Some(cli) = cli else {
        return failure(
            "can't find the ravl program: set RAVL_CLI, put ravl beside ravl-lsp, or add it to PATH"
                .to_string(),
            stale,
        );
    };
    let out = Command::new(cli)
        .arg("solve")
        .arg(avl)
        .args(["--case", &case.to_string(), "--json", "--quiet"])
        .current_dir(avl.parent().unwrap_or(Path::new(".")))
        .output();
    let out = match out {
        Ok(o) => o,
        Err(e) => return failure(format!("can't run {}: {e}", cli.display()), stale),
    };
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr).trim_end().to_string();
    let result = serde_json::from_str::<Value>(&stdout).unwrap_or(Value::Null);
    json!({
        "schema": 1,
        "ok": out.status.success(),
        "result": result,
        "error": if stderr.is_empty() { Value::Null } else { Value::String(stderr) },
        "stale": stale,
    })
}

fn failure(message: String, stale: bool) -> Value {
    json!({"schema": 1, "ok": false, "result": null, "error": message, "stale": stale})
}
