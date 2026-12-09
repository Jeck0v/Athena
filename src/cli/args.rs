use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(
    name = "athena",
    version,
    about = "A powerful CLI tool for DSL-based Docker Compose generation",
    long_about = None
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Commands>,

    /// Also print the file read and a project summary (any command)
    #[arg(short, long, global = true)]
    pub verbose: bool,
}

#[derive(Subcommand, Debug)]
pub enum Commands {
    /// Build docker-compose.yml from Athena DSL file
    #[command(alias = "b")]
    Build {
        /// Input .ath file path (auto-detects if not specified)
        #[arg(value_name = "FILE")]
        input: Option<PathBuf>,

        /// Output file path (defaults to docker-compose.yml)
        #[arg(short, long, value_name = "FILE")]
        output: Option<PathBuf>,

        /// Write nothing; fail if the output file differs from what build would write (for CI)
        #[arg(long)]
        check: bool,
    },

    /// Check an Athena DSL file (syntax and semantics) without writing anything
    #[command(alias = "v")]
    Validate {
        /// Input .ath file path (auto-detects if not specified)
        #[arg(value_name = "FILE")]
        input: Option<PathBuf>,
    },

    /// Show information about Athena DSL syntax
    Info {
        /// Show examples
        #[arg(long)]
        examples: bool,

        /// Show supported directives
        #[arg(long)]
        directives: bool,
    },
}
