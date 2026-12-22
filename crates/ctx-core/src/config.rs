use anyhow::{Context, Result};
use serde::Deserialize;
use std::path::Path;

pub const PATH: &str = ".ctx/config.toml";
pub const DEFAULT_BUDGET: u32 = 12_000;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Config {
    pub budget: u32,
    /// Test command as an argument list, never passed through a shell. `{tests}` expands to
    /// the test files of the bundle.
    pub test: Vec<String>,
    pub test_timeout_s: u64,
    pub router: Router,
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
        Config { budget: DEFAULT_BUDGET, test: Vec::new(), test_timeout_s: 600, router: Router::default() }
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
