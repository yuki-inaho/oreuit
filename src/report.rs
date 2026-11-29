//! Stable text layout, independent of filesystem traversal and filtering.

use crate::{
    content::{self, ContentOptions},
    scan::{Entry, Snapshot},
};

const SEPARATOR: &str =
    "--------------------------------------------------------------------------------";

pub(crate) fn render(snapshots: &[Snapshot], options: &ContentOptions) -> String {
    let mut trees = Vec::new();
    let mut contents = Vec::new();
    for snapshot in snapshots {
        let mut lines = vec![snapshot.name.clone()];
        render_entries(&snapshot.entries, "", &mut lines);
        trees.push(format!(
            "=== Tree for {} ===\n{}",
            snapshot.name,
            lines.join("\n")
        ));
        for file in &snapshot.files {
            let relative = file
                .strip_prefix(&snapshot.root)
                .unwrap_or(file)
                .to_string_lossy();
            contents.push(format!(
                "{SEPARATOR}\n{relative} (in {}):\n{SEPARATOR}\n{}",
                snapshot.name,
                content::read(file, options)
            ));
        }
    }
    format!(
        "＜Directory Structure＞\n\n{}\n\n＜File Contents＞\n\n{}",
        trees.join("\n\n"),
        contents.join("\n\n")
    )
}

fn render_entries(entries: &[Entry], prefix: &str, lines: &mut Vec<String>) {
    for (index, entry) in entries.iter().enumerate() {
        let last = index + 1 == entries.len();
        let connector = if last { "└── " } else { "├── " };
        lines.push(format!("{prefix}{connector}{}", entry.name));
        if let Some(children) = &entry.children {
            let prefix = format!("{prefix}{}", if last { "    " } else { "│   " });
            render_entries(children, &prefix, lines);
        }
    }
}
