use athena::cli::{execute_command, Cli};
use athena::AthenaError;
use clap::Parser;
use std::io::ErrorKind;
use std::process;

fn main() {
    let cli = Cli::parse();

    if let Err(e) = execute_command(cli.command, cli.verbose) {
        eprintln!("Error: {e}");
        if let Some(hint) = hint(&e) {
            eprintln!("{hint}");
        }
        process::exit(1);
    }
}

/// Extra context printed after common errors.
fn hint(error: &AthenaError) -> Option<&'static str> {
    match error {
        AthenaError::IoError(io_err) => match io_err.kind() {
            ErrorKind::NotFound => Some("Make sure the file path is correct and the file exists."),
            ErrorKind::PermissionDenied => {
                Some("Check file permissions and try running with appropriate privileges.")
            }
            _ => None,
        },
        AthenaError::ParseError(_) => Some(
            "Check the syntax of your .ath file. Use 'athena info --examples' for syntax examples.",
        ),
        AthenaError::ValidationError(_) => Some("Fix the validation issues in your configuration."),
        AthenaError::YamlError(_) | AthenaError::ConfigError(_) => None,
    }
}
