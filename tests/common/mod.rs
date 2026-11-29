//! Helpers shared by independent executable-level contract tests.
#![allow(dead_code)] // Each integration-test executable uses a different subset.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

static NEXT_DIRECTORY: AtomicU64 = AtomicU64::new(0);

pub struct TestDir {
    pub path: PathBuf,
}

impl TestDir {
    pub fn new() -> Self {
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let serial = NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "oreuit_e2e_{}_{timestamp}_{serial}",
            std::process::id()
        ));
        fs::create_dir(&path).unwrap();
        Self { path }
    }

    pub fn write(&self, relative: &str, content: impl AsRef<[u8]>) -> PathBuf {
        let path = self.path.join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, content).unwrap();
        path
    }

    pub fn run(&self, args: &[&str]) -> Output {
        run(Command::new(env!("CARGO_BIN_EXE_oreuit"))
            .current_dir(&self.path)
            .args(args))
    }

    pub fn report(&self, args: &[&str]) -> String {
        let mut arguments = args.to_vec();
        arguments.extend(["--output", "report.txt"]);
        let output = self.run(&arguments);
        assert_success(&output);
        fs::read_to_string(self.path.join("report.txt")).unwrap()
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

/// A traversal regression must fail the test instead of hanging the test suite.
pub fn run(command: &mut Command) -> Output {
    let mut child = command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let started = Instant::now();
    loop {
        if child.try_wait().unwrap().is_some() {
            return child.wait_with_output().unwrap();
        }
        if started.elapsed() > Duration::from_secs(10) {
            let _ = child.kill();
            let output = child.wait_with_output().unwrap();
            panic!(
                "oreuit exceeded the test timeout: {}",
                String::from_utf8_lossy(&output.stderr)
            );
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

pub fn assert_success(output: &Output) {
    assert!(
        output.status.success(),
        "oreuit failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

pub fn includes(report: &str, relative: &str) -> bool {
    report.contains(&format!("\n{relative} (in "))
}

pub fn body<'a>(report: &'a str, relative: &str) -> &'a str {
    const SEPARATOR: &str =
        "--------------------------------------------------------------------------------";
    let marker = format!("\n{relative} (in ");
    let header = report
        .find(&marker)
        .unwrap_or_else(|| panic!("missing file section: {relative}"));
    let after_title = report[header + 1..].split_once('\n').unwrap().1;
    let content = after_title.strip_prefix(&format!("{SEPARATOR}\n")).unwrap();
    content.split(&format!("\n\n{SEPARATOR}\n")).next().unwrap()
}

pub fn fixture_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/config_roundtrip_case")
}
