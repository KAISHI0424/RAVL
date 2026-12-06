//! `ravl-lsp`: the RAVL language server on stdin/stdout (T502).

use std::process::ExitCode;

use lsp_server::Connection;

fn main() -> ExitCode {
    let (connection, io_threads) = Connection::stdio();
    let result = ravl_lsp::run(&connection);
    drop(connection);
    let joined = io_threads.join();
    match (result, joined) {
        (Ok(()), Ok(())) => ExitCode::SUCCESS,
        (Err(e), _) => {
            eprintln!("ravl-lsp: {e}");
            ExitCode::FAILURE
        }
        (_, Err(e)) => {
            eprintln!("ravl-lsp: {e}");
            ExitCode::FAILURE
        }
    }
}
