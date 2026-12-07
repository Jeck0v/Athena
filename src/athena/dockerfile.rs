use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

/// File name Compose builds from (`build.dockerfile`), next to the compose file.
pub const DOCKERFILE: &str = "Dockerfile";

/// Names declared by `ARG` instructions. As in Docker, the keyword is case-insensitive
/// and one instruction may declare several `NAME[=value]` pairs.
fn arg_names(dockerfile: &str) -> BTreeSet<&str> {
    let instructions = dockerfile.lines().filter_map(arg_instruction);
    instructions.flat_map(parse_arg_line).collect()
}

/// The text after the keyword, if `line` is an `ARG` instruction.
fn arg_instruction(line: &str) -> Option<&str> {
    let (keyword, pairs) = line.trim().split_once(char::is_whitespace)?;
    keyword.eq_ignore_ascii_case("ARG").then_some(pairs)
}

/// Names of the `NAME[=value]` pairs of one `ARG` instruction.
/// shortcut: splits on whitespace, so a quoted default with spaces adds junk tokens
/// (invalid ones are dropped); parse quotes if a real Dockerfile trips on it.
fn parse_arg_line(pairs: &str) -> impl Iterator<Item = &str> {
    pairs
        .split_whitespace()
        .map(|pair| pair.split_once('=').map_or(pair, |(name, _)| name))
        .filter(|name| is_valid_arg_name(name))
}

/// Validate if an ARG name follows Docker conventions.
///
/// Docker ARG names must start with a letter or underscore and contain
/// only alphanumeric characters and underscores.
fn is_valid_arg_name(name: &str) -> bool {
    let mut chars = name.chars();

    match chars.next() {
        None => return false,
        Some(c) if !c.is_alphabetic() && c != '_' => return false,
        _ => {}
    }

    chars.all(|c| c.is_alphanumeric() || c == '_')
}

/// One message per BUILD-ARG that the Dockerfile does not declare.
#[must_use]
pub fn validate_build_args_against_dockerfile(
    build_args: &BTreeMap<String, String>,
    dockerfile: &str,
) -> Vec<String> {
    let declared = arg_names(dockerfile);
    let unknown = build_args
        .keys()
        .filter(|name| !declared.contains(name.as_str()));
    unknown
        .map(|name| unknown_arg_message(name, &declared))
        .collect()
}

fn unknown_arg_message(name: &str, declared: &BTreeSet<&str>) -> String {
    let mut message = format!("BUILD-ARG '{name}' not found in the {DOCKERFILE}");
    if !declared.is_empty() {
        let available: Vec<&str> = declared.iter().copied().collect();
        let _ = write!(
            message,
            "\nAvailable ARGs in {DOCKERFILE}: {}",
            available.join(", ")
        );
    }
    let similar = find_similar_arg_names(name, declared);
    if !similar.is_empty() {
        let _ = write!(message, "\nDid you mean: {}?", similar.join(", "));
    }
    message
}

/// Up to 3 declared names close to `target`, for suggestions.
fn find_similar_arg_names<'a>(target: &str, declared: &BTreeSet<&'a str>) -> Vec<&'a str> {
    let target = target.to_lowercase();
    let is_similar = |arg: &&str| {
        let arg = arg.to_lowercase();
        arg.contains(&target) || target.contains(&arg) || mostly_same_positions(&target, &arg)
    };
    declared
        .iter()
        .copied()
        .filter(is_similar)
        .take(3)
        .collect()
}

/// More than 60% of the positions of the longer string hold the same character in both.
fn mostly_same_positions(a: &str, b: &str) -> bool {
    let common = a.chars().zip(b.chars()).filter(|(ca, cb)| ca == cb).count();
    common * 5 > a.len().max(b.len()) * 3
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_arg_names() {
        let dockerfile = r#"
# This is a comment: ARG COMMENTED
FROM node:18

ARG NODE_ENV=production
ARG PORT=3000
ARG API_URL
arg lower
ARG A=1 B=2
# Another comment
ARG DEBUG="false"
RUN echo "ARG NOT_AN_ARG"
        "#;

        let expected = ["A", "API_URL", "B", "DEBUG", "NODE_ENV", "PORT", "lower"];
        assert_eq!(arg_names(dockerfile), BTreeSet::from(expected));
    }

    fn build_args(names: &[&str]) -> BTreeMap<String, String> {
        names
            .iter()
            .map(|n| ((*n).to_string(), "v".to_string()))
            .collect()
    }

    #[test]
    fn test_validate_build_args_success() {
        let dockerfile = "FROM node\nARG NODE_VERSION=18 BUILD_ENV\narg b";
        let args = build_args(&["NODE_VERSION", "BUILD_ENV", "b"]);
        assert_eq!(
            validate_build_args_against_dockerfile(&args, dockerfile),
            Vec::<String>::new()
        );
    }

    #[test]
    fn test_validate_build_args_with_warnings() {
        let args = build_args(&["NODE_VER", "UNKNOWN_ARG"]);
        let warnings = validate_build_args_against_dockerfile(&args, "ARG NODE_VERSION=18");
        assert_eq!(warnings.len(), 2);

        let warning_text = warnings.join(" ");
        assert!(warning_text.contains("NODE_VER"));
        assert!(warning_text.contains("UNKNOWN_ARG"));
        assert!(warning_text.contains("Did you mean: NODE_VERSION?"));
    }

    #[test]
    fn test_is_valid_arg_name() {
        assert!(is_valid_arg_name("NODE_VERSION"));
        assert!(is_valid_arg_name("API_URL"));
        assert!(is_valid_arg_name("_PRIVATE"));
        assert!(is_valid_arg_name("VERSION123"));

        assert!(!is_valid_arg_name(""));
        assert!(!is_valid_arg_name("123VERSION")); // Starts with number
        assert!(!is_valid_arg_name("API-URL")); // Contains hyphen
        assert!(!is_valid_arg_name("API.URL")); // Contains dot
    }

    #[test]
    fn test_mostly_same_positions() {
        assert!(!mostly_same_positions("", ""));
        assert!(!mostly_same_positions("", "abc"));
        assert!(mostly_same_positions("abc", "abc"));
        assert!(mostly_same_positions("abc", "axc")); // 2/3
        assert!(!mostly_same_positions("abcde", "abxyz")); // 2/5
        assert!(!mostly_same_positions("abc", "xyz"));
    }
}
