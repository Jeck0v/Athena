use crate::integration::common::{build_err, build_yaml, strings};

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

const OVERLAY: &str = "ENVIRONMENT SECTION
NETWORK-NAME net DRIVER OVERLAY ATTACHABLE TRUE ENCRYPTED TRUE
NETWORK-NAME plain DRIVER OVERLAY ENCRYPTED FALSE INGRESS FALSE
SERVICES SECTION
SERVICE app
IMAGE-ID alpine
END SERVICE";

/// Compose has no `encrypted` key: the overlay driver option is the only valid spelling.
#[test]
fn test_encrypted_network_uses_driver_opts() {
    let parsed = build_yaml(OVERLAY);

    let net = &parsed["networks"]["net"];
    assert_eq!(net["driver_opts"]["encrypted"], "true");
    assert_eq!(net["attachable"], true);
    assert!(net.get("encrypted").is_none());
    // The option's presence encrypts, whatever its value: FALSE must write nothing
    assert!(parsed["networks"]["plain"].get("driver_opts").is_none());
}

#[test]
fn test_ingress_network_is_rejected() {
    let stderr = build_err(&OVERLAY.replace("INGRESS FALSE", "INGRESS TRUE"));

    assert!(stderr.contains("Network 'plain': INGRESS TRUE cannot be written"));
    assert!(stderr.contains("Remove INGRESS TRUE"));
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
