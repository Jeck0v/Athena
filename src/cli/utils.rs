use std::fmt::Write;
use std::fs;
use std::path::PathBuf;

use crate::athena::{AthenaError, AthenaResult};

/// Auto-detect a .ath file in the current directory.
///
/// If `input` is `Some`, returns it directly. Otherwise, scans the current
/// directory for `.ath` files and returns the single match, or an error if
/// zero or multiple files are found.
///
/// # Errors
///
/// Returns an error if the current directory cannot be read, or if it holds
/// zero or several `.ath` files.
pub fn auto_detect_ath_file(input: Option<PathBuf>) -> AthenaResult<PathBuf> {
    if let Some(path) = input {
        return Ok(path);
    }

    match list_ath_files()?.as_slice() {
        [] => Err(AthenaError::ConfigError(
            "No .ath file found in current directory. Please specify a file or create one."
                .to_string(),
        )),
        [file] => {
            println!("Auto-detected: {}", file.display());
            Ok(file.clone())
        }
        files => Err(AthenaError::ConfigError(multiple_files_message(files))),
    }
}

fn list_ath_files() -> AthenaResult<Vec<PathBuf>> {
    Ok(fs::read_dir(".")
        .map_err(AthenaError::IoError)?
        .filter_map(|entry| {
            let path = entry.ok()?.path();
            (path.extension()? == "ath" && path.is_file()).then_some(path)
        })
        .collect())
}

fn multiple_files_message(ath_files: &[PathBuf]) -> String {
    let mut error_msg = "Multiple .ath files found. Please specify which one to use:\n".to_string();
    for file in ath_files {
        let _ = writeln!(error_msg, "  - {}", file.display());
    }
    error_msg.push_str("Usage: athena build <FILE>");
    error_msg
}
