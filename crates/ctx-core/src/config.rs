use anyhow::{Context, Result};
use serde::Deserialize;
use std::path::Path;

pub const PATH: &str = ".ctx/config.toml";
pub const DEFAULT_BUDGET: u32 = 12_000;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Config {
    pub budget: u32,
    /// Test command(s) as argument lists, never passed through a shell. `{tests}` expands to
    /// the test files of the bundle, `{tests:.py}` to those with that suffix.
    pub test: Commands,
    pub test_timeout_s: u64,
    pub router: Router,
}

/// `["pytest", "{tests}"]` or a list of such lists.
#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
pub enum Commands {
    Many(Vec<Vec<String>>),
    One(Vec<String>),
}

impl Commands {
    pub fn list(&self) -> Vec<&[String]> {
        let all: Vec<&[String]> = match self {
            Commands::Many(m) => m.iter().map(Vec::as_slice).collect(),
            Commands::One(o) => vec![o],
        };
        all.into_iter().filter(|c| !c.is_empty()).collect()
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Router {
    pub small: String,
    pub medium: String,
    pub large: String,
}

impl Default for Router {
    fn default() -> Self {
        Router { small: "small".into(), medium: "medium".into(), large: "large".into() }
    }
}

impl Default for Config {
    fn default() -> Self {
        Config {
            budget: DEFAULT_BUDGET,
            test: Commands::Many(Vec::new()),
            test_timeout_s: 600,
            router: Router::default(),
        }
    }
}

impl Config {
    pub fn load(root: &Path) -> Result<Config> {
        match std::fs::read_to_string(root.join(PATH)) {
            Ok(s) => toml::from_str(&s).with_context(|| format!("invalid {PATH}")),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Config::default()),
            Err(e) => Err(e).with_context(|| format!("cannot read {PATH}")),
        }
    }
}
