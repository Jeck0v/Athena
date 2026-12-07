use crate::integration::common::{build_text, build_yaml};
use serde_yaml::Value;

#[test]
fn test_yaml_validity() {
    let parsed = build_yaml(include_str!(
        "../../fixtures/valid_complex_microservices.ath"
    ));

    let re_serialized = serde_yaml::to_string(&parsed).expect("Should re-serialize YAML");
    let re_parsed: Value =
        serde_yaml::from_str(&re_serialized).expect("Re-serialized YAML should be valid");

    let count = |v: &Value| v["services"].as_mapping().map(serde_yaml::Mapping::len);
    assert!(re_parsed["services"].is_mapping());
    assert_eq!(
        count(&parsed),
        count(&re_parsed),
        "Service count should be preserved"
    );
}

/// Line indexes of the service keys (`  name:`) inside the top-level `services:` block.
fn service_key_lines(lines: &[&str]) -> Vec<usize> {
    let start = lines
        .iter()
        .position(|l| l.starts_with("services:"))
        .expect("services:");
    lines
        .iter()
        .enumerate()
        .skip(start + 1)
        .take_while(|(_, l)| l.starts_with(' ') || l.trim().is_empty())
        .filter(|(_, l)| l.starts_with("  ") && !l.starts_with("    ") && l.contains(':'))
        .map(|(i, _)| i)
        .collect()
}

#[test]
fn test_yaml_formatting_with_blank_lines() {
    // three services: web, app, database
    let yaml_content = build_text(include_str!("../../fixtures/valid_simple.ath"));
    let lines: Vec<&str> = yaml_content.lines().collect();
    let service_lines = service_key_lines(&lines);

    assert_eq!(
        service_lines.len(),
        3,
        "Should have exactly 3 service definitions"
    );
    for &line in service_lines.iter().skip(1) {
        assert!(
            lines[line - 1].trim().is_empty(),
            "No blank line before line {}",
            line + 1
        );
    }
    for key in ["services:", "  web:", "  app:", "  database:"] {
        assert!(yaml_content.contains(key), "Should contain {key}");
    }
}

#[test]
fn test_output_ends_with_single_newline() {
    let yaml = build_text(
        r"DEPLOYMENT-ID NEWLINE_TEST
SERVICES SECTION
SERVICE web
IMAGE-ID nginx:alpine
END SERVICE",
    );
    assert!(yaml.ends_with('\n') && !yaml.ends_with("\n\n"), "{yaml:?}");
}
