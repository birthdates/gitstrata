//! End-to-end integration tests for the `gitstrata` binary.
//!
//! Creates isolated temporary Git repositories with controlled commit history,
//! co-changes, authors, and working tree modifications to verify all commands.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_gitstrata"))
}

fn make_temp_dir(label: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("gitstrata-test-{label}-{nanos}"));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn git(dir: &Path, args: &[&str]) {
    let status = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .status()
        .expect("git command should run");
    assert!(
        status.success(),
        "git {:?} failed in {}",
        args,
        dir.display()
    );
}

fn commit_as(dir: &Path, author: &str, email: &str, date: &str, msg: &str) {
    let status = Command::new("git")
        .arg("-C")
        .arg(dir)
        .env("GIT_AUTHOR_NAME", author)
        .env("GIT_AUTHOR_EMAIL", email)
        .env("GIT_COMMITTER_NAME", author)
        .env("GIT_COMMITTER_EMAIL", email)
        .env("GIT_AUTHOR_DATE", date)
        .env("GIT_COMMITTER_DATE", date)
        .args(["commit", "-m", msg])
        .status()
        .expect("git commit should run");
    assert!(status.success(), "git commit failed");
}

#[test]
fn demo_mode_produces_rich_terminal_and_json_reports() {
    let text_out = Command::new(bin())
        .args(["demo", "--no-color"])
        .output()
        .unwrap();
    assert!(text_out.status.success());
    let stdout = String::from_utf8(text_out.stdout).unwrap();
    assert!(stdout.contains("acme/ledger-platform"));
    assert!(stdout.contains("Top Hotspots"));
    assert!(stdout.contains("Temporal Coupling"));
    assert!(stdout.contains("Knowledge Ownership"));
    assert!(stdout.contains("Diff Risk Gate:"));

    let json_out = Command::new(bin())
        .args(["demo", "--json"])
        .output()
        .unwrap();
    assert!(json_out.status.success());
    let j = String::from_utf8(json_out.stdout).unwrap();
    assert!(j.starts_with('{') && j.trim_end().ends_with('}'));
    assert!(j.contains("\"overallHealthScore\""));
    assert!(j.contains("\"hotspots\""));
    assert!(j.contains("\"coupling\""));
    assert!(j.contains("\"ownership\""));
    assert!(j.contains("\"risk\""));
}

#[test]
fn export_writes_self_contained_html_report() {
    let dir = make_temp_dir("export");
    let out_file = dir.join("preview.html");

    let res = Command::new(bin())
        .args(["export", "--demo", "--output", out_file.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(res.status.success());

    let html = fs::read_to_string(&out_file).unwrap();
    assert!(html.starts_with("<!DOCTYPE html>"));
    assert!(html.contains("acme/ledger-platform"));
    assert!(html.contains("Temporal Coupling Network"));
    assert!(!html.contains("/*__GITSTRATA_DATA__*/null"));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn analyzes_real_git_repo_hotspots_coupling_and_ci_risk_gate() {
    let dir = make_temp_dir("realrepo");
    git(&dir, &["init", "-b", "main"]);
    fs::create_dir_all(dir.join("src/auth")).unwrap();
    fs::create_dir_all(dir.join("src/util")).unwrap();

    // Seed clean helper file.
    fs::write(
        dir.join("src/util/math.rs"),
        "pub fn add(a: i32, b: i32) -> i32 { a + b }\n",
    )
    .unwrap();
    git(&dir, &["add", "."]);
    commit_as(
        &dir,
        "Alice",
        "alice@example.com",
        "2026-10-01T10:00:00Z",
        "feat: add math util",
    );

    // Repeatedly co-change session.rs and middleware.rs under a single owner (bus factor = 1).
    for i in 1..=5 {
        let session_body = format!(
            "pub fn check_{i}(x: i32, y: i32) -> bool {{\n    if x > 0 {{\n        if y > 0 && x != y {{\n            return true;\n        }}\n    }}\n    false\n}}\n// rev {i}\n"
        );
        let mw_body =
            format!("pub fn guard_{i}(ok: bool) -> bool {{ if ok {{ true }} else {{ false }} }}\n");
        let existing_s = fs::read_to_string(dir.join("src/auth/session.rs")).unwrap_or_default();
        let existing_m = fs::read_to_string(dir.join("src/auth/middleware.rs")).unwrap_or_default();
        fs::write(
            dir.join("src/auth/session.rs"),
            format!("{existing_s}{session_body}"),
        )
        .unwrap();
        fs::write(
            dir.join("src/auth/middleware.rs"),
            format!("{existing_m}{mw_body}"),
        )
        .unwrap();
        git(&dir, &["add", "."]);
        let date = format!("2026-10-{:02}T12:00:00Z", i + 2);
        let msg = if i % 2 == 0 {
            "fix(auth): tighten guard"
        } else {
            "feat(auth): expand session"
        };
        commit_as(&dir, "Alice", "alice@example.com", &date, msg);
    }

    // Verify full analysis.
    let analyze = Command::new(bin())
        .args(["analyze", "--repo", dir.to_str().unwrap(), "--no-color"])
        .output()
        .unwrap();
    assert!(
        analyze.status.success(),
        "{}",
        String::from_utf8_lossy(&analyze.stderr)
    );
    let out = String::from_utf8(analyze.stdout).unwrap();
    assert!(out.contains("src/auth/session.rs"));
    assert!(out.contains("src/auth/middleware.rs"));
    assert!(out.contains("100%")); // 5/5 co-change confidence

    // Introduce an uncommitted change ONLY to session.rs (missing coupled middleware.rs!).
    let cur = fs::read_to_string(dir.join("src/auth/session.rs")).unwrap();
    fs::write(
        dir.join("src/auth/session.rs"),
        format!("{cur}// risky edit\n"),
    )
    .unwrap();

    // Risk gate with low threshold should fail with exit code 1.
    let gate_fail = Command::new(bin())
        .args([
            "risk",
            "--repo",
            dir.to_str().unwrap(),
            "--no-color",
            "--fail-above",
            "10",
        ])
        .output()
        .unwrap();
    assert_eq!(gate_fail.status.code(), Some(1));
    let risk_out = String::from_utf8(gate_fail.stdout).unwrap();
    assert!(risk_out.contains("src/auth/middleware.rs"));
    assert!(risk_out.contains("NOT modified"));

    // Risk gate with high threshold should pass with exit code 0.
    let gate_pass = Command::new(bin())
        .args([
            "risk",
            "--repo",
            dir.to_str().unwrap(),
            "--no-color",
            "--fail-above",
            "99",
        ])
        .output()
        .unwrap();
    assert!(gate_pass.status.success());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn handles_empty_initialized_repository_gracefully() {
    let dir = make_temp_dir("empty");
    git(&dir, &["init", "-b", "main"]);

    let res = Command::new(bin())
        .args(["analyze", "--repo", dir.to_str().unwrap(), "--no-color"])
        .output()
        .unwrap();
    assert!(res.status.success());
    let stdout = String::from_utf8(res.stdout).unwrap();
    assert!(stdout.contains("Commits: 0"));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn rejects_unknown_command_with_nonzero_exit() {
    let res = Command::new(bin())
        .args(["nonexistent-cmd"])
        .output()
        .unwrap();
    assert_eq!(res.status.code(), Some(2));
}
