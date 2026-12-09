use crate::integration::common::{athena, write_file};
use predicates::prelude::*;
use std::fs;
use tempfile::TempDir;

const MINIMAL: &str = include_str!("../fixtures/minimal_valid.ath");

#[test]
fn test_cli_build_command_with_valid_file() {
    let temp_dir = TempDir::new().expect("Failed to create temp directory");
    let simple = include_str!("../fixtures/valid_simple.ath");
    let ath_file = write_file(&temp_dir, "test.ath", simple);
    let output_file = temp_dir.path().join("docker-compose.yml");

    athena()
        .arg("build")
        .arg(&ath_file)
        .arg("-o")
        .arg(&output_file)
        .assert()
        .success()
        .stdout(predicate::str::contains("Generated Compose file at:"));

    let output_content = fs::read_to_string(&output_file).expect("Output file should be created");
    for expected in ["services:", "web:", "nginx:alpine"] {
        assert!(
            output_content.contains(expected),
            "Should contain {expected}"
        );
    }
}

#[test]
fn test_cli_validate_rejects_duplicate_service() {
    let temp_dir = TempDir::new().expect("Failed to create temp directory");
    let service = "SERVICE api\nIMAGE-ID alpine:latest\nEND SERVICE\n";
    let content = format!("DEPLOYMENT-ID DUP\nSERVICES SECTION\n{service}{service}");
    let ath_file = write_file(&temp_dir, "test.ath", &content);

    athena()
        .current_dir(&temp_dir)
        .arg("validate")
        .arg(&ath_file)
        .assert()
        .failure()
        .stderr(predicate::str::contains("'api' is defined more than once"));
}

#[test]
fn test_cli_validate_command() {
    let temp_dir = TempDir::new().expect("Failed to create temp directory");
    let ath_file = write_file(
        &temp_dir,
        "test.ath",
        include_str!("../fixtures/valid_simple.ath"),
    );

    athena()
        .current_dir(&temp_dir)
        .arg("validate")
        .arg(&ath_file)
        .assert()
        .success()
        .stdout(predicate::str::contains("Athena file is valid"));
    assert!(!temp_dir.path().join("docker-compose.yml").exists());
}

#[test]
fn test_cli_validate_command_with_invalid_file() {
    let temp_dir = TempDir::new().expect("Failed to create temp directory");
    let ath_file = write_file(
        &temp_dir,
        "invalid.ath",
        include_str!("../fixtures/invalid_syntax.ath"),
    );

    athena()
        .arg("validate")
        .arg(&ath_file)
        .assert()
        .failure()
        .stderr(predicate::str::contains("Error:"));
}

#[test]
fn test_cli_info_command() {
    athena()
        .arg("info")
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "Athena DSL - Docker Compose Generator",
        ))
        .stdout(predicate::str::contains("Basic structure:"));
}

#[test]
fn test_cli_info_examples() {
    athena()
        .arg("info")
        .arg("--examples")
        .assert()
        .success()
        .stdout(predicate::str::contains("Athena DSL Examples"))
        .stdout(predicate::str::contains("Simple web application"))
        .stdout(predicate::str::contains("DEPLOYMENT-ID"));
}

#[test]
fn test_cli_info_directives() {
    athena()
        .arg("info")
        .arg("--directives")
        .assert()
        .success()
        .stdout(predicate::str::contains("Athena DSL Directives Reference"))
        .stdout(predicate::str::contains("FILE STRUCTURE"))
        .stdout(predicate::str::contains("SERVICE DIRECTIVES"))
        .stdout(predicate::str::contains("SECRET").not());
}

#[test]
fn test_cli_build_with_missing_file() {
    athena()
        .arg("build")
        .arg("nonexistent.ath")
        .assert()
        .failure()
        .stderr(predicate::str::contains("Error:"));
}

#[test]
fn test_cli_magic_mode() {
    let temp_dir = TempDir::new().expect("Failed to create temp directory");
    write_file(&temp_dir, "app.ath", MINIMAL);

    // Path prefix differs by OS (`./app.ath` vs `.\app.ath`): only check the file name
    athena()
        .current_dir(&temp_dir)
        .assert()
        .success()
        .stdout(predicate::str::contains("Generated Compose file at:"))
        .stdout(predicate::str::contains("Auto-detected:"))
        .stdout(predicate::str::contains("app.ath"));
}

#[test]
fn test_cli_build_prints_details_only_with_verbose() {
    let temp_dir = TempDir::new().expect("Failed to create temp directory");
    let ath_file = write_file(&temp_dir, "test.ath", MINIMAL);
    // default output, inside the tempdir
    let build = || {
        let mut cmd = athena();
        cmd.current_dir(&temp_dir).arg("build").arg(&ath_file);
        cmd
    };

    build()
        .assert()
        .success()
        .stdout(predicate::str::contains("Generated Compose file at:"))
        .stdout(predicate::str::contains("Reading Athena file:").not());
    // `-v` is global: accepted after the subcommand too
    build()
        .arg("-v")
        .assert()
        .success()
        .stdout(predicate::str::contains("Reading Athena file:"))
        .stdout(predicate::str::contains("minimal_service"));
}

#[test]
fn test_cli_build_with_custom_output_file() {
    let temp_dir = TempDir::new().expect("Failed to create temp directory");
    let ath_file = write_file(&temp_dir, "test.ath", MINIMAL);
    let custom_output = temp_dir.path().join("custom-compose.yml");

    athena()
        .arg("build")
        .arg(&ath_file)
        .arg("-o")
        .arg(&custom_output)
        .assert()
        .success()
        .stdout(predicate::str::contains("custom-compose.yml"))
        .stdout(predicate::str::contains("docker-compose.yml").not());

    assert!(
        custom_output.exists(),
        "Custom output file should be created"
    );
}

#[test]
fn test_build_refuses_to_overwrite_hand_written_compose() {
    let temp_dir = TempDir::new().expect("Failed to create temp directory");
    let hand_written = "services:\n  web:\n    image: nginx\n";
    let compose = write_file(&temp_dir, "docker-compose.yml", hand_written);
    write_file(&temp_dir, "app.ath", MINIMAL);

    athena()
        .current_dir(&temp_dir)
        .arg("build")
        .arg("app.ath")
        .assert()
        .failure()
        .stderr(predicate::str::contains("not generated by Athena"))
        .stderr(predicate::str::contains("Use -o"));

    let kept = fs::read_to_string(compose).expect("compose file should still exist");
    assert_eq!(kept, hand_written);
}

#[test]
fn test_build_overwrites_previous_athena_output() {
    let temp_dir = TempDir::new().expect("Failed to create temp directory");
    let previous = "# Generated by Athena v0.0.1 from OLD deployment\nservices: {}\n";
    let compose = write_file(&temp_dir, "docker-compose.yml", previous);
    write_file(&temp_dir, "app.ath", MINIMAL);

    athena()
        .current_dir(&temp_dir)
        .arg("build")
        .arg("app.ath")
        .assert()
        .success();

    let regenerated = fs::read_to_string(compose).expect("compose file should exist");
    assert!(regenerated.contains("minimal_service"));
}

#[test]
fn test_cli_help() {
    athena()
        .arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "A powerful CLI tool for DSL-based Docker Compose generation",
        ))
        .stdout(predicate::str::contains("Commands:"))
        .stdout(predicate::str::contains("build"))
        .stdout(predicate::str::contains("validate"))
        .stdout(predicate::str::contains("info"));
}

#[test]
fn test_cli_version() {
    athena()
        .arg("--version")
        .assert()
        .success()
        .stdout(predicate::str::contains(concat!(
            "athena ",
            env!("CARGO_PKG_VERSION")
        )));
}
