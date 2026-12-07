use crate::integration::common::build_yaml;

#[test]
fn test_basic_yaml_structure() {
    let parsed = build_yaml(include_str!("../../fixtures/minimal_valid.ath"));

    // Modern Compose format: no version field; networks section is optional
    let services = parsed["services"].as_mapping().expect("services mapping");
    if let Some(networks) = parsed.get("networks") {
        assert!(
            networks.is_mapping(),
            "Networks should be a mapping if present"
        );
    }
    assert_eq!(services.len(), 1, "Should have exactly 1 service");
    assert!(services.contains_key("minimal_service"));
}

#[test]
fn test_multi_service_structure() {
    let parsed = build_yaml(include_str!("../../fixtures/valid_simple.ath"));
    let services = parsed["services"].as_mapping().expect("services mapping");

    let expected_services = ["web", "app", "database"];
    assert_eq!(services.len(), expected_services.len());
    for name in expected_services {
        assert!(services.contains_key(name), "Should contain {name} service");
    }
}
