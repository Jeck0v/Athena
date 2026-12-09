use crate::integration::common::{build_err, build_yaml, strings};

const VOLUMES: &str = "ENVIRONMENT SECTION
VOLUME db_data
SERVICES SECTION
SERVICE db
IMAGE-ID postgres:16
VOLUME-MAPPING db_data TO /var/lib/postgresql/data
VOLUME-MAPPING ./init TO /docker-entrypoint-initdb.d (ro)
VOLUME-MAPPING /etc/localtime TO /etc/localtime (ro)
END SERVICE";

#[test]
fn test_declared_named_volume_and_host_paths_build() {
    let parsed = build_yaml(VOLUMES);

    assert!(parsed["volumes"]["db_data"].is_mapping());
    let volumes = strings(&parsed["services"]["db"]["volumes"]);
    assert!(volumes.contains(&"db_data:/var/lib/postgresql/data"));
}

/// Compose refuses a named volume missing from the top-level `volumes:`
#[test]
fn test_undeclared_named_volume_is_rejected() {
    let stderr = build_err(&VOLUMES.replace("VOLUME db_data\n", ""));

    assert!(stderr.contains("Service 'db' mounts the named volume 'db_data'"));
    assert!(stderr.contains("Add 'VOLUME db_data' to the ENVIRONMENT SECTION"));
}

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
