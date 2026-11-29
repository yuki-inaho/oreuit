mod common;

use common::TestDir;
use std::fs;
use std::path::Path;
use std::process::Command;

fn oreuit_bin() -> &'static str {
    env!("CARGO_BIN_EXE_oreuit")
}

fn help_in(binary: &Path, directory: &Path, flag: &str) -> String {
    // Command::output drains stdout while the process is running, including the
    // detailed reference which may exceed a pipe's buffered capacity.
    let output = Command::new(binary)
        .current_dir(directory)
        .arg(flag)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{flag} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stderr.is_empty(), "help should not emit diagnostics");
    String::from_utf8(output.stdout).unwrap()
}

fn help(flag: &str) -> String {
    let directory = TestDir::new();
    help_in(Path::new(oreuit_bin()), &directory.path, flag)
}

#[test]
fn short_help_points_to_long_help() {
    let stdout = help("-h");
    assert!(stdout.contains("Run `oreuit --help`"));
    assert!(stdout.contains("--detail-help"));
    assert!(stdout.contains("Generate a text snapshot of directory trees and file contents."));
    assert!(stdout.contains("Quick start:"));
    let examples: Vec<_> = stdout
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with("oreuit "))
        .collect();
    assert!(
        examples.iter().any(|line| line.contains("-d")
            && line.contains("-o")
            && !line.contains("--include-3d")),
        "short help must show an ordinary report command"
    );
    assert!(
        examples.iter().any(|line| line.contains("--include-3d")),
        "short help must show how to opt into 3D output"
    );
    assert!(!stdout.contains("Selection precedence (highest first):"));
    assert!(!stdout.contains("Default ignored directories:"));
    assert!(!stdout.contains("Detailed reference"));
}

#[test]
fn long_help_describes_behavior_and_defaults() {
    let stdout = help("--help");
    assert!(stdout.contains("Selection precedence (highest first):"));
    assert!(stdout.contains("match basenames only, not relative paths"));
    assert!(stdout.contains("all non-ignored extensions and all extensionless files are eligible"));
    assert!(stdout.contains("These options still work with `--config`"));
    assert!(stdout.contains("[File size exceeds limit; skipped]"));
    assert!(stdout.contains("[Binary file skipped]"));
    assert!(stdout.contains("[Cannot decode file content]"));
    assert!(stdout.contains("UTF-8 first, then falls back to Shift_JIS"));
    assert!(stdout.contains("Default allowed extensions:"));
    assert!(stdout.contains("Default ignored directories:"));
    assert!(stdout.contains("URDF"));
    assert!(stdout.contains("OBJ"));
    assert!(stdout.contains("--3d-samples"));
    assert!(stdout.contains("--detail-help"));
    assert!(!stdout.contains("Detailed reference"));
}

#[test]
fn detailed_help_extends_long_help_with_a_complete_embedded_reference() {
    let long = help("--help");
    let detailed = help("--detail-help");
    assert!(
        detailed.contains(long.trim_end()),
        "the detailed reference must retain the normal long help"
    );
    for section in [
        "Detailed reference",
        "TOML example",
        "3D format support",
        "3D field reference",
        "Exit status",
        "Troubleshooting",
    ] {
        assert!(detailed.contains(section), "missing section: {section}");
    }
    for concept in [
        "[whitelist]",
        "[blacklist]",
        "Points",
        "Faces",
        "Bounds",
        "source-only",
        "unsupported",
        "invalid",
    ] {
        assert!(
            detailed.contains(concept),
            "missing reference concept: {concept}"
        );
    }
    let (expected, opposite) = if cfg!(feature = "clipboard") {
        ("enabled", "disabled")
    } else {
        ("disabled", "enabled")
    };
    assert!(detailed.contains(&format!("Clipboard support in this binary: {expected}")));
    assert!(!detailed.contains(&format!("Clipboard support in this binary: {opposite}")));
}

#[test]
fn detailed_help_takes_priority_without_reading_config_or_changing_files() {
    let directory = TestDir::new();
    directory.write("broken.toml", "[whitelist\nextensions = [\n");
    let original = b"preserve this existing output exactly\0\n";
    let output_path = directory.write("existing-output.txt", original);
    let output = Command::new(oreuit_bin())
        .current_dir(&directory.path)
        .args([
            "--detail-help",
            "--generate-config",
            "--config",
            "broken.toml",
            "--directory",
            "missing-directory",
            "--clipboard",
            "--output",
            "existing-output.txt",
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "detail help must precede application actions: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stderr.is_empty());
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("Detailed reference"));
    assert!(stdout.contains("Usage:"));
    assert_eq!(fs::read(output_path).unwrap(), original);
    assert_eq!(fs::read_dir(&directory.path).unwrap().count(), 2);
}

#[test]
fn detailed_help_still_rejects_invalid_command_line_syntax() {
    let directory = TestDir::new();
    let output = Command::new(oreuit_bin())
        .current_dir(&directory.path)
        .args(["--detail-help", "--include-3d", "--3d-samples", "invalid"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(!output.stderr.is_empty());
    assert!(!String::from_utf8_lossy(&output.stdout).contains("Detailed reference"));
    assert_eq!(fs::read_dir(&directory.path).unwrap().count(), 0);
}

#[test]
fn a_copied_binary_provides_all_help_levels_from_an_empty_directory() {
    let installation = TestDir::new();
    let directory = TestDir::new();
    let source = Path::new(oreuit_bin());
    let binary = installation.path.join(source.file_name().unwrap());
    fs::copy(source, &binary).unwrap();
    for (flag, expected_section) in [
        ("-h", "Quick start:"),
        ("--help", "Selection precedence (highest first):"),
        ("--detail-help", "Troubleshooting"),
    ] {
        let stdout = help_in(&binary, &directory.path, flag);
        assert!(stdout.contains(expected_section));
        assert_eq!(fs::read_dir(&directory.path).unwrap().count(), 0);
        assert_eq!(fs::read_dir(&installation.path).unwrap().count(), 1);
    }
}
