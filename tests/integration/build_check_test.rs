//! `athena build --check`: compares, never writes.

use crate::integration::common::{athena, write_file};
use predicates::prelude::*;
use std::fs;
use tempfile::TempDir;

const MINIMAL: &str = include_str!("../fixtures/minimal_valid.ath");

/// A tempdir holding `app.ath` and the `docker-compose.yml` that `athena build` generated.
fn built_project() -> TempDir {
    let dir = TempDir::new().expect("Failed to create temp directory");
    write_file(&dir, "app.ath", MINIMAL);
    athena()
        .current_dir(&dir)
        .args(["build", "app.ath"])
        .assert()
        .success();
    dir
}

fn check(dir: &TempDir) -> assert_cmd::assert::Assert {
    athena()
        .current_dir(dir)
        .args(["build", "app.ath", "--check"])
        .assert()
}

#[test]
fn test_check_passes_on_fresh_output() {
    let dir = built_project();
    check(&dir)
        .success()
        .stdout(predicate::str::contains("is up to date"));
}

#[test]
fn test_check_ignores_crlf_line_endings() {
    let dir = built_project();
    let path = dir.path().join("docker-compose.yml");
    let lf = fs::read_to_string(&path).expect("compose file should exist");
    fs::write(&path, lf.replace('\n', "\r\n")).expect("Failed to write CRLF file");
    check(&dir).success();
}

#[test]
fn test_check_fails_on_edited_output_and_writes_nothing() {
    let dir = built_project();
    let compose = dir.path().join("docker-compose.yml");
    let edited = fs::read_to_string(&compose).expect("compose file should exist") + "# hand edit\n";
    fs::write(&compose, &edited).expect("Failed to edit compose file");
    check(&dir)
        .failure()
        .stderr(predicate::str::contains("is out of date"));
    assert_eq!(fs::read_to_string(compose).expect("file kept"), edited);
}

#[test]
fn test_check_fails_when_output_is_missing() {
    let dir = TempDir::new().expect("Failed to create temp directory");
    write_file(&dir, "app.ath", MINIMAL);
    check(&dir)
        .failure()
        .stderr(predicate::str::contains("does not exist"));
    assert!(!dir.path().join("docker-compose.yml").exists());
}
