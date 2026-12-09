use crate::integration::common::{build_yaml, strings};

#[test]
fn test_network_configuration() {
    let parsed = build_yaml(
        r#"DEPLOYMENT-ID NETWORK_TEST
VERSION-ID 1.0.0

ENVIRONMENT SECTION
NETWORK-NAME custom_test_network

SERVICES SECTION

SERVICE test_service
IMAGE-ID alpine:latest
COMMAND "echo 'test'"
END SERVICE"#,
    );

    assert!(parsed["networks"]["custom_test_network"].is_mapping());
}

#[test]
fn test_service_dependencies() {
    let parsed = build_yaml(include_str!("../../fixtures/valid_simple.ath"));

    let database = &parsed["services"]["app"]["depends_on"]["database"];
    assert_eq!(database["condition"], "service_healthy");
}

const MIXED_DEPENDENCIES: &str = "DEPLOYMENT-ID DEPS
SERVICES SECTION
SERVICE db
IMAGE-ID postgres:15
END SERVICE
SERVICE queue
IMAGE-ID busybox
END SERVICE
SERVICE app
IMAGE-ID busybox
DEPENDS-ON queue
DEPENDS-ON db
END SERVICE";

/// One healthy dependency switches to the map form; the others only wait for startup.
#[test]
fn test_depends_on_waits_for_healthy_dependencies() {
    let parsed = build_yaml(MIXED_DEPENDENCIES);
    let depends_on = &parsed["services"]["app"]["depends_on"];
    assert_eq!(depends_on["db"]["condition"], "service_healthy");
    assert_eq!(depends_on["queue"]["condition"], "service_started");
}

/// `docker stack deploy` rejects conditions: a Swarm file keeps the plain list.
#[test]
fn test_swarm_depends_on_stays_a_list() {
    let overlay = "ENVIRONMENT SECTION\nNETWORK-NAME net DRIVER OVERLAY\nSERVICES SECTION";
    let swarm_files = [
        MIXED_DEPENDENCIES.replace("DEPENDS-ON queue", "REPLICAS 2\nDEPENDS-ON queue"),
        MIXED_DEPENDENCIES.replace("SERVICES SECTION", overlay),
    ];
    for swarm in swarm_files {
        let parsed = build_yaml(&swarm);
        assert_eq!(
            strings(&parsed["services"]["app"]["depends_on"]),
            ["queue", "db"]
        );
    }
}
