use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone)]
pub struct AthenaFile {
    pub deployment: Option<DeploymentSection>,
    pub environment: Option<EnvironmentSection>,
    pub services: ServicesSection,
}

#[derive(Debug, Clone)]
pub struct DeploymentSection {
    pub deployment_id: String,
    pub version_id: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct EnvironmentSection {
    pub networks: Vec<NetworkDefinition>,
    pub volumes: Vec<VolumeDefinition>,
}

#[derive(Debug, Clone, Default)]
pub struct NetworkDefinition {
    pub name: String,
    pub driver: Option<NetworkDriver>,
    pub attachable: Option<bool>,
    pub encrypted: Option<bool>,
    pub ingress: Option<bool>,
}

// The DSL keywords and the Compose values are the variant names in lowercase: serde reads
// them (parser) and writes them (generator).
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NetworkDriver {
    #[default]
    Bridge,
    Overlay,
    Host,
    None,
}

#[derive(Debug, Clone)]
pub struct VolumeDefinition {
    pub name: String,
}

#[derive(Debug, Clone)]
pub struct ServicesSection {
    pub services: Vec<Service>,
}

#[derive(Debug, Clone)]
pub struct Service {
    pub name: String,
    pub image: Option<String>,
    pub ports: Vec<PortMapping>,
    pub environment: Vec<EnvironmentVariable>,
    pub command: Option<String>,
    pub volumes: Vec<VolumeMapping>,
    pub depends_on: Vec<String>,
    pub health_check: Option<String>,
    pub restart: Option<RestartPolicy>,
    pub resources: Option<ResourceLimits>,
    pub build_args: Option<BTreeMap<String, String>>,
    /// `BUILD-CONTEXT`: directory holding the Dockerfile, relative to the compose file.
    pub build_context: Option<String>,
    pub swarm_config: Option<SwarmConfig>,
}

#[derive(Debug, Clone)]
pub struct PortMapping {
    pub host_port: u16,
    pub container_port: u16,
    pub protocol: Protocol,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Protocol {
    Tcp,
    Udp,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EnvironmentVariable {
    Template(String), // {{VAR_NAME}}
    Literal(String),  // "actual value"
}

#[derive(Debug, Clone)]
pub struct VolumeMapping {
    pub host_path: String,
    pub container_path: String,
    pub options: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RestartPolicy {
    Always,
    UnlessStopped,
    OnFailure,
    No,
}

#[derive(Debug, Clone)]
pub struct ResourceLimits {
    pub cpu: String,
    pub memory: String,
}

#[derive(Debug, Clone)]
pub struct SwarmConfig {
    pub replicas: Option<u32>,
    pub update_config: Option<UpdateConfig>,
    pub labels: Option<BTreeMap<String, String>>,
}

#[derive(Debug, Clone, Default)]
pub struct UpdateConfig {
    pub parallelism: Option<u32>,
    pub delay: Option<String>,
    pub failure_action: Option<FailureAction>,
    pub monitor: Option<String>,
    pub max_failure_ratio: Option<f32>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FailureAction {
    Continue,
    Pause,
    Rollback,
}

impl Default for AthenaFile {
    fn default() -> Self {
        Self::new()
    }
}

impl AthenaFile {
    #[must_use]
    pub fn new() -> Self {
        Self {
            deployment: None,
            environment: None,
            services: ServicesSection {
                services: Vec::new(),
            },
        }
    }

    #[must_use]
    pub fn get_project_name(&self) -> String {
        self.deployment
            .as_ref()
            .map_or_else(|| "athena-project".to_string(), |d| d.deployment_id.clone())
    }

    #[must_use]
    pub fn get_network_name(&self) -> String {
        self.environment
            .as_ref()
            .and_then(|e| e.networks.first().map(|net| net.name.clone()))
            .unwrap_or_else(|| format!("{}_network", self.get_project_name().to_lowercase()))
    }
}

impl Service {
    #[must_use]
    pub fn new(name: String) -> Self {
        Self {
            name,
            image: None,
            ports: Vec::new(),
            environment: Vec::new(),
            command: None,
            volumes: Vec::new(),
            depends_on: Vec::new(),
            health_check: None,
            restart: None,
            resources: None,
            build_args: None,
            build_context: None,
            swarm_config: None,
        }
    }

    /// Built from a Dockerfile rather than pulled: no image, or a build directive.
    #[must_use]
    pub fn is_built(&self) -> bool {
        self.image.is_none() || self.build_args.is_some() || self.build_context.is_some()
    }

    /// Directory holding the Dockerfile, relative to the compose file.
    #[must_use]
    pub fn build_dir(&self) -> &str {
        self.build_context.as_deref().unwrap_or(".")
    }
}

impl Default for SwarmConfig {
    fn default() -> Self {
        Self::new()
    }
}

impl SwarmConfig {
    #[must_use]
    pub fn new() -> Self {
        Self {
            replicas: None,
            update_config: None,
            labels: None,
        }
    }
}
