//! Reading a command's input file, or standard input for `-` (task T629).

use std::io::Read;
use std::path::Path;

/// Whether `path` is `-`, which names standard input.
pub fn is_stdin(path: &Path) -> bool {
    path.as_os_str() == "-"
}

/// The bytes of `path`, or of standard input when it is `-`. Files named
/// by the input (AFILE, BFILE) are then found from the current folder.
///
/// # Errors
/// The read error; for `-`, also an error when standard input is empty.
pub fn read(path: &Path) -> std::io::Result<Vec<u8>> {
    if !is_stdin(path) {
        return std::fs::read(path);
    }
    let mut bytes = Vec::new();
    std::io::stdin().lock().read_to_end(&mut bytes)?;
    if bytes.is_empty() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::UnexpectedEof,
            "standard input is empty",
        ));
    }
    Ok(bytes)
}
