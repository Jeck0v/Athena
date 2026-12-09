use crate::integration::common::{athena, build_err, build_text, build_yaml, strings};
use pretty_assertions::assert_eq;
use serde_yaml::Value;
use std::fs;
use std::path::Path;
use tempfile::TempDir;

#[test]
fn test_simple_service_generation() {
    let parsed = build_yaml(include_str!("../fixtures/valid_simple.ath"));

    // Modern Docker Compose: no version field
    assert!(
        parsed["version"].is_null(),
        "Version field should not exist"
    );
    assert!(parsed["networks"]["simple_test_network"].is_mapping());

    let web = &parsed["services"]["web"];
    assert_eq!(web["image"], "nginx:alpine");
    assert!(web["ports"].is_sequence());
    assert!(web["environment"].is_sequence());
    assert!(web["healthcheck"].is_mapping());
    assert_eq!(web["restart"], "unless-stopped");

    let app = &parsed["services"]["app"];
    assert_eq!(app["image"], "python:3.11-slim");
    assert!(app["depends_on"].is_mapping(), "database has a healthcheck");
    assert!(app["command"].is_string());

    let database = &parsed["services"]["database"];
    assert_eq!(database["image"], "postgres:15");
    assert!(database["volumes"].is_sequence());
    assert_eq!(database["restart"], "always");
}

const MICROSERVICES: [&str; 12] = [
    "api_gateway",
    "auth_service",
    "user_service",
    "payment_service",
    "notification_service",
    "auth_db",
    "user_db",
    "payment_db",
    "redis",
    "elasticsearch",
    "rabbitmq",
    "monitoring",
];

#[test]
fn test_complex_microservices_generation() {
    let parsed = build_yaml(include_str!("../fixtures/valid_complex_microservices.ath"));
    let services = parsed["services"].as_mapping().expect("services mapping");
    for name in MICROSERVICES {
        assert!(services.contains_key(name), "Should contain {name} service");
    }

    let limits = &services["auth_service"]["deploy"]["resources"]["limits"];
    assert!(
        limits.is_mapping(),
        "Auth service should have resource limits"
    );
    assert!(limits["cpus"].is_string() || limits["cpus"].is_number());
    assert!(limits["memory"].is_string());

    let api_gateway = &services["api_gateway"];
    let dependencies = api_gateway["depends_on"].as_mapping();
    assert!(dependencies.expect("depends_on mapping").len() >= 3);
    assert!(strings(&api_gateway["ports"]).len() >= 2);
    assert!(services["elasticsearch"]["volumes"].is_sequence());
    assert!(parsed["networks"]["complex_microservices_network"].is_mapping());
}

#[test]
fn test_minimal_service_generation() {
    let parsed = build_yaml(include_str!("../fixtures/minimal_valid.ath"));

    let minimal_service = &parsed["services"]["minimal_service"];
    assert_eq!(minimal_service["image"], "alpine:latest");
    assert!(minimal_service["command"].is_string());
}

#[test]
fn test_environment_variable_generation() {
    let parsed = build_yaml(
        r#"DEPLOYMENT-ID ENV_VAR_TEST
VERSION-ID 1.0.0

ENVIRONMENT SECTION
NETWORK-NAME env_test_network

SERVICES SECTION

SERVICE test_service
IMAGE-ID alpine:latest
ENV-VARIABLE {{DATABASE_URL}}
ENV-VARIABLE {{API_KEY}}
ENV-VARIABLE {{SECRET_TOKEN}}
COMMAND "env"
END SERVICE"#,
    );

    let env_vars = strings(&parsed["services"]["test_service"]["environment"]);
    assert_eq!(env_vars.len(), 3);
    for name in ["DATABASE_URL", "API_KEY", "SECRET_TOKEN"] {
        assert!(env_vars.iter().any(|s| s.contains(name)), "Missing {name}");
    }
}

#[test]
fn test_port_mapping_generation() {
    let parsed = build_yaml(
        r"DEPLOYMENT-ID PORT_TEST
SERVICES SECTION

SERVICE multi_port_service
IMAGE-ID nginx:alpine
PORT-MAPPING 8080 TO 80
PORT-MAPPING 8443 TO 443
PORT-MAPPING 9090 TO 9090
END SERVICE",
    );

    let ports = strings(&parsed["services"]["multi_port_service"]["ports"]);
    assert_eq!(ports.len(), 3);
    assert!(ports.iter().any(|p| p.contains("8080:80")));
    assert!(ports.iter().any(|p| p.contains("8443:443")));
}

#[test]
fn test_port_mapping_protocol() {
    let parsed = build_yaml(
        r#"DEPLOYMENT-ID PROTOCOL_TEST
SERVICES SECTION

SERVICE dns
IMAGE-ID "coredns/coredns"
PORT-MAPPING 53 TO 53 (udp)
PORT-MAPPING 8080 TO 80 (tcp)
END SERVICE"#,
    );

    let ports = strings(&parsed["services"]["dns"]["ports"]);
    assert_eq!(ports, ["53:53/udp", "8080:80"]);
}

#[test]
fn test_same_host_port_tcp_and_udp_do_not_conflict() {
    let parsed = build_yaml(
        r#"DEPLOYMENT-ID PROTOCOL_TEST
SERVICES SECTION

SERVICE dns
IMAGE-ID "coredns/coredns"
PORT-MAPPING 53 TO 53 (tcp)
PORT-MAPPING 53 TO 53 (udp)
END SERVICE"#,
    );

    let ports = strings(&parsed["services"]["dns"]["ports"]);
    assert_eq!(ports, ["53:53", "53:53/udp"]);
}

#[test]
fn test_volume_mapping_generation() {
    let parsed = build_yaml(
        r#"DEPLOYMENT-ID VOLUME_TEST
ENVIRONMENT SECTION
VOLUME logs
SERVICES SECTION

SERVICE volume_service
IMAGE-ID postgres:15
VOLUME-MAPPING "./data" TO "/var/lib/postgresql/data"
VOLUME-MAPPING "./config" TO "/etc/postgresql" (ro)
VOLUME-MAPPING "logs" TO "/var/log" (rw)
END SERVICE"#,
    );

    let volumes = strings(&parsed["services"]["volume_service"]["volumes"]);
    let expected = [
        "./data:/var/lib/postgresql/data",
        "./config:/etc/postgresql:ro",
        "logs:/var/log:rw",
    ];
    assert_eq!(volumes, expected);
}

#[test]
fn test_health_check_generation() {
    let parsed = build_yaml(
        r#"DEPLOYMENT-ID HEALTH_TEST
SERVICES SECTION

SERVICE health_service
IMAGE-ID nginx:alpine
PORT-MAPPING 80 TO 80
HEALTH-CHECK "curl -f http://localhost:80/health || exit 1"
END SERVICE"#,
    );

    // `test` is either a string or a sequence like ["CMD-SHELL", "command"]
    let test = &parsed["services"]["health_service"]["healthcheck"]["test"];
    let test_cmd = match test {
        Value::String(cmd) => cmd.as_str(),
        Value::Sequence(_) => {
            let items = strings(test);
            *items.get(1).or(items.first()).expect("non-empty test")
        }
        other => panic!("Healthcheck should have a test command, got {other:?}"),
    };
    assert!(test_cmd.contains("curl") || test_cmd.contains("health"));
}

#[test]
fn test_output_is_identical_across_runs() {
    let content = r#"DEPLOYMENT-ID DETERMINISM_TEST
SERVICES SECTION

SERVICE api
BUILD-ARGS A="1" B="2" C="3" D="4" E="5" F="6" G="7"
END SERVICE"#;

    let first = build_text(content);
    assert!(!first.contains("athena.generated"), "No date label");
    assert!(!first.contains("# Generated:"), "No timestamp header");
    assert_eq!(first, build_text(content));
}

#[test]
fn test_no_automatic_healthcheck_for_web_images() {
    let parsed = build_yaml(
        r#"DEPLOYMENT-ID NO_HEALTHCHECK_TEST
SERVICES SECTION

SERVICE web
IMAGE-ID "nginx:alpine"
PORT-MAPPING 8080 TO 80
END SERVICE

SERVICE db
IMAGE-ID "postgres:15"
END SERVICE"#,
    );

    assert!(parsed["services"]["web"].get("healthcheck").is_none());
    let db_test = strings(&parsed["services"]["db"]["healthcheck"]["test"]);
    assert!(db_test.iter().any(|cmd| cmd.starts_with("pg_isready")));
}

#[test]
fn test_yaml_validity_and_formatting() {
    let parsed = build_yaml(include_str!("../fixtures/valid_complex_microservices.ath"));

    let re_serialized = serde_yaml::to_string(&parsed).expect("Should re-serialize YAML");
    let re_parsed: Value =
        serde_yaml::from_str(&re_serialized).expect("Re-serialized YAML should be valid");

    assert!(parsed["version"].is_null());
    assert!(re_parsed["version"].is_null());
    let count = |v: &Value| v["services"].as_mapping().map(serde_yaml::Mapping::len);
    assert_eq!(
        count(&parsed),
        count(&re_parsed),
        "Service count should be preserved"
    );
}

#[test]
fn test_generation_with_custom_network_names() {
    let parsed = build_yaml(
        r#"DEPLOYMENT-ID NETWORK_TEST
VERSION-ID 1.0.0

ENVIRONMENT SECTION
NETWORK-NAME custom_network_name

SERVICES SECTION

SERVICE test_service
IMAGE-ID alpine:latest
COMMAND "echo 'test'"
END SERVICE"#,
    );

    assert!(parsed["networks"]["custom_network_name"].is_mapping());
    // When the service lists its networks, the custom one must be among them
    if let Some(networks) = parsed["services"]["test_service"].get("networks") {
        assert!(strings(networks).contains(&"custom_network_name"));
    }
}

#[test]
fn test_port_conflict_prevention_in_generation() {
    let error = build_err(
        r"DEPLOYMENT-ID PORT_CONFLICT_TEST

SERVICES SECTION

SERVICE service1
IMAGE-ID nginx:alpine
PORT-MAPPING 8080 TO 80
END SERVICE

SERVICE service2
IMAGE-ID apache:latest
PORT-MAPPING 8080 TO 8000
END SERVICE",
    );

    assert!(error.contains("Port conflict detected"));
    assert!(error.contains("8080"));
}

#[test]
fn test_successful_generation_with_different_ports() {
    let parsed = build_yaml(
        r"DEPLOYMENT-ID NO_PORT_CONFLICT_TEST

SERVICES SECTION

SERVICE service1
IMAGE-ID nginx:alpine
PORT-MAPPING 8080 TO 80
END SERVICE

SERVICE service2
IMAGE-ID apache:latest
PORT-MAPPING 8081 TO 8000
END SERVICE",
    );

    let port1 = strings(&parsed["services"]["service1"]["ports"])[0];
    let port2 = strings(&parsed["services"]["service2"]["ports"])[0];
    assert!(port1.contains("8080"), "Service1 should use port 8080");
    assert!(port2.contains("8081"), "Service2 should use port 8081");
}

/// `athena info --examples` prints files from examples/: they must all build.
#[test]
fn test_every_example_builds() {
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples");
    let entries = fs::read_dir(examples).expect("examples/ should exist");
    let paths = entries.map(|entry| entry.expect("readable entry").path());
    for path in paths.filter(|p| p.extension().is_some_and(|ext| ext == "ath")) {
        let dir = TempDir::new().expect("Failed to create temp directory");
        athena()
            .arg("build")
            .arg(&path)
            .arg("-o")
            .arg(dir.path().join("docker-compose.yml"))
            .assert()
            .success();
    }
}

/// Uses every keyword once; tree-sitter-athena CI parses it too (`grammar-sync` job).
#[test]
fn test_full_syntax_fixture_builds() {
    let parsed = build_yaml(include_str!("../fixtures/full_syntax.ath"));
    let dns = &parsed["services"]["dns"];
    assert_eq!(strings(&dns["ports"]), ["53:53/udp", "53:53"]);
    assert_eq!(parsed["networks"]["isolated"]["driver"], "none");
}
