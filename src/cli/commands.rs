use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::athena::dockerfile;
use crate::athena::generator::compose;
use crate::athena::parser::ast::{AthenaFile, Service};
use crate::athena::{generate_docker_compose, parse_athena_file, AthenaError, AthenaResult};
use crate::cli::args::Commands;
use crate::cli::utils::auto_detect_ath_file;

const DEFAULT_OUTPUT: &str = "docker-compose.yml";

/// Verbosity rule, the same for every command: by default print only the result line
/// (and `Auto-detected: <file>` when the file was guessed); `-v` adds the file read
/// and a project summary.
///
/// # Errors
///
/// Returns an error if the `.ath` file cannot be found, read, parsed or validated,
/// or if the output file cannot be written.
pub fn execute_command(command: Option<Commands>, verbose: bool) -> AthenaResult<()> {
    match command {
        // Magic command - no argument, auto-detect and build
        None => execute_build(None, None, false, verbose),
        Some(Commands::Build {
            input,
            output,
            check,
        }) => execute_build(input, output, check, verbose),
        Some(Commands::Validate { input }) => execute_validate(input, verbose),
        Some(Commands::Info {
            examples,
            directives,
        }) => {
            execute_info(examples, directives);
            Ok(())
        }
    }
}

fn execute_build(
    input: Option<PathBuf>,
    output: Option<PathBuf>,
    check: bool,
    verbose: bool,
) -> AthenaResult<()> {
    let athena_file = load_ath(input, verbose)?;
    let output_path = match output {
        Some(path) => path,
        // --check writes nothing, so the overwrite guard does not apply
        None if check => PathBuf::from(DEFAULT_OUTPUT),
        None => default_output()?,
    };
    let dockerfiles = read_dockerfiles(&output_path, &athena_file)?;
    let compose_yaml = generate_docker_compose(&athena_file, &dockerfiles)?;
    if check {
        return check_up_to_date(&output_path, &compose_yaml);
    }
    fs::write(&output_path, &compose_yaml).map_err(AthenaError::IoError)?;
    println!("Generated Compose file at: {}", output_path.display());
    Ok(())
}

/// `build --check`: fails if the file on disk is not exactly what `build` would write.
fn check_up_to_date(path: &Path, compose_yaml: &str) -> AthenaResult<()> {
    let existing = match fs::read_to_string(path) {
        Ok(content) => content,
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            return Err(AthenaError::config_error(format!(
                "{} does not exist. Run athena build (without --check) to create it.",
                path.display()
            )))
        }
        Err(e) => return Err(AthenaError::IoError(e)),
    };
    // A Windows checkout with core.autocrlf turns LF into CRLF: not a real difference
    if existing.replace("\r\n", "\n") != compose_yaml {
        return Err(AthenaError::config_error(format!(
            "{} is out of date or was edited by hand. Run athena build (without --check) \
             to regenerate it, and commit both files.",
            path.display()
        )));
    }
    println!("{} is up to date", path.display());
    Ok(())
}

/// Runs every check `build` runs, without writing anything.
fn execute_validate(input: Option<PathBuf>, verbose: bool) -> AthenaResult<()> {
    let athena_file = load_ath(input, verbose)?;
    let dockerfiles = read_dockerfiles(Path::new(DEFAULT_OUTPUT), &athena_file)?;
    compose::validate(&athena_file, &dockerfiles)?;
    println!("Athena file is valid");
    Ok(())
}

/// Finds (or takes) the `.ath` file and parses it; `verbose` prints what was read.
fn load_ath(input: Option<PathBuf>, verbose: bool) -> AthenaResult<AthenaFile> {
    let input = auto_detect_ath_file(input)?;
    if verbose {
        println!("Reading Athena file: {}", input.display());
    }
    let content = fs::read_to_string(&input).map_err(AthenaError::IoError)?;
    let athena_file = parse_athena_file(&content)?;
    if verbose {
        print_summary(&athena_file);
    }
    Ok(athena_file)
}

fn print_summary(athena_file: &AthenaFile) {
    let services = &athena_file.services.services;
    let project = athena_file.get_project_name();
    println!("Project {project}: {} services", services.len());
    for service in services {
        let image = service.image.as_deref().unwrap_or("no image");
        println!("  - {} ({image})", service.name);
    }
}

/// `docker-compose.yml`, unless it exists and was not written by Athena: never overwrite
/// a hand-written file without an explicit `-o`.
fn default_output() -> AthenaResult<PathBuf> {
    let path = PathBuf::from(DEFAULT_OUTPUT);
    match fs::read_to_string(&path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(path),
        Err(e) => Err(AthenaError::IoError(e)),
        Ok(existing) if existing.starts_with(compose::GENERATED_HEADER) => Ok(path),
        Ok(_) => Err(AthenaError::config_error(format!(
            "{DEFAULT_OUTPUT} already exists and was not generated by Athena, refusing to \
             overwrite it. Use -o <file> to write elsewhere, or delete {DEFAULT_OUTPUT} first."
        ))),
    }
}

/// The Dockerfiles Compose will build, by build directory: `build.context` is relative to
/// the compose file. Read only for services with BUILD-ARGS; a missing one skips the check.
fn read_dockerfiles(
    output: &Path,
    athena_file: &AthenaFile,
) -> AthenaResult<BTreeMap<String, String>> {
    let compose_dir = output.parent().unwrap_or(Path::new(""));
    let services = athena_file.services.services.iter();
    let with_args = services.filter(|s| s.build_args.is_some());
    let dirs: BTreeSet<&str> = with_args.map(Service::build_dir).collect();
    let mut dockerfiles = BTreeMap::new();
    for dir in dirs {
        let path = compose_dir.join(dir).join(dockerfile::DOCKERFILE);
        if let Some(content) = read_dockerfile(&path)? {
            dockerfiles.insert(dir.to_string(), content);
        }
    }
    Ok(dockerfiles)
}

fn read_dockerfile(path: &Path) -> AthenaResult<Option<String>> {
    match fs::read_to_string(path) {
        Ok(content) => Ok(Some(content)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(AthenaError::config_error(format!(
            "Cannot read {} to check BUILD-ARGS: {e}. Fix its permissions, or move it away \
             to skip the check.",
            path.display()
        ))),
    }
}

fn execute_info(examples: bool, directives: bool) {
    if examples {
        print!("{EXAMPLES}");
    } else if directives {
        print!("{DIRECTIVES}");
    } else {
        print!("{GENERAL_INFO}");
    }
}

const GENERAL_INFO: &str = "\
Athena DSL - Docker Compose Generator
=====================================

Athena uses a COBOL-inspired DSL to generate Docker Compose files.

Basic structure:
  DEPLOYMENT-ID project_name
  VERSION-ID 1.0.0

  ENVIRONMENT SECTION
  NETWORK-NAME project_network

  SERVICES SECTION
  SERVICE service_name
    IMAGE-ID image:tag
    PORT-MAPPING host_port TO container_port
    ENV-VARIABLE {{VARIABLE_NAME}}
    COMMAND \"command string\"
  END SERVICE

Use 'athena info --examples' to see complete examples
Use 'athena info --directives' to see all available directives
";

// The examples are real files: a test builds every file in examples/.
const EXAMPLES: &str = concat!(
    "Athena DSL Examples\n",
    "===================\n\n",
    "Example 1: Simple web application (examples/simple-webapp.ath)\n",
    "--------------------------------------------------------------\n",
    include_str!("../../examples/simple-webapp.ath"),
    "\n\nExample 2: Three-tier application (examples/three-tier.ath)\n",
    "-----------------------------------------------------------\n",
    include_str!("../../examples/three-tier.ath"),
    "\n",
);

const DIRECTIVES: &str = "\
Athena DSL Directives Reference
===============================

FILE STRUCTURE
  DEPLOYMENT-ID <name>     - Project identifier
  VERSION-ID <version>     - Project version (optional)

ENVIRONMENT SECTION
  NETWORK-NAME <name> [DRIVER BRIDGE|OVERLAY|HOST|NONE] [ATTACHABLE|ENCRYPTED|INGRESS TRUE|FALSE]
  VOLUME <name>            - Define named volume

SERVICE DIRECTIVES
  SERVICE <name> ... END SERVICE - Service definition block
  IMAGE-ID <image:tag>            - Docker image (none: built from ./Dockerfile)
  BUILD-ARGS KEY=\"value\" ...      - Build from ./Dockerfile with these ARGs
  BUILD-CONTEXT <dir>             - Build from <dir>/Dockerfile instead of ./Dockerfile
  PORT-MAPPING <host> TO <container> [(tcp|udp)] - Port mapping
  ENV-VARIABLE {{VAR_NAME}}       - Variable taken from the host environment
  ENV-VARIABLE \"NAME=value\"       - Literal variable
  COMMAND <command>               - Override container command
  VOLUME-MAPPING <host> TO <container> [(ro|rw|z|Z)] - Volume mount
  DEPENDS-ON <service>            - Service dependency
  HEALTH-CHECK <command>          - Health check command
  RESTART-POLICY (always|unless-stopped|on-failure|no)
  RESOURCE-LIMITS CPU <limit> MEMORY <limit> - Resource constraints

DOCKER SWARM DIRECTIVES
  REPLICAS <n>
  UPDATE-CONFIG [PARALLELISM <n>] [DELAY <time>] [FAILURE-ACTION CONTINUE|PAUSE|ROLLBACK]
                [MONITOR <time>] [MAX-FAILURE-RATIO <ratio>]
  SWARM-LABELS key=\"value\" ...

EXAMPLES
  PORT-MAPPING 8080 TO 80 (tcp)
  ENV-VARIABLE {{DATABASE_URL}}
  VOLUME-MAPPING \"./data\" TO \"/app/data\" (rw)
  RESOURCE-LIMITS CPU \"0.5\" MEMORY \"1G\"
";
