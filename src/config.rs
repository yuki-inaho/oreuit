//! TOML serialization is independent of directory traversal and report rendering.

use crate::defaults;
use serde::{Deserialize, Serialize};
use std::{error::Error, fs, path::Path};

#[derive(Debug, Deserialize, Serialize, Default)]
pub(crate) struct WhitelistConfig {
    #[serde(default)]
    pub extensions: Vec<String>,
    #[serde(default)]
    pub files: Vec<String>,
}

#[derive(Debug, Deserialize, Serialize, Default)]
pub(crate) struct BlacklistConfig {
    #[serde(default)]
    pub extensions: Vec<String>,
    #[serde(default)]
    pub files: Vec<String>,
    #[serde(default)]
    pub directories: Vec<String>,
}

#[derive(Debug, Deserialize, Serialize, Default)]
pub(crate) struct Config {
    #[serde(default)]
    pub whitelist: WhitelistConfig,
    #[serde(default)]
    pub blacklist: BlacklistConfig,
}

impl Config {
    pub fn from_defaults() -> Self {
        let split = |value: &str| value.split(',').map(String::from).collect::<Vec<_>>();
        let mut extensions = split(defaults::ALLOWED_EXTENSIONS);
        extensions.sort_unstable();
        let mut directories = split(defaults::IGNORED_DIRECTORIES);
        directories.sort_unstable();
        Self {
            whitelist: WhitelistConfig {
                extensions,
                files: split(defaults::WHITELIST_FILENAMES),
            },
            blacklist: BlacklistConfig {
                extensions: split(defaults::IGNORED_EXTENSIONS),
                files: Vec::new(),
                directories,
            },
        }
    }

    pub fn from_file(path: &Path) -> Result<Self, Box<dyn Error>> {
        let content = fs::read_to_string(path)
            .map_err(|error| format!("Config file not found or unreadable: {error}"))?;
        toml::from_str(&content).map_err(|error| format!("Config TOML parse error: {error}").into())
    }
}
