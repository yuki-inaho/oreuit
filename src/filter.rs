//! All file-selection precedence lives here and is shared by tree and contents.

use crate::{cli::Args, config::Config, defaults, geometry};
use std::{collections::HashSet, ffi::OsStr, path::Path};

pub(crate) struct FilterRules {
    allowed: HashSet<String>,
    ignore_exts: HashSet<String>,
    ignore_dirs: HashSet<String>,
    whitelist_filenames: HashSet<String>,
    ignore_files: HashSet<String>,
}

fn normalize_extension(value: &str) -> Option<String> {
    let value = value.trim().to_lowercase();
    if value.is_empty() {
        None
    } else if value.starts_with('.') {
        Some(value)
    } else {
        Some(format!(".{value}"))
    }
}

fn normalized_extensions<I, S>(values: I) -> HashSet<String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    values
        .into_iter()
        .filter_map(|value| normalize_extension(value.as_ref()))
        .collect()
}

fn names(value: &str) -> HashSet<String> {
    value
        .split(',')
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(String::from)
        .collect()
}

fn with_defaults(value: Option<&str>, defaults: &str) -> String {
    match value.map(str::trim).filter(|value| !value.is_empty()) {
        None => defaults.to_string(),
        Some(value) if value.starts_with("+,") => {
            format!("{defaults},{}", value.trim_start_matches("+,"))
        }
        Some(value) => value.to_string(),
    }
}

impl FilterRules {
    pub fn from_cli(args: &Args) -> Self {
        let allowed = with_defaults(args.extensions.as_deref(), defaults::ALLOWED_EXTENSIONS);
        let ignored_dirs =
            with_defaults(args.ignore_dirs.as_deref(), defaults::IGNORED_DIRECTORIES);
        let mut rules = Self {
            allowed: normalized_extensions(allowed.split(',')),
            ignore_exts: normalized_extensions(
                args.ignore_extensions
                    .as_deref()
                    .unwrap_or(defaults::IGNORED_EXTENSIONS)
                    .split(','),
            ),
            ignore_dirs: names(&ignored_dirs),
            whitelist_filenames: names(&args.whitelist_filenames),
            ignore_files: names(&args.ignore_files),
        };
        if args.include_3d {
            rules.include_3d();
            // OBJ is also a compiled-object suffix. Only the implicit CLI
            // exclusion is relaxed; an explicit exclusion remains authoritative.
            if args.ignore_extensions.is_none() {
                rules.ignore_exts.remove(".obj");
            }
        }
        rules
    }

    pub fn from_config(config: Config, include_3d: bool) -> Self {
        let mut rules = Self {
            allowed: normalized_extensions(config.whitelist.extensions),
            ignore_exts: normalized_extensions(config.blacklist.extensions),
            ignore_dirs: config.blacklist.directories.into_iter().collect(),
            whitelist_filenames: config.whitelist.files.into_iter().collect(),
            ignore_files: config.blacklist.files.into_iter().collect(),
        };
        if include_3d {
            rules.include_3d();
        }
        rules
    }

    fn include_3d(&mut self) {
        // Empty means unrestricted: adding entries must not narrow that contract.
        if !self.allowed.is_empty() {
            self.allowed
                .extend(geometry::EXTENSIONS.iter().map(|ext| (*ext).to_string()));
        }
    }

    pub fn ignores_directory(&self, name: &OsStr) -> bool {
        self.ignore_dirs.contains(name.to_string_lossy().as_ref())
    }

    pub fn includes_file(&self, path: &Path) -> bool {
        let Some(name) = path.file_name() else {
            return false;
        };
        let name = name.to_string_lossy();
        if self.whitelist_filenames.contains(name.as_ref()) {
            return true;
        }
        if self.ignore_files.contains(name.as_ref()) {
            return false;
        }
        match path.extension().and_then(OsStr::to_str) {
            Some(extension) => normalize_extension(extension).is_some_and(|extension| {
                !self.ignore_exts.contains(&extension)
                    && (self.allowed.is_empty() || self.allowed.contains(&extension))
            }),
            None => {
                self.allowed.is_empty()
                    || defaults::EXTENSIONLESS_FILENAMES.contains(&name.as_ref())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extension_spellings_share_one_normal_form() {
        let extensions = normalized_extensions([".rs", "rs", " RS ", ".PY", " py "]);
        assert_eq!(
            extensions,
            HashSet::from([".rs".to_string(), ".py".to_string()])
        );
    }

    #[test]
    fn filename_whitelist_overrides_all_file_exclusions() {
        let config: Config = toml::from_str("[whitelist]\nfiles=['image.png']\nextensions=['rs']\n[blacklist]\nfiles=['image.png']\nextensions=['png']").unwrap();
        let rules = FilterRules::from_config(config, false);
        assert!(rules.includes_file(Path::new("nested/image.png")));
        assert!(!rules.includes_file(Path::new("nested/other.png")));
    }
}
