mod common;

use common::{assert_success, body, fixture_dir, includes, TestDir};
use std::fs;

#[test]
fn default_report_matches_pre_refactor_snapshot() {
    let directory = TestDir::new();
    let fixture = fixture_dir();
    let actual = directory.report(&["--directory", fixture.to_str().unwrap()]);
    let expected = include_str!("fixtures/default_summary.txt");
    assert_eq!(actual, expected);
}

#[test]
fn filename_whitelist_wins_but_does_not_reopen_ignored_directories() {
    let directory = TestDir::new();
    directory.write("input/forced.RS", "forced\n");
    directory.write("input/other.rs", "excluded by extension\n");
    directory.write("input/nested/forced.RS", "nested forced\n");
    directory.write("input/ignored/forced.RS", "must not be traversed\n");
    let report = directory.report(&[
        "-d",
        "input",
        "-e",
        " RS ",
        "-i",
        "rs",
        "--ignore-files",
        "forced.RS",
        "-w",
        "forced.RS",
        "-I",
        "ignored",
    ]);
    assert!(includes(&report, "forced.RS"));
    assert!(includes(&report, "nested/forced.RS"));
    assert!(!includes(&report, "other.rs"));
    assert!(!includes(&report, "ignored/forced.RS"));
    let tree = report.split("＜File Contents＞").next().unwrap();
    assert!(!tree.contains("ignored"));
    assert!(!tree.contains("other.rs"));
}

#[test]
fn filename_matching_uses_basename_in_every_directory() {
    let directory = TestDir::new();
    directory.write("input/same.rs", "top\n");
    directory.write("input/nested/same.rs", "nested\n");
    directory.write("input/nested/keep.rs", "keep\n");
    let report = directory.report(&["-d", "input", "--ignore-files", "same.rs,nested/keep.rs"]);
    assert!(!includes(&report, "same.rs"));
    assert!(!includes(&report, "nested/same.rs"));
    assert!(includes(&report, "nested/keep.rs"));
}

#[test]
fn config_replaces_cli_filters_and_empty_allowlist_remains_unrestricted() {
    let directory = TestDir::new();
    directory.write(
        "rules.toml",
        "[whitelist]\nextensions=[]\n[blacklist]\nextensions=['png']\n",
    );
    directory.write("input/notes.txt", "notes\n");
    directory.write("input/custom.unlisted", "custom\n");
    directory.write("input/arbitrary-name", "extensionless\n");
    directory.write("input/image.png", "excluded\n");
    let report = directory.report(&[
        "-d",
        "input",
        "--config",
        "rules.toml",
        "-e",
        ".png",
        "-i",
        ".txt,.unlisted",
        "--ignore-files",
        "notes.txt",
        "-w",
        "image.png",
    ]);
    assert!(includes(&report, "notes.txt"));
    assert!(includes(&report, "custom.unlisted"));
    assert!(includes(&report, "arbitrary-name"));
    assert!(!includes(&report, "image.png"));
}

#[test]
fn empty_cli_lists_keep_their_documented_distinct_meanings() {
    let directory = TestDir::new();
    directory.write("input/source.rs", "source\n");
    directory.write("input/image.png", "text standing in for an image\n");
    directory.write("input/target/hidden.rs", "hidden\n");
    let default = directory.report(&["-d", "input"]);
    let empty = directory.report(&["-d", "input", "--extensions", "", "--ignore-dirs", ""]);
    assert_eq!(default, empty);
    let no_exclusions = directory.report(&["-d", "input", "-e", "+,png", "-i", ""]);
    assert!(includes(&no_exclusions, "image.png"));
    assert!(!includes(&no_exclusions, "target/hidden.rs"));
}

#[test]
fn generate_config_exits_before_directory_config_and_output_processing() {
    let directory = TestDir::new();
    directory.write("broken.toml", "[not valid");
    let output = directory.run(&[
        "--generate-config",
        "-d",
        "missing",
        "--config",
        "broken.toml",
        "--clipboard",
        "--output",
        "missing-parent/report.txt",
    ]);
    assert_success(&output);
    assert!(output.stderr.is_empty());
    let generated: toml::Value =
        toml::from_str(std::str::from_utf8(&output.stdout).unwrap()).unwrap();
    assert!(generated.get("whitelist").is_some());
    assert!(!directory.path.join("missing-parent").exists());
}

#[test]
fn invalid_roots_and_bad_configs_fail_without_writing_output() {
    let directory = TestDir::new();
    directory.write("not-a-directory.txt", "file\n");
    directory.write("broken.toml", "[not valid");
    for args in [
        vec!["-d", "missing,not-a-directory.txt"],
        vec!["--config", "absent.toml"],
        vec!["--config", "broken.toml"],
    ] {
        let output = directory.run(&args);
        assert!(!output.status.success());
        assert!(!directory.path.join("summary.txt").exists());
        let error = String::from_utf8_lossy(&output.stderr);
        if args[0] == "-d" {
            assert!(error.contains("No valid directories"));
        } else if args[1] == "absent.toml" {
            assert!(error.contains("Config file not found or unreadable"));
        } else {
            assert!(error.contains("Config TOML parse error"));
        }
    }
}

#[test]
fn size_limit_accepts_the_boundary_and_keeps_placeholders_in_the_tree() {
    let directory = TestDir::new();
    directory.write("input/exact.txt", "1234");
    directory.write("input/large.txt", "12345");
    directory.write("input/empty.txt", "");
    let report = directory.report(&["-d", "input", "--max-size", "4"]);
    assert_eq!(body(&report, "exact.txt"), "1234");
    assert_eq!(
        body(&report, "large.txt"),
        "[File size exceeds limit; skipped]\n"
    );
    let tree = report.split("＜File Contents＞").next().unwrap();
    assert!(tree.contains("large.txt"));
    let zero = directory.report(&["-d", "input", "--max-size", "0"]);
    assert_eq!(body(&zero, "empty.txt"), "");
    assert_eq!(
        body(&zero, "exact.txt"),
        "[File size exceeds limit; skipped]\n"
    );
}

#[test]
fn decoding_and_the_binary_probe_preserve_the_existing_boundary() {
    let directory = TestDir::new();
    let text = "人工データ\n";
    directory.write("input/utf8.txt", text);
    let (shift_jis, _, errors) = encoding_rs::SHIFT_JIS.encode(text);
    assert!(!errors);
    directory.write("input/shift_jis.txt", shift_jis.as_ref());
    directory.write("input/invalid.txt", [0x81]);
    let mut first_kib = vec![b'a'; 1024];
    first_kib[1023] = 0;
    directory.write("input/binary.txt", first_kib);
    let mut after_kib = vec![b'a'; 1024];
    after_kib.push(0);
    directory.write("input/late_nul.txt", &after_kib);
    let report = directory.report(&["-d", "input"]);
    assert_eq!(body(&report, "utf8.txt"), text);
    assert_eq!(body(&report, "shift_jis.txt"), text);
    assert_eq!(body(&report, "invalid.txt"), "[Cannot decode file content]");
    assert_eq!(body(&report, "binary.txt"), "[Binary file skipped]\n");
    assert_eq!(body(&report, "late_nul.txt").as_bytes(), after_kib);
}

#[test]
fn multiple_roots_keep_requested_order_duplicates_and_sorted_files() {
    let directory = TestDir::new();
    directory.write("first/z.txt", "z\n");
    directory.write("first/a.txt", "a\n");
    directory.write("second/b.txt", "b\n");
    let output = directory.run(&["-d", " second,missing,first,second ", "-o", "report.txt"]);
    assert_success(&output);
    assert!(String::from_utf8_lossy(&output.stderr).contains("missing"));
    let report = fs::read_to_string(directory.path.join("report.txt")).unwrap();
    let headings: Vec<_> = report
        .lines()
        .filter(|line| line.starts_with("=== Tree for "))
        .collect();
    assert_eq!(
        headings,
        [
            "=== Tree for second ===",
            "=== Tree for first ===",
            "=== Tree for second ==="
        ]
    );
    assert!(
        report.find("\na.txt (in first):").unwrap() < report.find("\nz.txt (in first):").unwrap()
    );
}

#[test]
fn repeated_output_inside_input_never_includes_itself_even_if_whitelisted() {
    let directory = TestDir::new();
    directory.write("source.rs", "fn main() {}\n");
    directory.write("summary.txt", "old output must disappear\n");
    let args = ["--whitelist-filenames", "summary.txt", "-o", "summary.txt"];
    assert_success(&directory.run(&args));
    let first = fs::read(directory.path.join("summary.txt")).unwrap();
    assert_success(&directory.run(&args));
    let second = fs::read(directory.path.join("summary.txt")).unwrap();
    assert_eq!(first, second);
    let report = String::from_utf8(first).unwrap();
    assert!(!includes(&report, "summary.txt"));
    assert!(!report.contains("old output must disappear"));
    assert!(includes(&report, "source.rs"));
}

#[test]
fn an_output_hard_link_excludes_every_name_for_the_same_file() {
    let directory = TestDir::new();
    let source = directory.write("source.txt", "old output must not be reread\n");
    directory.write("stable.rs", "fn main() {}\n");
    fs::hard_link(source, directory.path.join("summary.txt")).unwrap();
    let args = ["-o", "summary.txt"];
    assert_success(&directory.run(&args));
    let first = fs::read(directory.path.join("summary.txt")).unwrap();
    assert_success(&directory.run(&args));
    let second = fs::read(directory.path.join("summary.txt")).unwrap();
    assert_eq!(first, second);
    let report = String::from_utf8(first).unwrap();
    assert!(!report.contains("source.txt"));
    assert!(!report.contains("summary.txt"));
    assert!(includes(&report, "stable.rs"));
}

#[test]
fn explicitly_requested_root_is_scanned_even_if_its_name_is_ignored() {
    let directory = TestDir::new();
    directory.write("target/visible.txt", "visible\n");
    directory.write("target/target/hidden.txt", "hidden\n");
    let report = directory.report(&["-d", "target"]);
    assert!(includes(&report, "visible.txt"));
    assert!(!includes(&report, "target/hidden.txt"));
}

#[cfg(unix)]
#[test]
fn symbolic_links_are_not_followed_in_roots_tree_or_contents() {
    use std::os::unix::fs::symlink;
    let directory = TestDir::new();
    directory.write("input/source.txt", "source\n");
    directory.write("outside/private.txt", "synthetic outside marker\n");
    symlink(".", directory.path.join("input/cycle")).unwrap();
    symlink("source.txt", directory.path.join("input/alias.txt")).unwrap();
    symlink("../outside", directory.path.join("input/external")).unwrap();
    symlink("input", directory.path.join("root-link")).unwrap();
    let report = directory.report(&["-d", "input"]);
    assert!(includes(&report, "source.txt"));
    assert!(!report.contains("cycle"));
    assert!(!report.contains("alias.txt"));
    assert!(!report.contains("external"));
    assert!(!report.contains("synthetic outside marker"));
    for root in ["root-link", "root-link/", "root-link/."] {
        let output = directory.run(&["-d", root, "-o", "link-report.txt"]);
        assert!(
            !output.status.success(),
            "symbolic-link root was followed: {root}"
        );
        assert!(!directory.path.join("link-report.txt").exists());
    }
}

#[cfg(unix)]
#[test]
fn an_output_symlink_excludes_its_target_from_input() {
    use std::os::unix::fs::symlink;
    let directory = TestDir::new();
    directory.write("input/source.txt", "source\n");
    directory.write("input/actual-output.txt", "old output\n");
    symlink(
        "input/actual-output.txt",
        directory.path.join("output-link.txt"),
    )
    .unwrap();
    let args = ["-d", "input", "-o", "output-link.txt"];
    assert_success(&directory.run(&args));
    let first = fs::read(directory.path.join("input/actual-output.txt")).unwrap();
    assert_success(&directory.run(&args));
    assert_eq!(
        first,
        fs::read(directory.path.join("input/actual-output.txt")).unwrap()
    );
    assert!(!includes(
        std::str::from_utf8(&first).unwrap(),
        "actual-output.txt"
    ));
}

#[cfg(not(feature = "clipboard"))]
#[test]
fn unavailable_clipboard_is_an_error_without_a_fallback_file() {
    let directory = TestDir::new();
    directory.write("source.rs", "source\n");
    let output = directory.run(&["--clipboard"]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("Clipboard feature is not enabled"));
    assert!(!directory.path.join("summary.txt").exists());
}
