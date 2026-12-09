use crate::integration::common::{build_yaml, strings};

#[test]
fn test_service_configuration_structure() {
    let parsed = build_yaml(include_str!("../../fixtures/valid_simple.ath"));
    let services = &parsed["services"];

    let web = &services["web"];
    assert_eq!(web["image"], "nginx:alpine");
    assert!(web["ports"].is_sequence(), "Web service should have ports");
    // the fixture gives `web` ENV-VARIABLEs and a HEALTH-CHECK
    assert!(web["environment"].is_sequence());
    assert!(web["healthcheck"].is_mapping());
    assert_eq!(web["restart"], "unless-stopped");

    let app = &services["app"];
    assert_eq!(app["image"], "python:3.11-slim");
    assert!(app["depends_on"].is_mapping(), "database has a healthcheck");
    assert!(app["command"].is_string());

    let database = &services["database"];
    assert_eq!(database["image"], "postgres:15");
    assert!(database["volumes"].is_sequence());
    assert_eq!(database["restart"], "always");
}

/// An unquoted value may contain a keyword (`TO`, `END`) inside a word.
#[test]
fn test_unquoted_value_containing_keyword() {
    let parsed = build_yaml(
        r"DEPLOYMENT-ID KEYWORD_TEST
SERVICES SECTION
SERVICE tools
IMAGE-ID myrepo/TOOLS:ENDGAME
VOLUME-MAPPING ./TODO TO /data
END SERVICE",
    );
    let tools = &parsed["services"]["tools"];
    assert_eq!(tools["image"], "myrepo/TOOLS:ENDGAME");
    assert_eq!(strings(&tools["volumes"]), ["./TODO:/data"]);
}

#[test]
fn test_environment_variables() {
    let parsed = build_yaml(
        r#"DEPLOYMENT-ID ENV_TEST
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
    assert_eq!(
        env_vars.len(),
        3,
        "Should have exactly 3 environment variables"
    );
    for name in ["DATABASE_URL", "API_KEY", "SECRET_TOKEN"] {
        assert!(env_vars.iter().any(|s| s.contains(name)), "Missing {name}");
    }
}

#[test]
fn test_port_mappings() {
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
    assert!(ports.len() >= 3, "Should have at least 3 port mappings");
    assert!(ports.iter().any(|p| p.contains("8080") && p.contains("80")));
    assert!(ports
        .iter()
        .any(|p| p.contains("8443") && p.contains("443")));
}

#[test]
fn test_volume_mappings() {
    let parsed = build_yaml(
        r#"DEPLOYMENT-ID VOLUME_TEST
SERVICES SECTION

SERVICE volume_service
IMAGE-ID postgres:15
VOLUME-MAPPING "./data" TO "/var/lib/postgresql/data"
VOLUME-MAPPING "./config" TO "/etc/postgresql" (ro)
VOLUME-MAPPING "logs" TO "/var/log" (rw)
END SERVICE"#,
    );

    let volumes = strings(&parsed["services"]["volume_service"]["volumes"]);
    assert!(volumes.len() >= 3, "Should have at least 3 volume mappings");
    assert!(volumes
        .iter()
        .any(|v| v.contains("./data") && v.contains("/var/lib/postgresql/data")));
    assert!(volumes
        .iter()
        .any(|v| v.contains("./config") && v.contains("/etc/postgresql")));
}
