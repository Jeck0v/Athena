use crate::integration::common::build_yaml;

#[test]
fn test_complex_microservices_structure() {
    let parsed = build_yaml(include_str!(
        "../../fixtures/valid_complex_microservices.ath"
    ));
    let services = parsed["services"].as_mapping().expect("services mapping");

    assert!(services.len() >= 3, "Should have at least 3 services");
    let key_services = ["api_gateway", "auth_service", "user_service"];
    assert!(
        key_services.iter().any(|name| services.contains_key(*name)),
        "Should find at least one key service in complex setup"
    );
}
