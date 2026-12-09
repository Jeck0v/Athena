use crate::integration::common::{athena, build_yaml, write_file};
use pretty_assertions::assert_eq;
use std::fs;
use std::process::Output;
use tempfile::TempDir;

const BASIC: &str = include_str!("../fixtures/build_args_basic.ath");

/// Runs `athena build` in a tempdir holding `dockerfile` next to the default output.
fn build_with_dockerfile(temp_dir: &TempDir, dockerfile: &str, ath: &str) -> Output {
    write_file(temp_dir, "Dockerfile", dockerfile);
    let ath_file = write_file(temp_dir, "test.ath", ath);
    athena()
        .current_dir(temp_dir)
        .arg("build")
        .arg(&ath_file)
        .output()
        .expect("Failed to execute command")
}

#[test]
fn test_build_args_basic_cli() {
    let parsed = build_yaml(BASIC);

    let args = &parsed["services"]["api"]["build"]["args"];
    assert_eq!(args["NODE_ENV"], "production");
    assert_eq!(args["PORT"], "3000");
}

#[test]
fn test_build_args_with_dockerfile_validation_success() {
    let temp_dir = TempDir::new().expect("Failed to create temp directory");
    let dockerfile = r#"
FROM node:18-alpine

ARG NODE_ENV=production
ARG PORT=3000

WORKDIR /app
CMD ["npm", "start"]
    "#;

    let output = build_with_dockerfile(&temp_dir, dockerfile, BASIC);

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let yaml_content = fs::read_to_string(temp_dir.path().join("docker-compose.yml"))
        .expect("docker-compose.yml should be generated");
    assert!(yaml_content.contains("NODE_ENV: production"));
    assert!(yaml_content.contains("PORT: '3000'"));
}

#[test]
fn test_build_args_with_dockerfile_validation_failure() {
    let temp_dir = TempDir::new().expect("Failed to create temp directory");
    let dockerfile = r"
FROM node:18-alpine
ARG NODE_ENV=production
ARG PORT=3000
    ";

    let output = build_with_dockerfile(
        &temp_dir,
        dockerfile,
        include_str!("../fixtures/build_args_invalid.ath"),
    );

    assert!(
        !output.status.success(),
        "Should fail with invalid build args"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("BUILD-ARGS validation failed"));
    assert!(stderr.contains("INVALID_ARG"));
    assert!(stderr.contains("Available ARGs"));
}

#[test]
fn test_build_args_without_dockerfile_succeeds() {
    // No Dockerfile in the build directory: validation is skipped
    build_yaml(BASIC);
}

/// Compose resolves `build.context: .` from the compose file, so the Dockerfile next to
/// `-o` is the one checked, not the one in the current directory.
#[test]
fn test_build_args_checked_against_dockerfile_next_to_output() {
    let temp_dir = TempDir::new().expect("Failed to create temp directory");
    write_file(&temp_dir, "Dockerfile", "FROM node\nARG OTHER\n");
    fs::create_dir(temp_dir.path().join("out")).expect("Failed to create out/");
    // several pairs on one line, lowercase keyword: both declare an ARG
    write_file(
        &temp_dir,
        "out/Dockerfile",
        "FROM node\nARG NODE_ENV=dev OTHER=1\narg PORT\n",
    );
    let ath_file = write_file(&temp_dir, "test.ath", BASIC);

    athena()
        .current_dir(&temp_dir)
        .arg("build")
        .arg(&ath_file)
        .arg("-o")
        .arg(temp_dir.path().join("out").join("docker-compose.yml"))
        .assert()
        .success();
}

#[test]
fn test_unreadable_dockerfile_is_an_error() {
    let temp_dir = TempDir::new().expect("Failed to create temp directory");
    // a directory named Dockerfile exists but cannot be read as a file, on every OS
    fs::create_dir(temp_dir.path().join("Dockerfile")).expect("Failed to create dir");
    let ath_file = write_file(&temp_dir, "test.ath", BASIC);

    let output = athena()
        .current_dir(&temp_dir)
        .arg("build")
        .arg(&ath_file)
        .output()
        .expect("Failed to execute command");

    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("Cannot read") && stderr.contains("Dockerfile"),
        "{stderr}"
    );
}

#[test]
fn test_build_args_multiple_services() {
    let parsed = build_yaml(include_str!("../fixtures/build_args_multiple_services.ath"));
    let services = &parsed["services"];

    assert!(services["frontend"]["build"].get("args").is_some());
    assert!(services["api"]["build"].get("args").is_some());
    // database uses an image, not a build
    assert!(services["database"].get("build").is_none());
    assert_eq!(services["database"]["image"], "postgres:15");
}

#[test]
fn test_build_args_with_image_precedence() {
    let parsed = build_yaml(include_str!("../fixtures/build_args_with_image.ath"));
    let api = &parsed["services"]["api"];

    // BUILD-ARGS present: build takes precedence over image
    assert!(api.get("build").is_some());
    assert!(api.get("image").is_none());
    assert!(api["build"]["args"].get("NODE_ENV").is_some());
}

#[test]
fn test_build_args_complex_scenario() {
    let parsed = build_yaml(include_str!("../fixtures/build_args_complex.ath"));

    assert_eq!(parsed["name"], "build-args-complex");
    assert!(parsed["networks"].get("custom_network").is_some());
    let services = &parsed["services"];
    for name in ["web_server", "app", "redis", "cache"] {
        assert!(services.get(name).is_some(), "Should contain {name}");
    }
    let web_args = services["web_server"]["build"]["args"]
        .as_mapping()
        .expect("args");
    assert_eq!(web_args.len(), 3);
}

#[test]
fn test_validate_command_with_build_args() {
    let temp_dir = TempDir::new().expect("Failed to create temp directory");
    let test_file = write_file(&temp_dir, "test.ath", BASIC);

    athena()
        .arg("validate")
        .arg(&test_file)
        .current_dir(&temp_dir)
        .assert()
        .success();
}

#[test]
fn test_verbose_output_with_build_args() {
    let temp_dir = TempDir::new().expect("Failed to create temp directory");
    let test_file = write_file(&temp_dir, "test.ath", BASIC);

    let output = athena()
        .arg("--verbose")
        .arg("build")
        .arg(&test_file)
        .current_dir(&temp_dir)
        .output()
        .expect("Failed to execute command");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Reading Athena file"));
    assert!(stdout.contains("services"));
}

const SIMILARITY_ERROR_PARTS: [&str; 14] = [
    "Error:",
    "BUILD-ARGS validation failed",
    "Available ARGs",
    "api",
    // the typos, in the same error
    "NODEJS_VERSION",
    "NODE_ENVIRONMENT",
    // every declared ARG is listed
    "NODE_VERSION",
    "NODE_ENV",
    "API_PORT",
    "DATABASE_URL",
    "BUILD_VERSION",
    "APP_NAME",
    "Suggestion:",
    "correspond to ARG declarations",
];

#[test]
fn test_build_args_intelligent_similarity_suggestions() {
    let temp_dir = TempDir::new().expect("Failed to create temp directory");
    let dockerfile = include_str!("../fixtures/build_args_similarity.Dockerfile");
    let ath = include_str!("../fixtures/build_args_similarity.ath");
    let output = build_with_dockerfile(&temp_dir, dockerfile, ath);

    assert!(
        !output.status.success(),
        "Should fail with invalid build args"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    for expected in SIMILARITY_ERROR_PARTS {
        assert!(
            stderr.contains(expected),
            "Missing '{expected}' in:\n{stderr}"
        );
    }
}

const TWO_CONTEXTS: &str = "SERVICES SECTION
SERVICE api
IMAGE-ID myorg/api:1
BUILD-CONTEXT ./api
BUILD-ARGS PORT=\"3000\"
END SERVICE
SERVICE web
END SERVICE";

#[test]
fn test_build_context_sets_the_build_directory() {
    let parsed = build_yaml(TWO_CONTEXTS);

    let api = &parsed["services"]["api"];
    assert_eq!(api["build"]["context"], "./api");
    assert_eq!(api["build"]["dockerfile"], "Dockerfile");
    assert!(
        api.get("image").is_none(),
        "a build directive replaces IMAGE-ID"
    );
    assert_eq!(parsed["services"]["web"]["build"]["context"], ".");
}

#[test]
fn test_build_args_checked_against_the_build_context_dockerfile() {
    let temp_dir = TempDir::new().expect("Failed to create temp directory");
    fs::create_dir(temp_dir.path().join("api")).expect("Failed to create api/");
    write_file(&temp_dir, "api/Dockerfile", "FROM node:20\nARG NODE_ENV\n");

    // The root Dockerfile declares PORT: only api/Dockerfile must count
    let output = build_with_dockerfile(&temp_dir, "FROM node:20\nARG PORT\n", TWO_CONTEXTS);

    assert!(
        !output.status.success(),
        "PORT is not declared in api/Dockerfile"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("BUILD-ARG 'PORT' not found"), "{stderr}");
    assert!(
        stderr.contains("Available ARGs in Dockerfile: NODE_ENV"),
        "{stderr}"
    );
}
