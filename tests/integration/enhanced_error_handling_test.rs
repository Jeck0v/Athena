use crate::integration::common::{athena, build_err, write_file};
use predicates::prelude::*;
use tempfile::TempDir;

#[test]
fn test_enhanced_port_conflict_detection() {
    let error = build_err(
        r#"DEPLOYMENT-ID enhanced_port_test

SERVICES SECTION

SERVICE app1
IMAGE-ID "nginx:alpine"
PORT-MAPPING 8080 TO 80
END SERVICE

SERVICE app2
IMAGE-ID "httpd:alpine"
PORT-MAPPING 8080 TO 8000
END SERVICE"#,
    );

    assert!(error.contains("Port conflict detected! Host port 8080 is used by multiple services"));
    assert!(error.contains("app1"));
    assert!(error.contains("app2"));
    assert!(error.contains("Use different host ports"));
}

#[test]
fn test_enhanced_service_reference_validation() {
    let error = build_err(
        r#"DEPLOYMENT-ID enhanced_reference_test

SERVICES SECTION

SERVICE frontend
IMAGE-ID "nginx:alpine"
PORT-MAPPING 8080 TO 80
DEPENDS-ON nonexistent_backend
END SERVICE

SERVICE database
IMAGE-ID "postgres:15"
PORT-MAPPING 5432 TO 5432
END SERVICE"#,
    );

    assert!(
        error.contains("Service 'frontend' depends on 'nonexistent_backend' which doesn't exist")
    );
    assert!(error.contains("Available services"));
    assert!(error.contains("frontend"));
    assert!(error.contains("database"));
}

#[test]
fn test_enhanced_missing_end_service_error() {
    let error = build_err(
        r#"DEPLOYMENT-ID enhanced_missing_end_test

SERVICES SECTION

SERVICE incomplete_service
IMAGE-ID "nginx:alpine"
PORT-MAPPING 8080 TO 80
# Missing END SERVICE statement"#,
    );

    assert!(error.contains("Parse error"));
}

#[test]
fn test_enhanced_invalid_port_mapping_format() {
    let error = build_err(
        r#"DEPLOYMENT-ID enhanced_port_format_test

SERVICES SECTION

SERVICE invalid_port_service
IMAGE-ID "nginx:alpine"
PORT-MAPPING 8080 INVALID_FORMAT 80
END SERVICE"#,
    );

    assert!(error.contains("Parse error"));
}

#[test]
fn test_enhanced_multiple_port_conflicts() {
    let error = build_err(
        r#"DEPLOYMENT-ID enhanced_multiple_conflicts_test

SERVICES SECTION

SERVICE service1
IMAGE-ID "nginx:alpine"
PORT-MAPPING 3000 TO 80
END SERVICE

SERVICE service2
IMAGE-ID "apache:latest"
PORT-MAPPING 3000 TO 8080
END SERVICE

SERVICE service3
IMAGE-ID "httpd:alpine"
PORT-MAPPING 3000 TO 8000
END SERVICE"#,
    );

    assert!(error.contains("Port conflict detected"));
    assert!(error.contains("3000"));
    assert!(error.contains("Use different host ports"));
}

#[test]
fn test_enhanced_no_conflicts_success() {
    let temp_dir = TempDir::new().expect("Failed to create temp directory");
    let no_conflicts = include_str!("../fixtures/no_port_conflicts.ath");
    let ath_file = write_file(&temp_dir, "no_conflicts.ath", no_conflicts);
    athena()
        .arg("build")
        .arg(&ath_file)
        .arg("-o")
        .arg(temp_dir.path().join("docker-compose.yml"))
        .assert()
        .success()
        .stdout(predicate::str::contains("Generated Compose file at:"));
}

#[test]
fn test_enhanced_validation_error_suggestions() {
    let error = build_err(
        r#"DEPLOYMENT-ID enhanced_validation_test

SERVICES SECTION

SERVICE problematic_service
IMAGE-ID "nginx:alpine"
PORT-MAPPING 8080 TO 80
DEPENDS-ON missing_dependency_1
DEPENDS-ON missing_dependency_2
END SERVICE"#,
    );

    assert!(error.contains("Service 'problematic_service' depends on"));
    assert!(error.contains("which doesn't exist"));
    assert!(error.contains("Available services:"));
}
