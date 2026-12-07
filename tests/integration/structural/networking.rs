use crate::integration::common::build_yaml;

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

    let dependencies = parsed["services"]["app"]["depends_on"]
        .as_sequence()
        .expect("App should have dependencies");
    assert!(
        dependencies.iter().any(|d| d == "database"),
        "App service should depend on database service"
    );
}
