use crate::integration::common::{athena, build_yaml, write_file};
use tempfile::TempDir;

#[test]
fn test_single_line_comments() {
    let yaml = build_yaml(
        r#"
// This is a single-line comment
DEPLOYMENT-ID COMMENT_TEST

SERVICES SECTION

// Comment before service
SERVICE test_service
IMAGE-ID "nginx:alpine"  // Inline comment
PORT-MAPPING 80 TO 80    // Port comment
END SERVICE
// Comment after service
"#,
    );

    let service = &yaml["services"]["test_service"];
    assert!(service.is_mapping());
    assert_eq!(service["image"], "nginx:alpine");
    assert_eq!(service["ports"][0], "80:80");
}

#[test]
fn test_multi_line_comments() {
    let yaml = build_yaml(
        r#"
/*
 * Multi-line comment at the top
 * describing the configuration
 */
DEPLOYMENT-ID MULTILINE_TEST

SERVICES SECTION

SERVICE api
/*
 * This is the API service
 * that handles all requests
 */
IMAGE-ID "python:3.11"
PORT-MAPPING 8000 TO 8000
/*
 * Environment variables for the API
 */
ENV-VARIABLE {{API_KEY}}
END SERVICE
"#,
    );

    let api = &yaml["services"]["api"];
    assert!(api.is_mapping());
    assert_eq!(api["image"], "python:3.11");
    assert_eq!(api["ports"][0], "8000:8000");
    assert_eq!(api["environment"][0], "API_KEY=${API_KEY}");
}

#[test]
fn test_mixed_comments() {
    let yaml = build_yaml(include_str!("../../fixtures/mixed_comments.ath"));
    assert!(yaml["services"]["web"].is_mapping());
    assert!(yaml["services"]["api"].is_mapping());
    assert_eq!(yaml["services"]["web"]["depends_on"][0], "api");
    assert_eq!(yaml["services"]["api"]["restart"], "always");
    assert_eq!(yaml["networks"]["test_network"]["driver"], "bridge");
}

#[test]
fn test_comments_with_complex_content() {
    let yaml = build_yaml(include_str!("../../fixtures/comments_test.ath"));

    assert!(yaml["services"]["web"].is_mapping());
    assert!(yaml["services"]["api"].is_mapping());
    assert_eq!(yaml["services"]["web"]["depends_on"][0], "api");
    assert_eq!(yaml["services"]["web"]["restart"], "unless-stopped");
    assert_eq!(yaml["services"]["api"]["restart"], "always");
    assert_eq!(yaml["networks"]["comments_network"]["driver"], "bridge");
}

#[test]
fn test_comment_edge_cases() {
    let yaml = build_yaml(
        r#"
// Comment with special characters: !@#$%^&*()
DEPLOYMENT-ID EDGE_CASE_TEST

SERVICES SECTION

SERVICE test
// Comment with quotes: "hello" and 'world'
IMAGE-ID "nginx:alpine"
/* Comment with slashes and other symbols */
PORT-MAPPING 80 TO 80
END SERVICE

// Final comment with unicode: café, résumé, naïve
"#,
    );

    assert!(yaml["services"]["test"].is_mapping());
    assert_eq!(yaml["services"]["test"]["image"], "nginx:alpine");
}

#[test]
fn test_unclosed_comment_error() {
    let temp_dir = TempDir::new().expect("Failed to create temp directory");
    let ath_file = write_file(
        &temp_dir,
        "test.ath",
        r#"
DEPLOYMENT-ID BROKEN_TEST

SERVICES SECTION

SERVICE test
/* Unclosed comment
IMAGE-ID "nginx:alpine"
END SERVICE
"#,
    );

    let output = athena()
        .arg("validate")
        .arg(&ath_file)
        .output()
        .expect("Failed to execute command");

    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("Unclosed multi-line comment"));
    assert!(stderr.contains("Multi-line comments must be closed with '*/'"));
}
