//! Application orchestration and delivery; policies stay in their own modules.

use crate::{
    cli::Args, config::Config, content::ContentOptions, filter::FilterRules, report, scan,
};
use std::{
    error::Error,
    fs,
    path::{Path, PathBuf},
};

pub(crate) fn run(args: Args) -> Result<(), Box<dyn Error>> {
    if args.detail_help {
        crate::cli::print_detail_help()?;
        return Ok(());
    }
    if args.generate_config {
        println!("{}", toml::to_string_pretty(&Config::from_defaults())?);
        return Ok(());
    }
    let directories = valid_directories(&args.directories);
    if directories.is_empty() {
        return Err("No valid directories specified or found.".into());
    }
    let rules = match &args.config {
        Some(path) => {
            let config = Config::from_file(Path::new(path))
                .map_err(|error| format!("Failed to load config file '{path}': {error}"))?;
            FilterRules::from_config(config, args.include_3d)
        }
        None => FilterRules::from_cli(&args),
    };
    let output = if args.clipboard {
        None
    } else {
        Some(scan::output_identity(Path::new(&args.output))?)
    };
    let snapshots: Vec<_> = directories
        .iter()
        .map(|root| scan::collect(root, &rules, output.as_ref()))
        .collect();
    for snapshot in &snapshots {
        for warning in &snapshot.warnings {
            eprintln!("Warning: {warning}");
        }
    }
    let text = report::render(
        &snapshots,
        &ContentOptions {
            max_size: args.max_size,
            include_3d: args.include_3d,
            sample_limit: args.three_d_samples,
        },
    );
    if args.clipboard {
        copy_to_clipboard(text)?;
        println!("Output content has been copied to the clipboard.");
    } else {
        fs::write(&args.output, text)?;
        println!("Output completed: {}", args.output);
    }
    Ok(())
}

fn valid_directories(value: &str) -> Vec<PathBuf> {
    value
        .split(',')
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .filter_map(|value| {
            let path = PathBuf::from(value);
            // Trailing separators or `/.` must not turn a symbolic-link root
            // into a followed directory before we inspect its file type.
            let inspected: PathBuf = path.components().collect();
            match fs::symlink_metadata(&inspected) {
                Ok(metadata) if metadata.is_dir() => Some(path),
                Ok(metadata) if metadata.file_type().is_symlink() => {
                    eprintln!(
                        "Warning: Symbolic-link directory is not followed, skipping: {}",
                        path.display()
                    );
                    None
                }
                Ok(_) => {
                    eprintln!(
                        "Warning: Path is not a directory, skipping: {}",
                        path.display()
                    );
                    None
                }
                Err(_) => {
                    eprintln!(
                        "Warning: Directory not found or unreadable, skipping: {}",
                        path.display()
                    );
                    None
                }
            }
        })
        .collect()
}

#[cfg(feature = "clipboard")]
fn copy_to_clipboard(text: String) -> Result<(), Box<dyn Error>> {
    let mut clipboard = arboard::Clipboard::new().map_err(|error| {
        format!("Failed to access the clipboard: {error}. Try writing to a file instead.")
    })?;
    clipboard.set_text(text)?;
    Ok(())
}

#[cfg(not(feature = "clipboard"))]
fn copy_to_clipboard(_text: String) -> Result<(), Box<dyn Error>> {
    Err("Clipboard feature is not enabled. Please compile with '--features clipboard' or use the -o option to write to a file.".into())
}
