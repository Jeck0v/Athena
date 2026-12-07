use crate::integration::common::{athena, build_err, build_yaml, write_file};
use predicates::prelude::*;
use tempfile::TempDir;

#[test]
fn test_file_not_found_error() {
    athena()
        .arg("build")
        .arg("nonexistent_file.ath")
        .assert()
        .failure()
        .stderr(predicate::str::contains("Error:"))
        .stderr(predicate::str::contains(
            "Make sure the file path is correct",
        ));
}

#[test]
fn test_invalid_syntax_error() {
    let error = build_err(include_str!("../fixtures/invalid_syntax.ath"));

    assert!(error.contains("Error:"));
    assert!(error.contains("Check the syntax of your .ath file"));
}

#[test]
fn test_circular_dependency_error() {
    let error = build_err(include_str!("../fixtures/circular_dependencies.ath"));

    assert!(error.contains("Circular dependency"), "{error}");
    assert!(!error.contains("standalone"), "{error}");
}

/// `app` waits on the `cache` <-> `db` cycle but is not part of it: it must not be named.
#[test]
fn test_circular_dependency_names_a_service_in_the_cycle() {
    let error = build_err(
        r"DEPLOYMENT-ID CYCLE_TEST
SERVICES SECTION
SERVICE app
DEPENDS-ON cache
END SERVICE
SERVICE cache
DEPENDS-ON db
END SERVICE
SERVICE db
DEPENDS-ON cache
END SERVICE",
    );
    assert!(error.contains("involving service 'cache'"), "{error}");
    assert!(!error.contains("'app'"), "{error}");
}

#[test]
fn test_duplicate_service_name_error() {
    let error = build_err(
        r#"DEPLOYMENT-ID DUPLICATE_TEST
SERVICES SECTION

SERVICE api
IMAGE-ID "nginx:alpine"
END SERVICE

SERVICE api
IMAGE-ID "redis:7"
END SERVICE"#,
    );

    assert!(
        error.contains("Service 'api' is defined more than once"),
        "{error}"
    );
}

#[test]
fn test_malformed_port_mapping_error() {
    let error = build_err(
        r"DEPLOYMENT-ID MALFORMED_PORT_TEST
SERVICES SECTION

SERVICE test_service
IMAGE-ID nginx:alpine
PORT-MAPPING invalid_format
END SERVICE",
    );

    assert!(error.contains("Error:"));
}

#[test]
fn test_missing_image_handling() {
    let parsed = build_yaml(
        r"DEPLOYMENT-ID MISSING_IMAGE_TEST
SERVICES SECTION

SERVICE test_service
PORT-MAPPING 8080 TO 80
END SERVICE",
    );

    // No IMAGE-ID: the service is built from the Dockerfile next to the compose file
    let service = &parsed["services"]["test_service"];
    assert!(service["image"].is_null());
    assert_eq!(service["build"]["context"], ".");
}

#[test]
fn test_env_literal_without_name_is_parse_error() {
    let error = build_err(
        r#"DEPLOYMENT-ID INVALID_ENV_TEST
SERVICES SECTION

SERVICE test_service
IMAGE-ID alpine:latest
ENV-VARIABLE "debug"
END SERVICE"#,
    );

    assert!(error.contains("line 6, column 14"), "{error}");
    assert!(error.contains("ENV-VARIABLE \"debug\" has no variable name"));
    assert!(error.contains("NAME=debug"));
}

/// `SECRET` was parsed then dropped: it is no longer part of the DSL.
#[test]
fn test_secret_directive_is_rejected() {
    let error = build_err(
        r#"DEPLOYMENT-ID SECRET_TEST
ENVIRONMENT SECTION
SECRET jwt "plain text"
SERVICES SECTION
SERVICE app
IMAGE-ID alpine:latest
END SERVICE"#,
    );
    assert!(error.contains("line 3"), "{error}");
}

/// Mount options belong to VOLUME-MAPPING; on a named volume they were silently dropped.
#[test]
fn test_volume_definition_options_are_rejected() {
    let error = build_err(
        r"DEPLOYMENT-ID VOLUME_TEST
ENVIRONMENT SECTION
VOLUME data (ro)
SERVICES SECTION
SERVICE app
IMAGE-ID alpine:latest
END SERVICE",
    );
    assert!(error.contains("line 3"), "{error}");
}

#[test]
fn test_missing_end_service_error() {
    let error = build_err(
        r#"DEPLOYMENT-ID MISSING_END_SERVICE_TEST
SERVICES SECTION

SERVICE test_service
IMAGE-ID alpine:latest
COMMAND "echo 'test'"
# Missing END SERVICE

SERVICE another_service
IMAGE-ID nginx:alpine
END SERVICE"#,
    );

    assert!(error.contains("Error:"));
    assert!(error.contains("missing END SERVICE") || error.contains("Parse error"));
}

#[test]
fn test_empty_file_error() {
    assert!(build_err("").contains("Error:"));
}

#[test]
fn test_invalid_directive_error() {
    let error = build_err(
        r#"DEPLOYMENT-ID INVALID_DIRECTIVE_TEST
SERVICES SECTION

SERVICE test_service
IMAGE-ID alpine:latest
INVALID-DIRECTIVE "this should not exist"
ANOTHER-INVALID-DIRECTIVE value
END SERVICE"#,
    );

    // the message after the location used to be empty
    assert!(error.contains("line 6, column 1: expected"), "{error}");
    assert!(error.contains("athena info --directives"), "{error}");
}

// Commented out: the parser currently allows duplicate service names.
// Uncomment when strict validation for duplicate service names is implemented.
// #[test]
// fn test_duplicate_service_names_error() {
//     let error = build_err(
//         r#"DEPLOYMENT-ID DUPLICATE_SERVICE_TEST
// SERVICES SECTION
//
// SERVICE duplicate_name
// IMAGE-ID alpine:latest
// COMMAND "echo 'first service'"
// END SERVICE
//
// SERVICE duplicate_name
// IMAGE-ID nginx:alpine
// COMMAND "echo 'second service'"
// END SERVICE"#,
//     );
//
//     assert!(error.contains("Error:"));
// }

#[test]
fn test_invalid_dependency_reference_error() {
    let error = build_err(
        r"DEPLOYMENT-ID INVALID_DEPENDENCY_TEST
SERVICES SECTION

SERVICE web_service
IMAGE-ID nginx:alpine
DEPENDS-ON nonexistent_service
END SERVICE

SERVICE database_service
IMAGE-ID postgres:15
END SERVICE",
    );

    assert!(error.contains("Error:"));
}

#[test]
fn test_invalid_restart_policy_error() {
    let error = build_err(
        r"DEPLOYMENT-ID INVALID_RESTART_TEST
SERVICES SECTION

SERVICE test_service
IMAGE-ID alpine:latest
RESTART-POLICY invalid-restart-policy
END SERVICE",
    );

    assert!(error.contains("Error:"));
}

#[test]
fn test_invalid_resource_limits_format() {
    let error = build_err(
        r"DEPLOYMENT-ID INVALID_RESOURCES_TEST
SERVICES SECTION

SERVICE test_service
IMAGE-ID alpine:latest
RESOURCE-LIMITS INVALID_FORMAT
END SERVICE",
    );

    assert!(error.contains("Error:"));
}

#[test]
fn test_invalid_volume_mapping_format() {
    let error = build_err(
        r#"DEPLOYMENT-ID INVALID_VOLUME_TEST
SERVICES SECTION

SERVICE test_service
IMAGE-ID alpine:latest
VOLUME-MAPPING "./source" INVALID_FORMAT "/destination"
END SERVICE"#,
    );

    assert!(error.contains("Error:"));
}

#[test]
#[cfg(unix)]
fn test_permission_denied_error() {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    let temp_dir = TempDir::new().expect("Failed to create temp directory");
    let ath_file = write_file(
        &temp_dir,
        "readonly.ath",
        include_str!("../fixtures/minimal_valid.ath"),
    );
    let readonly_dir = temp_dir.path().join("readonly");
    fs::create_dir(&readonly_dir).expect("Failed to create directory");
    fs::set_permissions(&readonly_dir, fs::Permissions::from_mode(0o444))
        .expect("Failed to set permissions");

    athena()
        .arg("build")
        .arg(&ath_file)
        .arg("-o")
        .arg(readonly_dir.join("docker-compose.yml"))
        .assert()
        .failure()
        .stderr(predicate::str::contains("Error:"))
        .stderr(
            predicate::str::contains("Check file permissions")
                .or(predicate::str::contains("Permission denied")),
        );
}

#[test]
fn test_validate_command_with_invalid_file() {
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
        .stderr(predicate::str::contains("Error:"))
        .stdout(predicate::str::contains("Athena file is valid").not());
}

#[test]
fn test_auto_detection_with_no_ath_files() {
    let temp_dir = TempDir::new().expect("Failed to create temp directory");

    // Magic mode - no arguments
    athena()
        .current_dir(&temp_dir)
        .assert()
        .failure()
        .stderr(predicate::str::contains("Error:"));
}

#[test]
fn test_multiple_ath_files_ambiguous() {
    let temp_dir = TempDir::new().expect("Failed to create temp directory");
    let content = include_str!("../fixtures/minimal_valid.ath");
    write_file(&temp_dir, "app1.ath", content);
    write_file(&temp_dir, "app2.ath", content);

    // Magic mode with multiple files may pick one or fail: only check it does not crash
    let _result = athena().current_dir(&temp_dir).assert();
}

#[test]
fn test_error_message_quality() {
    let error = build_err(
        r"DEPLOYMENT-ID ERROR_MESSAGE_TEST
SERVICES SECTION

SERVICE test_service
IMAGE-ID nginx:alpine
PORT-MAPPING 8080 INVALID 80
END SERVICE",
    );

    assert!(error.contains("Error:"));
    assert!(
        error.contains("syntax") || error.contains("Parse error"),
        "Error messages should be helpful: {error}"
    );
}

#[test]
fn test_verbose_error_output() {
    let temp_dir = TempDir::new().expect("Failed to create temp directory");
    let ath_file = write_file(
        &temp_dir,
        "verbose_error.ath",
        include_str!("../fixtures/invalid_syntax.ath"),
    );

    athena()
        .arg("--verbose")
        .arg("build")
        .arg(&ath_file)
        .assert()
        .failure()
        .stderr(predicate::str::contains("Error:"));
}

#[test]
fn test_port_conflict_detection() {
    let error = build_err(include_str!("../fixtures/port_conflicts.ath"));

    for expected in [
        "Port conflict detected",
        "8080",
        "app1",
        "app2",
        "Use different host ports",
    ] {
        assert!(error.contains(expected), "Missing '{expected}' in: {error}");
    }
}

#[test]
fn test_port_conflict_suggestions() {
    let error = build_err(
        r"DEPLOYMENT-ID test_suggestions

SERVICES SECTION

SERVICE service1
IMAGE-ID nginx:alpine
PORT-MAPPING 3000 TO 80
END SERVICE

SERVICE service2
IMAGE-ID apache:latest
PORT-MAPPING 3000 TO 8080
END SERVICE

SERVICE service3
IMAGE-ID httpd:alpine
PORT-MAPPING 3000 TO 8000
END SERVICE",
    );

    assert!(error.contains("Port conflict detected"));
    assert!(error.contains("3000"));
    assert!(error.contains("Use different host ports"));
}

#[test]
fn test_no_port_conflicts_different_ports() {
    build_yaml(
        r"DEPLOYMENT-ID test_no_conflicts

SERVICES SECTION

SERVICE app1
IMAGE-ID nginx:alpine
PORT-MAPPING 8080 TO 80
END SERVICE

SERVICE app2
IMAGE-ID httpd:alpine
PORT-MAPPING 8081 TO 8000
END SERVICE

SERVICE app3
IMAGE-ID apache:latest
PORT-MAPPING 9000 TO 80
END SERVICE",
    );
}

#[test]
fn test_port_conflict_with_mixed_mappings() {
    let error = build_err(
        r"DEPLOYMENT-ID test_mixed

SERVICES SECTION

SERVICE web
IMAGE-ID nginx:alpine
PORT-MAPPING 80 TO 80
PORT-MAPPING 443 TO 443
END SERVICE

SERVICE api
IMAGE-ID node:alpine
PORT-MAPPING 80 TO 3000
END SERVICE",
    );

    for expected in ["Port conflict detected", "80", "web", "api"] {
        assert!(error.contains(expected), "Missing '{expected}' in: {error}");
    }
}
