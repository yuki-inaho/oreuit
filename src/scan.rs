//! Collect one ordered snapshot. Neither symbolic links nor excluded directories
//! are traversed, so the tree and content list always describe the same entries.

use crate::filter::FilterRules;
use std::{
    fs,
    path::{Path, PathBuf},
};

pub(crate) struct Entry {
    pub name: String,
    pub children: Option<Vec<Entry>>,
}

pub(crate) struct Snapshot {
    pub root: PathBuf,
    pub name: String,
    pub entries: Vec<Entry>,
    pub files: Vec<PathBuf>,
    pub warnings: Vec<String>,
}

pub(crate) struct OutputIdentity {
    path: PathBuf,
    handle: Option<same_file::Handle>,
}

impl OutputIdentity {
    fn matches(&self, path: &Path) -> bool {
        fs::canonicalize(path).ok().as_ref() == Some(&self.path)
            || self.handle.as_ref().is_some_and(|output| {
                same_file::Handle::from_path(path).ok().as_ref() == Some(output)
            })
    }
}

/// Resolve an existing output (including a symbolic-link target), or its parent
/// when the file does not exist yet. The handle also excludes hard-link aliases.
pub(crate) fn output_identity(path: &Path) -> std::io::Result<OutputIdentity> {
    let resolved = match fs::canonicalize(path) {
        Ok(canonical) => canonical,
        Err(_) => {
            let absolute = std::env::current_dir()?.join(path);
            let parent = absolute.parent().unwrap_or(Path::new("."));
            fs::canonicalize(parent)?.join(absolute.file_name().unwrap_or_default())
        }
    };
    Ok(OutputIdentity {
        handle: same_file::Handle::from_path(&resolved).ok(),
        path: resolved,
    })
}

pub(crate) fn collect(
    root: &Path,
    rules: &FilterRules,
    output: Option<&OutputIdentity>,
) -> Snapshot {
    let name = root
        .file_name()
        .and_then(|name| name.to_str())
        .map(String::from)
        .unwrap_or_else(|| root.to_string_lossy().into_owned());
    let mut snapshot = Snapshot {
        root: root.to_path_buf(),
        name,
        entries: Vec::new(),
        files: Vec::new(),
        warnings: Vec::new(),
    };
    snapshot.entries = visit(
        root,
        rules,
        output,
        &mut snapshot.files,
        &mut snapshot.warnings,
    );
    snapshot.files.sort();
    snapshot
}

fn visit(
    path: &Path,
    rules: &FilterRules,
    output: Option<&OutputIdentity>,
    files: &mut Vec<PathBuf>,
    warnings: &mut Vec<String>,
) -> Vec<Entry> {
    let iterator = match fs::read_dir(path) {
        Ok(iterator) => iterator,
        Err(error) => {
            warnings.push(format!(
                "Cannot read directory '{}': {error}",
                path.display()
            ));
            return Vec::new();
        }
    };
    let mut entries = Vec::new();
    for entry in iterator {
        match entry {
            Ok(entry) => entries.push(entry),
            Err(error) => warnings.push(format!(
                "Cannot read an entry in '{}': {error}",
                path.display()
            )),
        }
    }
    entries.sort_by_key(fs::DirEntry::file_name);
    let mut selected = Vec::new();
    for entry in entries {
        let kind = match entry.file_type() {
            Ok(kind) => kind,
            Err(error) => {
                warnings.push(format!(
                    "Cannot inspect '{}': {error}",
                    entry.path().display()
                ));
                continue;
            }
        };
        let name = entry.file_name();
        if kind.is_dir() && !rules.ignores_directory(&name) {
            let children = visit(&entry.path(), rules, output, files, warnings);
            selected.push(Entry {
                name: name.to_string_lossy().into_owned(),
                children: Some(children),
            });
        } else if kind.is_file() && rules.includes_file(&entry.path()) {
            if output.is_some_and(|excluded| excluded.matches(&entry.path())) {
                continue;
            }
            files.push(entry.path());
            selected.push(Entry {
                name: name.to_string_lossy().into_owned(),
                children: None,
            });
        }
    }
    selected
}
