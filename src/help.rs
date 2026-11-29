//! Built-in usage guidance. Executable filter defaults are reused, and the
//! detailed manual is embedded at compile time for standalone distribution.

use crate::{defaults, geometry};
use std::fmt::Write;

pub(crate) const SHORT_ABOUT: &str =
    "Generate a text snapshot of directory trees and file contents.";

pub(crate) const LONG_ABOUT: &str = r#"oreuit collects a local project's directory tree and matching file contents into one plain-text report.
It works with source code, configuration files, and optionally 3D assets and robot descriptions.

The report contains two sections:
  1. ＜Directory Structure＞: the filtered directory trees.
  2. ＜File Contents＞: matching files in sorted order, with their source paths.

By default, scan the current directory and write summary.txt.
Add --include-3d to describe supported meshes/point clouds and preserve USD/URDF source.

Help levels:
  -h              Compact option list and quick-start commands.
  --help          All options, selection rules, defaults, and common workflows.
  --detail-help   This reference plus TOML examples, 3D fields, exit status, and troubleshooting.
All help is built into the binary and can be read without repository documentation."#;

pub(crate) const SHORT_AFTER_HELP: &str = r#"Quick start:
  oreuit -d . -o summary.txt
      Write a directory tree and selected file contents to summary.txt.
  oreuit -d assets --include-3d --3d-samples 3 -o assets.txt
      Include mesh/point-cloud summaries and USD/URDF source text.

Run `oreuit --help` for all options, filtering rules, defaults, and more examples.
Run `oreuit --detail-help` for the full built-in usage guide and troubleshooting."#;

const USAGE_RULES: &str = r#"Selection precedence (highest first):
  Before file selection, ignored directories and symbolic links are excluded.
  With file output, the output file and its hard-link aliases are also excluded.
  A filename whitelist cannot restore these entries.
  1. Whitelisted filenames are included.
  2. Ignored filenames are excluded if they were not whitelisted.
  3. Ignored extensions are excluded.
  4. If an extension allowlist is active, only those extensions and the built-in
     extensionless filenames are kept.
  5. If no extension allowlist is active (for example, an empty `whitelist.extensions`
     in a TOML config), all non-ignored extensions and all extensionless files are eligible.

Matching rules:
  - `--ignore-files` and `--whitelist-filenames` match basenames only, not relative paths.
  - `--ignore-dirs` and `blacklist.directories` match directory names only.
  - Extension strings are normalized: `rs`, `.rs`, and ` RS ` all mean `.rs`.
  - .json is not in the default allowlist; use -e +,.json to include it.

Output behavior:
  - Files larger than `--max-size` produce `[File size exceeds limit; skipped]`.
  - Ordinary text files with a NUL byte in the first 1024 bytes produce `[Binary file skipped]`.
  - oreuit reads UTF-8 first, then falls back to Shift_JIS for ordinary text.
  - If decoding still fails, oreuit emits `[Cannot decode file content]`.
  - In optional 3D mode, supported binary geometry is parsed before this NUL check.
  - The final report goes to --output (default summary.txt). Progress goes to stdout;
    warnings and errors go to stderr. --clipboard selects clipboard delivery instead.
  - --clipboard requires a binary built with --features clipboard. An unavailable
    clipboard is an error; no fallback output file is written.

Config mode:
  - `--config` replaces the filter-related CLI flags `--extensions`,
    `--ignore-extensions`, `--ignore-dirs`, `--ignore-files`, and `--whitelist-filenames`.
  - These options still work with `--config`: `--directory`, `--output`, `--max-size`,
    `--clipboard`, `--include-3d`, and `--3d-samples`.
  - `--generate-config` prints the built-in defaults as TOML to stdout and exits
    before directory validation, config loading, or scanning.
  - --detail-help prints its guide before --generate-config and any application work.

3D and robot files:
  - --include-3d enables mesh/point-cloud summaries and source-text descriptions.
  - --3d-samples defaults to 5 (0..=1000); 0 omits coordinate samples, not statistics.
  - OBJ, STL, PLY, PCD, and XYZ provide counts, finite-point bounds, and samples.
  - URDF and Xacro retain their full UTF-8 source, including link/joint/mesh references.
    They are also ordinary text targets by default without --include-3d.
  - USDA and ASCII USD retain authored source; external references are not loaded.
  - Native BLEND, USDC, USDZ, and compressed PCD are reported as unsupported.
  - 3D mode preserves explicit exclusions; filename whitelisting still wins.
    Only the implicit CLI .obj exclusion is relaxed. A generated TOML still excludes
    .obj: remove that entry to include OBJ in config mode.
  - Geometry output is a summary in authored coordinates, not a full asset conversion.

Common workflows:
  oreuit -d . -o summary.txt
      Summarize the current project; the output excludes itself on repeated runs.
  oreuit -d src,tests -e +,.json -o source.txt
      Scan two directories and add JSON to the default text formats.
  oreuit --generate-config > oreuit.toml
  oreuit --config oreuit.toml -d . -o configured.txt
      Create a filter template, edit it, then apply it.
  oreuit -d assets --include-3d --3d-samples 3 -o assets.txt
      Include meshes, point clouds, USD layers, and robot-description source.
  oreuit -d robots -e .urdf,.xacro -o robots.txt
      Collect robot-description source as ordinary text.
  oreuit -d assets --include-3d --3d-samples 0 --max-size 20971520 -o assets.txt
      Report geometry statistics without samples, with a 20 MiB per-file limit.
  oreuit --ignore-files Cargo.lock,summary.txt_example -o summary.txt
      Exclude these basenames throughout the scanned directories.

Built-in filter defaults:"#;

pub(crate) fn long_after_help() -> String {
    let mut text = USAGE_RULES.to_string();
    append_list(
        &mut text,
        "Default allowed extensions",
        defaults::ALLOWED_EXTENSIONS.split(','),
    );
    append_list(
        &mut text,
        "Default ignored extensions",
        defaults::IGNORED_EXTENSIONS.split(','),
    );
    append_list(
        &mut text,
        "Default ignored directories",
        defaults::IGNORED_DIRECTORIES.split(','),
    );
    append_list(
        &mut text,
        "Default whitelisted filenames",
        defaults::WHITELIST_FILENAMES.split(','),
    );
    append_list(
        &mut text,
        "Default extensionless filenames",
        defaults::EXTENSIONLESS_FILENAMES.iter().copied(),
    );
    append_list(
        &mut text,
        "Optional 3D extensions (including unsupported-format notices)",
        geometry::EXTENSIONS.iter().copied(),
    );
    text.push_str("\nRun `oreuit --detail-help` for configuration examples, exact 3D field meanings,\nexit status, and troubleshooting.\n");
    text
}

/// Wrap ASCII default lists for terminal reading without a second copy of values.
fn append_list<'a>(text: &mut String, title: &str, values: impl Iterator<Item = &'a str>) {
    write!(text, "\n\n{title}:\n  ").unwrap();
    let mut column = 2;
    for (index, value) in values.enumerate() {
        if index > 0 {
            text.push(',');
            column += 1;
            if column + 1 + value.len() > 80 {
                text.push_str("\n  ");
                column = 2;
            } else {
                text.push(' ');
                column += 1;
            }
        }
        text.push_str(value);
        column += value.len();
    }
    text.push('\n');
}

pub(crate) fn detailed_reference() -> String {
    let clipboard = if cfg!(feature = "clipboard") {
        "enabled"
    } else {
        "disabled"
    };
    format!("Detailed reference\n==================\n\nClipboard support in this binary: {clipboard}\n\n{}", include_str!("detail_help.txt"))
}
