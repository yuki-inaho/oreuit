mod common;

use common::{assert_success, run};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

struct OutputFile(PathBuf);

impl Drop for OutputFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

#[test]
fn checked_in_summary_matches_current_sources() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let target = root.join("target");
    fs::create_dir_all(&target).unwrap();
    let output = OutputFile(target.join(format!("self-snapshot-{}.txt", std::process::id())));
    let result = run(Command::new(env!("CARGO_BIN_EXE_oreuit"))
        .current_dir(root)
        .args([
            "--directory",
            ".",
            "--ignore-dirs",
            "+,temp",
            "--extensions",
            "+,.sh,.yml,.yaml",
            "--whitelist-filenames",
            "Dockerfile,Makefile,justfile,Cargo.lock",
            "--ignore-files",
            "summary.txt_example",
            "--output",
            output.0.to_str().unwrap(),
        ]));
    assert_success(&result);
    let expected = fs::read(root.join("summary.txt_example")).unwrap();
    let actual = fs::read(&output.0).unwrap();
    let first_difference = actual
        .iter()
        .zip(&expected)
        .position(|(left, right)| left != right)
        .unwrap_or(actual.len().min(expected.len()));
    assert!(actual == expected,
        "summary.txt_example is stale (first difference at byte {first_difference}; actual {} bytes, expected {} bytes). Run sh scripts/update-summary.sh and commit the result.",
        actual.len(), expected.len());
}
