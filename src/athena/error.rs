use std::fmt;
use thiserror::Error;

pub type AthenaResult<T> = Result<T, AthenaError>;

#[derive(Error, Debug)]
#[allow(clippy::enum_variant_names)]
pub enum AthenaError {
    #[error("{0}")]
    ParseError(ParseError),

    #[error("IO error: {0}")]
    IoError(#[from] std::io::Error),

    #[error("YAML serialization error: {0}")]
    YamlError(#[from] serde_yaml::Error),

    #[error("Configuration error: {0}")]
    ConfigError(String),

    #[error("{0}")]
    ValidationError(ValidationError),
}

#[derive(Debug, Clone)]
pub struct ErrorLocation {
    pub line: usize,
    pub column: usize,
}

#[derive(Debug, Clone)]
pub struct ParseError {
    pub message: String,
    pub location: Option<ErrorLocation>,
    pub suggestion: Option<String>,
    pub file_content: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ValidationError {
    pub message: String,
    pub suggestion: Option<String>,
    pub related_services: Vec<String>,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(location) = &self.location {
            write!(
                f,
                "Parse error at line {}, column {}: {}",
                location.line, location.column, self.message
            )?;

            if let Some(content) = &self.file_content {
                if let Some(context_display) = self.format_context(content) {
                    write!(f, "\n{context_display}")?;
                }
            }
        } else {
            write!(f, "Parse error: {}", self.message)?;
        }

        if let Some(suggestion) = &self.suggestion {
            write!(f, "\n\nSuggestion: {suggestion}")?;
        }

        Ok(())
    }
}

impl fmt::Display for ValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Validation error: {}", self.message)?;

        if !self.related_services.is_empty() {
            write!(
                f,
                "\nAffected services: {}",
                self.related_services.join(", ")
            )?;
        }

        if let Some(suggestion) = &self.suggestion {
            write!(f, "\n\nSuggestion: {suggestion}")?;
        }

        Ok(())
    }
}

impl ParseError {
    #[must_use]
    pub fn new(message: String) -> Self {
        Self {
            message,
            location: None,
            suggestion: None,
            file_content: None,
        }
    }

    #[must_use]
    pub fn with_location(mut self, line: usize, column: usize) -> Self {
        self.location = Some(ErrorLocation { line, column });
        self
    }

    #[must_use]
    pub fn with_suggestion(mut self, suggestion: String) -> Self {
        self.suggestion = Some(suggestion);
        self
    }

    #[must_use]
    pub fn with_file_content(mut self, content: String) -> Self {
        self.file_content = Some(content);
        self
    }

    fn format_context(&self, content: &str) -> Option<String> {
        let location = self.location.as_ref()?;
        let line = content.lines().nth(location.line.checked_sub(1)?)?;
        let padding = " ".repeat(location.column.saturating_sub(1));
        Some(format!(
            "   |\n{:2} | {line}\n   | {padding}^ Error here",
            location.line
        ))
    }
}

impl ValidationError {
    #[must_use]
    pub fn new(message: String) -> Self {
        Self {
            message,
            suggestion: None,
            related_services: Vec::new(),
        }
    }

    #[must_use]
    pub fn with_suggestion(mut self, suggestion: String) -> Self {
        self.suggestion = Some(suggestion);
        self
    }

    #[must_use]
    pub fn with_services(mut self, services: Vec<String>) -> Self {
        self.related_services = services;
        self
    }

    #[must_use]
    pub fn service_reference(service: &str, dependency: &str, available: &[String]) -> Self {
        let message = format!("Service '{service}' depends on '{dependency}' which doesn't exist");

        let suggestion = format!(
            "Available services: {}. Check the service name in your DEPENDS-ON declaration",
            available.join(", ")
        );

        Self::new(message)
            .with_suggestion(suggestion)
            .with_services(vec![service.to_string(), dependency.to_string()])
    }

    #[must_use]
    pub fn circular_dependency(service: &str) -> Self {
        let message = format!("Circular dependency detected involving service '{service}'");

        let suggestion =
            "Check the DEPENDS-ON declarations in your .ath file and remove circular dependencies"
                .to_string();

        Self::new(message)
            .with_suggestion(suggestion)
            .with_services(vec![service.to_string()])
    }
}

impl AthenaError {
    pub fn config_error<T: Into<String>>(msg: T) -> Self {
        AthenaError::ConfigError(msg.into())
    }
}
