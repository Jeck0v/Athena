//! Shared helpers: run the `athena` binary inside a fresh tempdir.

use assert_cmd::Command;
use serde_yaml::Value;
use std::fs;
use std::path::PathBuf;
use std::process::Output;
use tempfile::TempDir;

/// The `athena` binary, for tests that need other commands or flags than `build -o`.
pub fn athena() -> Command {
    Command::cargo_bin("athena").expect("Failed to find athena binary")
}

/// Writes `content` to `dir/name` and returns the full path.
pub fn write_file(dir: &TempDir, name: &str, content: &str) -> PathBuf {
    let path = dir.path().join(name);
    fs::write(&path, content).expect("Failed to write test file");
    path
}

/// Runs `athena build` on `content`, with the tempdir as cwd and `-o` inside it.
fn run_build(dir: &TempDir, content: &str) -> Output {
    let ath_file = write_file(dir, "test.ath", content);
    athena()
        .current_dir(dir)
        .arg("build")
        .arg(&ath_file)
        .arg("-o")
        .arg(dir.path().join("docker-compose.yml"))
        .output()
        .expect("Failed to run athena")
}

/// Builds `content`, asserts success and returns the generated YAML text.
pub fn build_text(content: &str) -> String {
    let dir = TempDir::new().expect("Failed to create temp directory");
    let output = run_build(&dir, content);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "athena build failed: {stderr}");
    fs::read_to_string(dir.path().join("docker-compose.yml")).expect("Failed to read output")
}

/// Builds `content`, asserts success and returns the parsed YAML.
pub fn build_yaml(content: &str) -> Value {
    serde_yaml::from_str(&build_text(content)).expect("Generated YAML should be valid")
}

/// String items of a YAML sequence; panics if `seq` is not a sequence of strings.
pub fn strings(seq: &Value) -> Vec<&str> {
    let items = seq.as_sequence().expect("Should be a sequence");
    items
        .iter()
        .map(|v| v.as_str().expect("Should be a string"))
        .collect()
}

/// Builds `content`, asserts failure and returns stderr.
pub fn build_err(content: &str) -> String {
    let dir = TempDir::new().expect("Failed to create temp directory");
    let output = run_build(&dir, content);
    assert!(!output.status.success(), "athena build should have failed");
    String::from_utf8_lossy(&output.stderr).into_owned()
}
