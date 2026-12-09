use pest::iterators::{Pair, Pairs};
use pest::Parser;
use pest_derive::Parser;
use serde::de::value::StrDeserializer;
use serde::de::{DeserializeOwned, IntoDeserializer};
use std::collections::BTreeMap;

use super::ast::{
    AthenaFile, DeploymentSection, EnvironmentSection, EnvironmentVariable, NetworkDefinition,
    PortMapping, Protocol, ResourceLimits, RestartPolicy, Service, ServicesSection, SwarmConfig,
    UpdateConfig, VolumeDefinition, VolumeMapping,
};
use crate::athena::error::{AthenaError, AthenaResult, ParseError};

#[derive(Parser)]
#[grammar = "athena/parser/grammar.pest"]
pub struct AthenaParser;

/// The AST of a `.ath` file.
///
/// # Errors
///
/// A `ParseError` with line, column and a suggestion when the input does not match the
/// grammar or a value is out of range.
pub fn parse_athena_file(input: &str) -> AthenaResult<AthenaFile> {
    // Windows editors and PowerShell 5.1 `Out-File -Encoding UTF8` start files with a BOM
    let input = input.strip_prefix('\u{feff}').unwrap_or(input);
    let mut pairs = AthenaParser::parse(Rule::athena_file, input)
        .map_err(|e| AthenaError::ParseError(describe_pest_error(&e, input)))?;
    let mut athena_file = AthenaFile::new();
    for section in next_inner(&mut pairs, "file")?.into_inner() {
        match section.as_rule() {
            Rule::deployment_section => {
                athena_file.deployment = Some(parse_deployment_section(section)?);
            }
            Rule::environment_section => {
                athena_file.environment = Some(parse_environment_section(section)?);
            }
            Rule::services_section => athena_file.services = parse_services_section(section)?,
            Rule::EOI => {}
            rule => return Err(unexpected(rule)),
        }
    }
    Ok(athena_file)
}

fn parse_err(message: impl Into<String>) -> AthenaError {
    AthenaError::ParseError(ParseError::new(message.into()))
}

/// A rule the grammar allows here but the parser does not handle: a parser bug.
fn unexpected(rule: Rule) -> AthenaError {
    parse_err(format!("Unexpected grammar rule {rule:?}"))
}

/// The next inner pair. The grammar guarantees it: a missing one is a parser bug.
fn next_inner<'a>(pairs: &mut Pairs<'a, Rule>, what: &str) -> AthenaResult<Pair<'a, Rule>> {
    pairs
        .next()
        .ok_or_else(|| parse_err(format!("Missing {what}")))
}

/// The text of a directive's single value pair (`DEPLOYMENT-ID <id>`, `DEPENDS-ON <name>`).
fn first_inner_str(pair: Pair<Rule>) -> AthenaResult<String> {
    Ok(next_inner(&mut pair.into_inner(), "value")?
        .as_str()
        .to_string())
}

/// `DEPLOYMENT-ID <id>` then an optional `VERSION-ID <version>`.
fn parse_deployment_section(pair: Pair<Rule>) -> AthenaResult<DeploymentSection> {
    let mut inner = pair.into_inner();
    Ok(DeploymentSection {
        deployment_id: first_inner_str(next_inner(&mut inner, "deployment ID")?)?,
        version_id: inner.next().map(first_inner_str).transpose()?,
    })
}

fn parse_environment_section(
    pair: pest::iterators::Pair<Rule>,
) -> AthenaResult<EnvironmentSection> {
    let mut section = EnvironmentSection::default();
    // every inner pair is an `environment_item` wrapping one directive
    for item in pair
        .into_inner()
        .flat_map(pest::iterators::Pair::into_inner)
    {
        match item.as_rule() {
            Rule::network_name => section.networks.push(parse_network_definition(item)?),
            Rule::volume_def => section.volumes.push(parse_volume_definition(item)?),
            rule => return Err(unexpected(rule)),
        }
    }
    Ok(section)
}

fn parse_volume_definition(pair: pest::iterators::Pair<Rule>) -> AthenaResult<VolumeDefinition> {
    let name = next_inner(&mut pair.into_inner(), "volume name")?;
    Ok(VolumeDefinition {
        name: name.as_str().to_string(),
    })
}

/// `NETWORK-NAME <name>` then its options.
fn parse_network_definition(pair: Pair<Rule>) -> AthenaResult<NetworkDefinition> {
    let mut inner = pair.into_inner();
    let name = next_inner(&mut inner, "network name")?.as_str().to_string();
    let mut network = NetworkDefinition {
        name,
        ..NetworkDefinition::default()
    };
    for option in inner {
        set_network_option(&mut network, option)?;
    }
    Ok(network)
}

/// One named grammar rule per option, each wrapping its value.
fn set_network_option(network: &mut NetworkDefinition, option: Pair<Rule>) -> AthenaResult<()> {
    let rule = option.as_rule();
    let value = next_inner(&mut option.into_inner(), "NETWORK-NAME option value")?;
    let flag = value.as_str() == "TRUE";
    match rule {
        Rule::driver_option => network.driver = Some(parse_keyword(&value)?),
        Rule::attachable_option => network.attachable = Some(flag),
        Rule::encrypted_option => network.encrypted = Some(flag),
        Rule::ingress_option => network.ingress = Some(flag),
        rule => return Err(unexpected(rule)),
    }
    Ok(())
}

fn parse_services_section(pair: pest::iterators::Pair<Rule>) -> AthenaResult<ServicesSection> {
    let mut services = Vec::new();

    for inner_pair in pair.into_inner() {
        if let Rule::service = inner_pair.as_rule() {
            services.push(parse_service(inner_pair)?);
        }
    }

    Ok(ServicesSection { services })
}

fn parse_service(pair: pest::iterators::Pair<Rule>) -> AthenaResult<Service> {
    let mut service_name = None;
    let mut service = Service::new(String::new());

    for inner_pair in pair.into_inner() {
        match inner_pair.as_rule() {
            Rule::service_name => {
                service_name = Some(inner_pair.as_str().to_string());
            }
            Rule::service_items => {
                for item_pair in inner_pair.into_inner() {
                    parse_service_item(item_pair, &mut service)?;
                }
            }
            _ => {}
        }
    }

    let service_name = service_name.ok_or_else(|| parse_err("Missing service name"))?;

    service.name = service_name;
    Ok(service)
}

/// A `service_item` wraps exactly one directive.
fn parse_service_item(pair: Pair<Rule>, service: &mut Service) -> AthenaResult<()> {
    let item = next_inner(&mut pair.into_inner(), "directive")?;
    let value = || first_inner_str(item.clone()).map(|v| clean_string_value(&v));
    match item.as_rule() {
        Rule::image_id => service.image = Some(value()?),
        Rule::command_line => service.command = Some(value()?),
        Rule::health_check => service.health_check = Some(value()?),
        Rule::depends_on => service.depends_on.push(value()?),
        Rule::port_mapping => service.ports.push(parse_port_mapping(item)?),
        Rule::env_variable => service.environment.push(parse_env_variable(item)?),
        Rule::volume_mapping => service.volumes.push(parse_volume_mapping(item)?),
        Rule::restart_policy => service.restart = Some(parse_restart_policy(item)?),
        Rule::resource_limits => service.resources = Some(parse_resource_limits(item)?),
        Rule::build_args => service.build_args = Some(parse_key_values(item)?),
        Rule::build_context => service.build_context = Some(value()?),
        _ => set_swarm_option(&mut service.swarm_config, item)?,
    }
    Ok(())
}

/// `REPLICAS`, `UPDATE-CONFIG` or `SWARM-LABELS`; any other rule is a parser bug.
fn set_swarm_option(swarm: &mut Option<SwarmConfig>, item: Pair<Rule>) -> AthenaResult<()> {
    let rule = item.as_rule();
    let swarm = swarm.get_or_insert_with(SwarmConfig::new);
    match rule {
        Rule::swarm_replicas => {
            let number = next_inner(&mut item.into_inner(), "replicas")?;
            swarm.replicas = Some(parse_u32_at(&number, "replicas")?);
        }
        Rule::swarm_update_config => swarm.update_config = Some(parse_update_config(item)?),
        Rule::swarm_labels => swarm.labels = Some(parse_key_values(item)?),
        rule => return Err(unexpected(rule)),
    }
    Ok(())
}

fn parse_port_mapping(pair: pest::iterators::Pair<Rule>) -> AthenaResult<PortMapping> {
    let mut inner = pair.into_inner();
    Ok(PortMapping {
        host_port: parse_port(&mut inner, "host port")?,
        container_port: parse_port(&mut inner, "container port")?,
        protocol: parse_protocol(inner.next())?,
    })
}

fn parse_port(pairs: &mut Pairs<Rule>, what: &str) -> AthenaResult<u16> {
    let number = next_inner(pairs, what)?.as_str();
    number
        .parse()
        .map_err(|_| parse_err(format!("Invalid {what} {number}: use at most 65535")))
}

/// `port_protocol` is optional: no pair means TCP, as in Docker.
fn parse_protocol(port_protocol: Option<Pair<Rule>>) -> AthenaResult<Protocol> {
    let Some(port_protocol) = port_protocol else {
        return Ok(Protocol::Tcp);
    };
    parse_keyword(&next_inner(&mut port_protocol.into_inner(), "protocol")?)
}

fn parse_env_variable(pair: pest::iterators::Pair<Rule>) -> AthenaResult<EnvironmentVariable> {
    let inner = next_inner(&mut pair.into_inner(), "environment variable")?;

    match inner.as_rule() {
        Rule::template_var => {
            let var_name = inner
                .as_str()
                .trim_start_matches("{{")
                .trim_end_matches("}}")
                .to_string();
            Ok(EnvironmentVariable::Template(var_name))
        }
        Rule::string_value => parse_env_literal(&inner),
        _ => Err(parse_err("Invalid environment variable")),
    }
}

/// A literal must be `NAME=value`: a bare value has no variable to assign it to.
fn parse_env_literal(pair: &pest::iterators::Pair<Rule>) -> AthenaResult<EnvironmentVariable> {
    let value = clean_string_value(pair.as_str());
    if value
        .split_once('=')
        .is_some_and(|(name, _)| !name.trim().is_empty())
    {
        return Ok(EnvironmentVariable::Literal(value));
    }
    let (line, column) = pair.line_col();
    Err(AthenaError::ParseError(
        ParseError::new(format!("ENV-VARIABLE \"{value}\" has no variable name"))
            .with_location(line, column)
            .with_suggestion(format!(
                "Use ENV-VARIABLE \"NAME={value}\" for a literal, or ENV-VARIABLE {{{{NAME}}}} \
                 to take the value from the host environment"
            )),
    ))
}

fn parse_volume_mapping(pair: pest::iterators::Pair<Rule>) -> AthenaResult<VolumeMapping> {
    let mut inner = pair.into_inner();
    let host_path = clean_string_value(next_inner(&mut inner, "host path")?.as_str());
    let container_path = clean_string_value(next_inner(&mut inner, "container path")?.as_str());
    let mut options = Vec::new();
    if let Some(options_pair) = inner.next() {
        if let Rule::volume_options = options_pair.as_rule() {
            for option_pair in options_pair.into_inner() {
                if let Rule::volume_option = option_pair.as_rule() {
                    options.push(option_pair.as_str().to_string());
                }
            }
        }
    }

    Ok(VolumeMapping {
        host_path,
        container_path,
        options,
    })
}

fn parse_restart_policy(pair: pest::iterators::Pair<Rule>) -> AthenaResult<RestartPolicy> {
    parse_keyword(&next_inner(&mut pair.into_inner(), "restart policy")?)
}

/// `CPU <value> MEMORY <value>`: the keywords are literals, only the two values are pairs.
fn parse_resource_limits(pair: pest::iterators::Pair<Rule>) -> AthenaResult<ResourceLimits> {
    let mut inner = pair.into_inner();
    let cpu = clean_string_value(next_inner(&mut inner, "CPU limit")?.as_str());
    let memory = clean_string_value(next_inner(&mut inner, "MEMORY limit")?.as_str());
    Ok(ResourceLimits { cpu, memory })
}

/// `KEY=value` pairs of `BUILD-ARGS` and `SWARM-LABELS` (the grammar requires at least one).
fn parse_key_values(pair: Pair<Rule>) -> AthenaResult<BTreeMap<String, String>> {
    let to_entry = |kv: Pair<Rule>| {
        let mut parts = kv.into_inner();
        let key = next_inner(&mut parts, "key")?.as_str().to_string();
        let value = clean_string_value(next_inner(&mut parts, "value")?.as_str());
        Ok((key, value))
    };
    pair.into_inner().map(to_entry).collect()
}

/// A grammar `number` as `u32`: digits only, so the only failure is overflow.
fn parse_u32_at(pair: &Pair<Rule>, what: &str) -> AthenaResult<u32> {
    let (line, column) = pair.line_col();
    pair.as_str().parse().map_err(|_| {
        AthenaError::ParseError(
            ParseError::new(format!("Invalid {what} number"))
                .with_location(line, column)
                .with_suggestion(format!("{what} is too large: use at most {}", u32::MAX)),
        )
    })
}

fn parse_update_config(pair: Pair<Rule>) -> AthenaResult<UpdateConfig> {
    let mut config = UpdateConfig::default();
    for option in pair.into_inner() {
        set_update_option(&mut config, option)?;
    }
    Ok(config)
}

/// One named grammar rule per option, each wrapping its value.
fn set_update_option(config: &mut UpdateConfig, option: Pair<Rule>) -> AthenaResult<()> {
    let rule = option.as_rule();
    let value = next_inner(&mut option.into_inner(), "UPDATE-CONFIG value")?;
    let text = value.as_str();
    match rule {
        Rule::parallelism_option => config.parallelism = Some(parse_u32_at(&value, "parallelism")?),
        Rule::delay_option => config.delay = Some(text.to_string()),
        Rule::failure_action_option => config.failure_action = Some(parse_keyword(&value)?),
        Rule::monitor_option => config.monitor = Some(text.to_string()),
        Rule::max_failure_ratio_option => {
            let ratio = text
                .parse()
                .map_err(|_| parse_err("Invalid max failure ratio"))?;
            config.max_failure_ratio = Some(ratio);
        }
        rule => return Err(unexpected(rule)),
    }
    Ok(())
}

/// A DSL keyword (`ROLLBACK`, `OVERLAY`, `unless-stopped`, `udp`) as the enum variant serde
/// names it: the enum's `rename_all` is the one mapping, used both ways.
fn parse_keyword<T: DeserializeOwned>(pair: &Pair<Rule>) -> AthenaResult<T> {
    let keyword = pair.as_str().to_lowercase();
    let deserializer: StrDeserializer<serde::de::value::Error> =
        keyword.as_str().into_deserializer();
    T::deserialize(deserializer).map_err(|e| parse_err(format!("'{}': {e}", pair.as_str())))
}

fn clean_string_value(input: &str) -> String {
    input
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .unwrap_or(input)
        .to_string()
}

/// Message and suggestion for the first expected rule found here, in this priority order.
/// Keyed on the rules pest actually reports: the innermost one that failed (`restart_value`),
/// not the directive (`restart_policy`), which pest never lists. `test_every_hint_is_reachable`.
const RULE_HINTS: &[(Rule, &str, &str)] = &[
    (
        Rule::athena_file,
        "Invalid file structure",
        "Expected DEPLOYMENT-ID followed by SERVICES SECTION",
    ),
    (
        Rule::service,
        "Expected service definition",
        "Service blocks must start with 'SERVICE <name>' and end with 'END SERVICE'",
    ),
    (
        Rule::identifier,
        "Missing or invalid name",
        "Names start with a letter or '_', then letters, digits, '_' or '-', \
         e.g., SERVICE backend",
    ),
    (
        Rule::template_var,
        "Invalid environment variable format",
        "Use ENV-VARIABLE {{VAR_NAME}} for templates or ENV-VARIABLE \"NAME=value\" for literals",
    ),
    (
        Rule::restart_value,
        "Invalid restart policy",
        "Valid restart policies: always, unless-stopped, on-failure, no",
    ),
    (
        Rule::kv_pair,
        "Missing KEY=\"value\" pair",
        "BUILD-ARGS and SWARM-LABELS take KEY=\"value\" pairs, e.g., BUILD-ARGS NODE_VERSION=\"20\"",
    ),
    (
        Rule::number,
        "Expected a number",
        "Ports, REPLICAS and PARALLELISM take digits only, e.g., PORT-MAPPING 8080 TO 80",
    ),
    (
        Rule::string_value,
        "Missing value",
        "Add a value after the directive; quote it if it contains spaces or is a keyword, \
         e.g., IMAGE-ID \"nginx:alpine\"",
    ),
];

/// Expected rules with no entry in `RULE_HINTS`: each adds one "Try: …" alternative.
const TRY_HINTS: &[(Rule, &str)] = &[
    (Rule::services_section, "Add SERVICES SECTION block"),
    (
        Rule::service_item,
        "a directive from 'athena info --directives', or END SERVICE to close the block",
    ),
];

const UNCLOSED_COMMENT: (&str, &str) = (
    "Unclosed multi-line comment",
    "Multi-line comments must be closed with '*/'. Each '/*' must have a matching '*/'",
);

const MISSING_END: (&str, &str) = (
    "Missing 'END SERVICE' statement",
    "Each SERVICE block must be closed with 'END SERVICE'",
);

/// The pest error as a message with location, file context and a suggestion.
fn describe_pest_error(error: &pest::error::Error<Rule>, input: &str) -> ParseError {
    use pest::error::{ErrorVariant, LineColLocation};

    let (LineColLocation::Pos((line, column)) | LineColLocation::Span((line, column), _)) =
        error.line_col;
    let (message, suggestion) = match &error.variant {
        ErrorVariant::ParsingError { positives, .. } => describe_expected(error, positives, input),
        ErrorVariant::CustomError { message } => (message.clone(), None),
    };
    ParseError::new(message)
        .with_location(line, column)
        .with_file_content(input.to_string())
        .with_suggestion(suggestion.unwrap_or_else(|| "Check the syntax in your .ath file".into()))
}

fn describe_expected(
    error: &pest::error::Error<Rule>,
    positives: &[Rule],
    input: &str,
) -> (String, Option<String>) {
    let hint = RULE_HINTS
        .iter()
        .find(|(rule, _, _)| positives.contains(rule));
    let hint = hint.map(|&(_, message, suggestion)| (message, suggestion));
    match hint.or_else(|| structural_hint(error, positives, input)) {
        Some((message, suggestion)) => (message.to_string(), Some(suggestion.to_string())),
        None => (error.variant.message().into_owned(), try_hint(positives)),
    }
}

/// Errors pest reports far from their cause: an unclosed comment, or a service block still
/// expecting a directive when the file ends (missing `END SERVICE`).
fn structural_hint(
    error: &pest::error::Error<Rule>,
    positives: &[Rule],
    input: &str,
) -> Option<(&'static str, &'static str)> {
    use pest::error::InputLocation;

    if input.contains("/*") && input.matches("/*").count() != input.matches("*/").count() {
        return Some(UNCLOSED_COMMENT);
    }
    let (InputLocation::Pos(at) | InputLocation::Span((at, _))) = error.location;
    let at_end = input.get(at..).is_some_and(|rest| rest.trim().is_empty());
    (at_end && positives.contains(&Rule::service_item)).then_some(MISSING_END)
}

fn try_hint(positives: &[Rule]) -> Option<String> {
    let hints: Vec<&str> = TRY_HINTS
        .iter()
        .filter(|(rule, _)| positives.contains(rule))
        .map(|(_, hint)| *hint)
        .collect();
    (!hints.is_empty()).then(|| format!("Try: {}", hints.join(" or ")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::athena::parser::ast::NetworkDriver;

    #[test]
    fn test_basic_parsing() {
        let input = r#"
            DEPLOYMENT-ID TEST_PROJECT
            VERSION-ID 1.0.0

            SERVICES SECTION

            SERVICE backend
            IMAGE-ID "python:3.11-slim"
            PORT-MAPPING 8000 TO 8000
            ENV-VARIABLE {{DATABASE_URL}}
            COMMAND "uvicorn app.main:app --host 0.0.0.0"
            END SERVICE
        "#;

        let athena_file = parse_athena_file(input).unwrap();
        assert!(athena_file.deployment.is_some());
        assert_eq!(athena_file.services.services.len(), 1);

        let service = &athena_file.services.services[0];
        assert_eq!(service.name, "backend");
        assert_eq!(service.image, Some("python:3.11-slim".to_string()));
        assert_eq!(service.ports.len(), 1);
        assert_eq!(service.environment.len(), 1);
    }

    /// One input per hint in `RULE_HINTS`, `TRY_HINTS` and `structural_hint`.
    const HINT_CASES: [(&str, &str); 12] = [
        ("", "Invalid file structure"),
        (
            "SERVICES SECTION\nSERVICE a\nEND SERVICE\nFOO",
            "Expected service definition",
        ),
        ("SERVICES SECTION\nSERVICE", "Missing or invalid name"),
        (
            "SERVICES SECTION\nSERVICE a\nENV-VARIABLE\nEND SERVICE",
            "environment variable",
        ),
        (
            "SERVICES SECTION\nSERVICE a\nRESTART-POLICY x\nEND SERVICE",
            "Invalid restart policy",
        ),
        (
            "SERVICES SECTION\nSERVICE a\nBUILD-ARGS\nEND SERVICE",
            "Missing KEY=",
        ),
        (
            "SERVICES SECTION\nSERVICE a\nREPLICAS -5\nEND SERVICE",
            "Expected a number",
        ),
        (
            "SERVICES SECTION\nSERVICE a\nIMAGE-ID\nEND SERVICE",
            "Missing value",
        ),
        (
            "SERVICES SECTION\nSERVICE a\nIMAGE-ID x\n// end",
            "Missing 'END SERVICE'",
        ),
        (
            "SERVICES SECTION\nSERVICE a\n/* open\nEND SERVICE",
            "Unclosed multi-line comment",
        ),
        ("DEPLOYMENT-ID X\nSERVICE a", "Add SERVICES SECTION"),
        (
            "SERVICES SECTION\nSERVICE a\nFOO\nEND SERVICE",
            "a directive from",
        ),
    ];

    #[test]
    fn test_utf8_bom_is_ignored() {
        let file = parse_athena_file("\u{feff}DEPLOYMENT-ID BOM\nSERVICES SECTION").unwrap();
        assert_eq!(file.get_project_name(), "BOM");
    }

    #[test]
    fn test_every_hint_is_reachable() {
        for (input, expected) in HINT_CASES {
            let error = parse_athena_file(input).unwrap_err().to_string();
            assert!(error.contains(expected), "{input:?} gave:\n{error}");
        }
    }

    #[test]
    fn test_resource_limits_parsing() {
        let input = r#"RESOURCE-LIMITS CPU "0.5" MEMORY "512M""#;
        let pair = AthenaParser::parse(Rule::resource_limits, input)
            .expect("grammar should accept resource limits")
            .next()
            .expect("one resource_limits pair");

        let limits = parse_resource_limits(pair).expect("valid resource limits");

        assert_eq!(limits.cpu, "0.5");
        assert_eq!(limits.memory, "512M");
    }

    #[test]
    fn test_build_args_parsing() {
        let input = r#"
            DEPLOYMENT-ID TEST_PROJECT
            
            SERVICES SECTION
            
            SERVICE api
            BUILD-ARGS BUILD_ENV="production" NODE_VERSION="20"
            ENV-VARIABLE {{API_KEY}}
            END SERVICE
        "#;

        let athena_file = parse_athena_file(input).unwrap();
        assert_eq!(athena_file.services.services.len(), 1);

        let service = &athena_file.services.services[0];
        assert_eq!(service.name, "api");
        assert!(service.build_args.is_some());

        let build_args = service.build_args.as_ref().unwrap();
        assert_eq!(build_args.get("BUILD_ENV"), Some(&"production".to_string()));
        assert_eq!(build_args.get("NODE_VERSION"), Some(&"20".to_string()));
        assert_eq!(build_args.len(), 2);
    }

    fn key_values(rule: Rule, input: &str) -> BTreeMap<String, String> {
        let pair = AthenaParser::parse(rule, input)
            .expect("grammar should accept the pairs")
            .next()
            .expect("one pair");
        parse_key_values(pair).expect("valid pairs")
    }

    #[test]
    fn test_key_values_for_build_args_and_swarm_labels() {
        let expected = BTreeMap::from([
            ("DEBUG".to_string(), "false".to_string()),
            ("ENV".to_string(), "prod".to_string()),
            ("VERSION".to_string(), "1.2.3".to_string()),
        ]);
        let pairs = r#"ENV="prod" VERSION="1.2.3" DEBUG=false"#;
        let build_args = key_values(Rule::build_args, &format!("BUILD-ARGS {pairs}"));
        let labels = key_values(Rule::swarm_labels, &format!("SWARM-LABELS {pairs}"));
        assert_eq!(build_args, expected);
        assert_eq!(labels, expected);
    }

    #[test]
    fn test_keywords_map_to_serde_variant_names() {
        let input = "NETWORK-NAME net DRIVER OVERLAY ATTACHABLE TRUE";
        let pair = AthenaParser::parse(Rule::network_name, input)
            .expect("grammar should accept the network")
            .next()
            .expect("one network_name pair");
        let network = parse_network_definition(pair).expect("valid network");
        assert!(matches!(network.driver, Some(NetworkDriver::Overlay)));
        assert_eq!(network.attachable, Some(true));
        assert_eq!(network.encrypted, None);
    }
}
