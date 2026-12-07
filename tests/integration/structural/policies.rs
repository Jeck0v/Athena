use crate::integration::common::build_yaml;

#[test]
fn test_restart_policies() {
    let parsed = build_yaml(
        r"DEPLOYMENT-ID RESTART_TEST
SERVICES SECTION

SERVICE always_service
IMAGE-ID postgres:15
RESTART-POLICY always
END SERVICE

SERVICE unless_stopped_service
IMAGE-ID nginx:alpine
RESTART-POLICY unless-stopped
END SERVICE",
    );

    let services = &parsed["services"];
    assert_eq!(services["always_service"]["restart"], "always");
    assert_eq!(
        services["unless_stopped_service"]["restart"],
        "unless-stopped"
    );
}

#[test]
fn test_health_checks() {
    let parsed = build_yaml(
        r#"DEPLOYMENT-ID HEALTH_TEST
SERVICES SECTION

SERVICE health_service
IMAGE-ID nginx:alpine
PORT-MAPPING 80 TO 80
HEALTH-CHECK "curl -f http://localhost:80/health || exit 1"
END SERVICE"#,
    );

    let healthcheck = &parsed["services"]["health_service"]["healthcheck"];
    assert!(
        healthcheck.is_mapping(),
        "Should have healthcheck configuration"
    );
    assert!(healthcheck["test"].is_string() || healthcheck["test"].is_sequence());
    assert!(healthcheck["interval"].is_string());
    assert!(healthcheck["timeout"].is_string());
    assert!(healthcheck["retries"].is_number());
}
