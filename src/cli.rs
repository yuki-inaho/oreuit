//! Command-line syntax and user-facing help.
use crate::help;
use clap::{CommandFactory, Parser};
use std::io::{self, Write};

/// Tool to summarize directory structure and file contents
#[derive(Parser, Debug)]
#[clap(
    author,
    version,
    about = help::SHORT_ABOUT,
    long_about = help::LONG_ABOUT,
    after_help = help::SHORT_AFTER_HELP,
    after_long_help = help::long_after_help()
)]
pub(crate) struct Args {
    #[clap(
        short = 'd',
        long = "directory",
        default_value = ".",
        help = "Comma-separated directories to scan",
        long_help = "Comma-separated directories to scan.\n\nEach entry is trimmed before use.\nNon-existent paths and non-directory paths are skipped with a warning.\nIf every entry is invalid, oreuit prints an error and exits without generating output."
    )]
    pub directories: String,

    #[clap(
        short = 'e',
        long = "extensions",
        help = "Allowed extensions. `+,` adds to defaults; otherwise replaces them",
        long_help = "Allowed extensions, separated by commas.\n\nExamples:\n  --extensions .rs,.toml\n  --extensions +,.json,.vue\n\nRules:\n  - Prefix with `+,` to add to the built-in allowlist.\n  - Without `+,`, a non-empty list replaces the built-in allowlist.\n  - An empty or whitespace-only value restores the built-in allowlist.\n  - Extension strings are normalized, so `rs`, `.rs`, and ` RS ` are treated as `.rs`.\n  - If this option is omitted, oreuit uses the built-in allowlist.\n  - Extensionless files are controlled by a separate built-in rule and are not listed here.\n  - This option is ignored when `--config` is used."
    )]
    pub extensions: Option<String>,

    #[clap(
        short = 'i',
        long = "ignore-extensions",
        help = "Extensions to exclude after normalization",
        long_help = "Extensions to exclude after normalization.\n\nExamples:\n  --ignore-extensions .lock,.svg\n  --ignore-extensions ''\n\nRules:\n  - Values are normalized the same way as `--extensions`.\n  - The built-in ignore list is used by default.\n  - Passing an empty value disables extension-based excludes.\n  - Ignored extensions are still overridden by whitelisted filenames.\n  - This option is ignored when `--config` is used."
    )]
    pub ignore_extensions: Option<String>,

    #[clap(
        long = "ignore-files",
        default_value = "",
        help = "Basename-only file exclusions. Whitelist still wins",
        long_help = "Comma-separated filenames to ignore. Matching is by basename only, not by relative path.\n\nExamples:\n  --ignore-files Cargo.lock,summary.txt_example\n\nRules:\n  - This check runs before extension allowlisting.\n  - Whitelisted filenames still win over ignored filenames.\n  - This option is ignored when `--config` is used."
    )]
    pub ignore_files: String,

    #[clap(
        short = 'o',
        long = "output",
        default_value = "summary.txt",
        help = "Write the final report to this file",
        long_help = "Write the final report to this file.\n\nRules:\n  - The default output path is `summary.txt`.\n  - This option is ignored when `--generate-config` is used, because that mode writes TOML to stdout.\n  - This option is unused whenever `--clipboard` is selected, including on failure."
    )]
    pub output: String,

    #[clap(
        long = "max-size",
        default_value = "10485760",
        help = "Maximum file size to read, in bytes",
        long_help = "Maximum file size to read, in bytes.\n\nFiles larger than this limit are still listed in the report, but their content section becomes `[File size exceeds limit; skipped]`."
    )]
    pub max_size: u64,

    #[clap(
        short = 'c',
        long = "clipboard",
        help = "Copy the report to the clipboard instead of writing a file",
        long_help = "Copy the report to the clipboard instead of writing a file.\n\nRules:\n  - Requires a binary built with `--features clipboard`.\n  - On success, oreuit does not write `--output`.\n  - Without the feature, oreuit prints an explanatory error to stderr and does not write a file."
    )]
    pub clipboard: bool,

    #[clap(
        short = 'I',
        long = "ignore-dirs",
        help = "Directory-name exclusions. `+,` adds to defaults",
        long_help = "Directory names to ignore, separated by commas.\n\nExamples:\n  --ignore-dirs build\n  --ignore-dirs +,temp,.serena\n\nRules:\n  - Matching is by directory name only, not by relative path.\n  - Prefix with `+,` to add to the built-in ignore list.\n  - Without `+,`, a non-empty list replaces the built-in ignore list.\n  - An empty or whitespace-only value restores the built-in ignore list.\n  - Ignored directories are excluded from both tree output and file-content collection.\n  - This option is ignored when `--config` is used."
    )]
    pub ignore_dirs: Option<String>,

    #[clap(
        short = 'w',
        long = "whitelist-filenames",
        default_value = crate::defaults::WHITELIST_FILENAMES,
        help = "Basename-only files that are always included",
        long_help = "Comma-separated filenames to always include. Matching is by basename only, not by relative path.\n\nExamples:\n  --whitelist-filenames Dockerfile,Makefile,justfile\n\nRules:\n  - Whitelisted filenames are included even if their extension is not in the allowlist.\n  - Whitelisted filenames also override `--ignore-files`.\n  - Ignored directories still prevent traversal into that directory.\n  - This option is ignored when `--config` is used."
    )]
    pub whitelist_filenames: String,

    #[clap(
        long = "config",
        help = "Load whitelist/blacklist filters from a TOML file",
        long_help = "Load whitelist/blacklist filters from a TOML file.\n\nRules:\n  - `--config` replaces the filter-related CLI flags `--extensions`, `--ignore-extensions`, `--ignore-dirs`, `--ignore-files`, and `--whitelist-filenames`.\n  - `--directory`, `--output`, `--max-size`, `--clipboard`, `--include-3d`, and `--3d-samples` still apply.\n  - `whitelist.extensions` is normalized the same way as CLI extensions.\n  - `whitelist.files` and `blacklist.files` match basenames only.\n  - `blacklist.directories` matches directory names only.\n  - If `whitelist.extensions` is empty, oreuit does not apply an extension allowlist.\n  - Missing files and TOML parse errors are reported with different error messages."
    )]
    pub config: Option<String>,

    #[clap(
        long = "generate-config",
        help = "Print the built-in filter defaults as TOML and exit",
        long_help = "Print the built-in filter defaults as TOML to stdout and exit.\n\nRules:\n  - This happens before directory validation, config loading, scanning, output-file writing, or clipboard handling.\n  - --detail-help takes precedence if both flags are supplied.\n  - Use this to bootstrap a config file for `--config`."
    )]
    pub generate_config: bool,

    #[clap(
        long = "detail-help",
        help = "Print the full built-in usage guide and exit",
        long_help = "Print --help plus configuration examples, 3D format and field references, exit status, and troubleshooting.\n\nThe guide is embedded in this binary; no README, network access, input directory, or config file is needed.\nThis exits before --generate-config, scanning, output-file writing, or clipboard access.\nOther supplied arguments must still be syntactically valid."
    )]
    pub detail_help: bool,

    #[clap(
        long = "include-3d",
        help = "Include mesh, point-cloud, USD and URDF text representations",
        long_help = "Include 3D assets using bounded text descriptions.\n\nOBJ, STL, PLY, PCD and XYZ produce geometry statistics and coordinate samples.\nUSDA, ASCII USD, URDF and Xacro retain their source text.\nNative BLEND, USDC, USDZ and compressed PCD are reported as unsupported.\nExternal references are never opened and no modeling application is executed.\n3D mode preserves explicit exclusions; filename whitelisting still wins.\nOnly the implicit CLI .obj exclusion is relaxed.\nThis option also works with --config; config blacklists are respected."
    )]
    pub include_3d: bool,

    #[clap(
        long = "3d-samples",
        default_value = "5",
        value_parser = parse_sample_limit,
        requires = "include_3d",
        help = "Maximum coordinate samples per 3D asset (0..=1000)",
        long_help = "Maximum coordinate samples per 3D asset (0..=1000). Requires --include-3d.\n\nThe limit controls samples only; counts cover all parsed points and bounds cover all finite points.\nUse 0 for statistics without coordinate samples."
    )]
    pub three_d_samples: usize,
}

fn parse_sample_limit(value: &str) -> Result<usize, String> {
    let count = value
        .parse::<usize>()
        .map_err(|_| "expected an integer from 0 to 1000")?;
    if count > 1000 {
        return Err("expected an integer from 0 to 1000".to_string());
    }
    Ok(count)
}

/// Show the same option reference as --help followed by the embedded manual.
/// No application inputs or output destinations are accessed here.
pub(crate) fn print_detail_help() -> io::Result<()> {
    Args::command().print_long_help()?;
    writeln!(io::stdout().lock(), "\n{}", help::detailed_reference())
}
