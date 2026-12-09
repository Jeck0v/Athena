use crate::athena::dockerfile;
use crate::athena::parser::ast::{
    EnvironmentVariable, FailureAction, PortMapping, Protocol, ResourceLimits, RestartPolicy,
    Service, SwarmConfig, UpdateConfig, VolumeMapping,
};
use indexmap::IndexMap;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

/// Restart policy and healthcheck timing of a service type.
#[derive(Debug, Clone)]
pub struct ServiceDefaults {
    pub restart_policy: RestartPolicy,
    pub health_check_interval: &'static str,
    pub health_check_timeout: &'static str,
    pub health_check_retries: u32,
    pub health_check_start_period: &'static str,
}

/// One entry of the Compose `services:` map.
#[derive(Debug, Serialize)]
pub struct ComposeService {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub build: Option<BuildConfig>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ports: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub environment: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub volumes: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub depends_on: Option<DependsOn>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub healthcheck: Option<HealthCheck>,
    pub restart: RestartPolicy,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deploy: Option<Deploy>,
    pub networks: Vec<String>,
    pub labels: BTreeMap<String, String>,
}

/// `depends_on`: a list only orders startup; the map form also waits for healthchecks.
#[derive(Debug, Serialize)]
#[serde(untagged)]
pub enum DependsOn {
    Names(Vec<String>),
    Conditions(IndexMap<String, DependencyCondition>),
}

#[derive(Debug, Serialize)]
pub struct DependencyCondition {
    pub condition: Condition,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Condition {
    ServiceStarted,
    ServiceHealthy,
}

#[derive(Debug, Serialize)]
pub struct BuildConfig {
    pub context: &'static str,
    pub dockerfile: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub args: Option<BTreeMap<String, String>>,
}

#[derive(Debug, Serialize)]
pub struct HealthCheck {
    pub test: Vec<String>,
    pub interval: String,
    pub timeout: String,
    pub retries: u32,
    pub start_period: String,
}

#[derive(Debug, Serialize)]
pub struct Deploy {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resources: Option<Resources>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub restart_policy: Option<SwarmRestartPolicy>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub replicas: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub update_config: Option<SwarmUpdateConfig>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub labels: Option<BTreeMap<String, String>>,
}

#[derive(Debug, Serialize)]
pub struct Resources {
    pub limits: ResourceSpec,
}

#[derive(Debug, Serialize)]
pub struct ResourceSpec {
    pub cpus: String,
    pub memory: String,
}

#[derive(Debug, Serialize)]
pub struct SwarmRestartPolicy {
    pub condition: String,
    pub delay: String,
    pub max_attempts: u32,
    pub window: String,
}

#[derive(Debug, Serialize)]
pub struct SwarmUpdateConfig {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parallelism: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub delay: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub failure_action: Option<FailureAction>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub monitor: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_failure_ratio: Option<f32>,
}

/// Service type detected from the image; drives restart policy and healthcheck timing.
#[derive(Debug, PartialEq, Clone, Copy)]
pub enum ServiceType {
    WebApp,
    Database,
    Cache,
    Proxy,
    Generic,
}

impl ServiceType {
    /// Restart policy and healthcheck timing for this type.
    #[must_use]
    pub fn defaults(self) -> ServiceDefaults {
        let (restart_policy, (interval, timeout, retries, start_period)) = match self {
            Self::Database => (RestartPolicy::Always, ("10s", "5s", 5, "60s")),
            Self::Cache => (RestartPolicy::Always, ("15s", "3s", 3, "20s")),
            Self::Proxy => (RestartPolicy::Always, ("20s", "5s", 3, "30s")),
            Self::WebApp | Self::Generic => {
                (RestartPolicy::UnlessStopped, ("30s", "10s", 3, "40s"))
            }
        };
        ServiceDefaults {
            restart_policy,
            health_check_interval: interval,
            health_check_timeout: timeout,
            health_check_retries: retries,
            health_check_start_period: start_period,
        }
    }
}

const MONGO_PING: &str = "mongosh --quiet --eval 'db.adminCommand({ping: 1})' \
                          || mongo --quiet --eval 'db.adminCommand({ping: 1})'";

/// The single place to teach Athena an image: exact base name, type, and readiness probe.
/// Probes use only a tool the official image ships; web apps and proxies get none
/// (their health URL and tools are unknown).
const KNOWN_IMAGES: &[(&str, ServiceType, Option<&str>)] = &[
    (
        "postgres",
        ServiceType::Database,
        Some("pg_isready -U $${POSTGRES_USER:-postgres}"),
    ),
    (
        "mysql",
        ServiceType::Database,
        Some("mysqladmin ping -h localhost"),
    ),
    (
        "mariadb",
        ServiceType::Database,
        Some("mariadb-admin ping -h localhost"),
    ),
    ("mongo", ServiceType::Database, Some(MONGO_PING)),
    (
        "mongodb-community-server",
        ServiceType::Database,
        Some(MONGO_PING),
    ),
    ("redis", ServiceType::Cache, Some("redis-cli ping")),
    ("memcached", ServiceType::Cache, None),
    ("nginx", ServiceType::Proxy, None),
    ("httpd", ServiceType::Proxy, None),
    ("apache", ServiceType::Proxy, None),
    ("traefik", ServiceType::Proxy, None),
    ("haproxy", ServiceType::Proxy, None),
    ("node", ServiceType::WebApp, None),
    ("python", ServiceType::WebApp, None),
    ("php", ServiceType::WebApp, None),
    ("ruby", ServiceType::WebApp, None),
    ("golang", ServiceType::WebApp, None),
    ("openjdk", ServiceType::WebApp, None),
];

/// `docker.io/library/postgres:15` -> `postgres`, `ghcr.io/x/redis@sha256:..` -> `redis`.
fn base_name(image: &str) -> &str {
    let last = image.rsplit('/').next().unwrap_or(image);
    let last = last.split('@').next().unwrap_or(last);
    last.split(':').next().unwrap_or(last)
}

/// `KNOWN_IMAGES` entry whose name is exactly the service image's base name.
fn known_image(service: &Service) -> Option<(ServiceType, Option<&'static str>)> {
    let base = base_name(service.image.as_deref()?);
    let (_, kind, probe) = KNOWN_IMAGES
        .iter()
        .find(|(name, _, _)| name.eq_ignore_ascii_case(base))?;
    Some((*kind, *probe))
}

/// Type of a known image, `Generic` otherwise (including build-only services).
fn detect_service_type(service: &Service) -> ServiceType {
    known_image(service).map_or(ServiceType::Generic, |(kind, _)| kind)
}

/// The Compose service for `service`, with the defaults of its image type.
/// `healthy`: services with a healthcheck; a dependency among them gets `service_healthy`.
#[must_use]
pub fn compose_service(
    service: &Service,
    network_name: &str,
    project_name: &str,
    healthy: &BTreeSet<&str>,
) -> ComposeService {
    let service_type = detect_service_type(service);
    let defaults = service_type.defaults();

    ComposeService {
        // BUILD-ARGS means build: the image, if any, is not used
        image: service
            .image
            .clone()
            .filter(|_| service.build_args.is_none()),
        build: build_config(service),
        ports: convert_ports(&service.ports),
        environment: convert_environment(&service.environment),
        command: service.command.clone(),
        volumes: convert_volumes(&service.volumes),
        depends_on: convert_depends_on(&service.depends_on, healthy),
        healthcheck: convert_healthcheck(service, &defaults),
        restart: service.restart.unwrap_or(defaults.restart_policy),
        deploy: convert_deploy(service.resources.as_ref(), service.swarm_config.as_ref()),
        networks: vec![network_name.to_string()],
        labels: generate_labels(project_name, &service.name, service_type),
    }
}

/// Build from the Dockerfile when there is no image, or when BUILD-ARGS are given.
fn build_config(service: &Service) -> Option<BuildConfig> {
    if service.image.is_none() || service.build_args.is_some() {
        Some(BuildConfig {
            context: ".", // Compose resolves it from the compose file
            dockerfile: dockerfile::DOCKERFILE,
            args: service.build_args.clone(),
        })
    } else {
        None
    }
}

/// The map form as soon as one dependency is healthy: Compose cannot mix both forms.
fn convert_depends_on(dependencies: &[String], healthy: &BTreeSet<&str>) -> Option<DependsOn> {
    if dependencies.is_empty() {
        return None;
    }
    if !dependencies.iter().any(|d| healthy.contains(d.as_str())) {
        return Some(DependsOn::Names(dependencies.to_vec()));
    }
    let condition = |name: &String| {
        let condition = if healthy.contains(name.as_str()) {
            Condition::ServiceHealthy
        } else {
            Condition::ServiceStarted
        };
        (name.clone(), DependencyCondition { condition })
    };
    Some(DependsOn::Conditions(
        dependencies.iter().map(condition).collect(),
    ))
}

fn convert_ports(ports: &[PortMapping]) -> Option<Vec<String>> {
    if ports.is_empty() {
        return None;
    }

    let port_strings: Vec<String> = ports
        .iter()
        .map(|p| match p.protocol {
            Protocol::Tcp => format!("{}:{}", p.host_port, p.container_port),
            Protocol::Udp => format!("{}:{}/udp", p.host_port, p.container_port),
        })
        .collect();

    Some(port_strings)
}

fn convert_environment(env_vars: &[EnvironmentVariable]) -> Option<Vec<String>> {
    if env_vars.is_empty() {
        return None;
    }

    let entries = env_vars.iter().map(|env_var| match env_var {
        EnvironmentVariable::Template(name) => format!("{name}=${{{name}}}"),
        EnvironmentVariable::Literal(pair) => pair.clone(),
    });
    Some(entries.collect())
}

fn convert_volumes(volumes: &[VolumeMapping]) -> Option<Vec<String>> {
    if volumes.is_empty() {
        return None;
    }

    let volume_strings: Vec<String> = volumes
        .iter()
        .map(|v| {
            let mut volume_str = format!("{}:{}", v.host_path, v.container_path);
            if !v.options.is_empty() {
                volume_str.push(':');
                volume_str.push_str(&v.options.join(","));
            }
            volume_str
        })
        .collect();

    Some(volume_strings)
}

/// Explicit `HEALTH-CHECK` wins; otherwise only images with a known probe get one.
fn convert_healthcheck(service: &Service, defaults: &ServiceDefaults) -> Option<HealthCheck> {
    let cmd = service.health_check.clone().or_else(|| {
        let (_, probe) = known_image(service)?;
        probe.map(str::to_string)
    })?;
    Some(HealthCheck {
        test: vec!["CMD-SHELL".to_string(), cmd],
        interval: defaults.health_check_interval.to_string(),
        timeout: defaults.health_check_timeout.to_string(),
        retries: defaults.health_check_retries,
        start_period: defaults.health_check_start_period.to_string(),
    })
}

fn convert_deploy(
    resources: Option<&ResourceLimits>,
    swarm_config: Option<&SwarmConfig>,
) -> Option<Deploy> {
    if resources.is_none() && swarm_config.is_none() {
        return None;
    }
    // deploy.restart_policy only when Swarm features are active: in plain Compose mode,
    // the top-level `restart:` field is sufficient.
    let swarm = swarm_config
        .filter(|s| s.replicas.is_some() || s.update_config.is_some() || s.labels.is_some());
    Some(Deploy {
        resources: resources.map(|res| Resources {
            limits: ResourceSpec {
                cpus: res.cpu.clone(),
                memory: res.memory.clone(),
            },
        }),
        restart_policy: swarm.map(|_| swarm_restart_policy()),
        replicas: swarm.and_then(|s| s.replicas),
        update_config: swarm.and_then(|s| s.update_config.as_ref().map(convert_update_config)),
        labels: swarm.and_then(|s| s.labels.clone()),
    })
}

fn swarm_restart_policy() -> SwarmRestartPolicy {
    SwarmRestartPolicy {
        condition: "on-failure".to_string(),
        delay: "5s".to_string(),
        max_attempts: 3,
        window: "120s".to_string(),
    }
}

fn convert_update_config(config: &UpdateConfig) -> SwarmUpdateConfig {
    SwarmUpdateConfig {
        parallelism: config.parallelism,
        delay: config.delay.clone(),
        failure_action: config.failure_action,
        monitor: config.monitor.clone(),
        max_failure_ratio: config.max_failure_ratio,
    }
}

fn generate_labels(
    project_name: &str,
    service_name: &str,
    service_type: ServiceType,
) -> BTreeMap<String, String> {
    let mut labels = BTreeMap::new();
    labels.insert("athena.project".to_string(), project_name.to_string());
    labels.insert("athena.service".to_string(), service_name.to_string());
    labels.insert(
        "athena.type".to_string(),
        format!("{service_type:?}").to_lowercase(),
    );
    labels
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_service_type_detection_by_exact_base_name() {
        let cases = [
            ("postgres:15", ServiceType::Database),
            ("docker.io/library/postgres:15", ServiceType::Database),
            ("localhost:5000/postgres", ServiceType::Database),
            ("mongo:7", ServiceType::Database),
            ("ghcr.io/x/redis@sha256:abc123", ServiceType::Cache),
            ("nginx:alpine", ServiceType::Proxy),
            ("node:18-alpine", ServiceType::WebApp),
            ("golang:1.22", ServiceType::WebApp),
            // substrings of a known name no longer match
            (
                "prometheuscommunity/postgres-exporter",
                ServiceType::Generic,
            ),
            ("gogs/gogs", ServiceType::Generic),
            ("busybox", ServiceType::Generic),
        ];
        for (image, expected) in cases {
            assert_eq!(detect_service_type(&with_image(image)), expected, "{image}");
        }
    }

    fn with_image(image: &str) -> Service {
        let mut service = Service::new("svc".to_string());
        service.image = Some(image.to_string());
        service
    }

    #[test]
    fn test_compose_service_creation() {
        let mut service = Service::new("backend".to_string());
        service.image = Some("python:3.11-slim".to_string());
        service.ports.push(PortMapping {
            host_port: 8000,
            container_port: 8000,
            protocol: Protocol::Tcp,
        });

        let compose = compose_service(&service, "test_network", "test_project", &BTreeSet::new());

        assert_eq!(compose.image, Some("python:3.11-slim".to_string()));
        assert_eq!(compose.restart, RestartPolicy::UnlessStopped);
        assert_eq!(compose.networks, vec!["test_network"]);
        assert_eq!(compose.labels["athena.type"], "webapp");
        assert!(compose.ports.is_some());
    }

    /// Image, and a tool its auto healthcheck must use (`None`: no healthcheck).
    const HEALTHCHECK_CASES: [(&str, Option<&str>); 12] = [
        ("postgres:15", Some("pg_isready")),
        ("redis:7-alpine", Some("redis-cli ping")),
        ("mysql:8", Some("mysqladmin ping")),
        ("mariadb:11", Some("mariadb-admin ping")),
        ("mongodb/mongodb-community-server:7.0", Some("mongosh")),
        ("mongo:7", Some("mongosh")),
        ("docker.io/library/postgres:15", Some("pg_isready")),
        ("golang:1.22", None),
        ("prometheuscommunity/postgres-exporter", None),
        ("nginx:alpine", None),
        ("node:18-alpine", None),
        ("busybox", None),
    ];

    #[test]
    fn test_auto_healthcheck_only_for_known_databases() {
        for (image, expected) in HEALTHCHECK_CASES {
            let compose = compose_service(&with_image(image), "net", "proj", &BTreeSet::new());
            let cmd = compose
                .healthcheck
                .map_or_else(String::new, |h| h.test.join(" "));
            assert_eq!(cmd.is_empty(), expected.is_none(), "{image}");
            assert!(cmd.contains(expected.unwrap_or_default()), "{image}");
        }
    }

    #[test]
    fn test_build_args_service_creation() {
        let mut service = Service::new("api".to_string());
        let mut build_args = BTreeMap::new();
        build_args.insert("NODE_VERSION".to_string(), "20".to_string());
        build_args.insert("BUILD_ENV".to_string(), "production".to_string());
        service.build_args = Some(build_args.clone());

        let compose = compose_service(&service, "test_network", "test_project", &BTreeSet::new());

        // Should use build instead of image when build_args are provided
        assert!(compose.image.is_none());
        assert!(compose.build.is_some());

        let build_config = compose.build.unwrap();
        assert_eq!(build_config.context, ".");
        assert_eq!(build_config.dockerfile, "Dockerfile");
        assert_eq!(build_config.args, Some(build_args));
    }

    #[test]
    fn test_build_args_with_image_uses_build() {
        let mut service = Service::new("api".to_string());
        service.image = Some("node:18".to_string());

        let mut build_args = BTreeMap::new();
        build_args.insert("NODE_ENV".to_string(), "development".to_string());
        service.build_args = Some(build_args.clone());

        let compose = compose_service(&service, "test_network", "test_project", &BTreeSet::new());

        // Build args should take precedence over image
        assert!(compose.image.is_none());
        assert!(compose.build.is_some());

        let build_config = compose.build.unwrap();
        assert_eq!(build_config.args, Some(build_args));
    }
}
