//! Git repository ingestion via `git` CLI subprocesses.
//!
//! Uses `--numstat` and NUL/record-separated custom formatting to parse commits
//! reliably even when commit subjects contain pipes, quotes, or unicode.

use crate::model::{Commit, FileChange};
use std::path::{Path, PathBuf};
use std::process::Command;

const COMMIT_MARKER: &str = "\x1eGITSTRATA\x1f";

/// Resolve the top-level directory of a Git repository starting at `path`.
pub fn repo_root(path: &Path) -> Result<PathBuf, String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(path)
        .args(["rev-parse", "--show-toplevel"])
        .output()
        .map_err(|e| format!("Failed to invoke git: {e}"))?;

    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            format!("Not a git repository: {}", path.display())
        } else {
            stderr
        });
    }

    let root = String::from_utf8_lossy(&out.stdout).trim().to_string();
    Ok(PathBuf::from(root))
}

/// Extract a friendly repository name from its root path.
pub fn repo_name(root: &Path) -> String {
    root.file_name()
        .map(|s| s.to_string_lossy().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "repository".to_string())
}

/// Read commit history with per-file numstat metrics.
pub fn read_history(root: &Path, since: Option<&str>) -> Result<Vec<Commit>, String> {
    let mut cmd = Command::new("git");
    cmd.arg("-C").arg(root).args([
        "log",
        "--no-merges",
        "--numstat",
        "--date=unix",
        "--pretty=format:%x1eGITSTRATA%x1f%H%x1f%h%x1f%aN%x1f%aE%x1f%at%x1f%s",
    ]);

    if let Some(s) = since {
        if !s.trim().is_empty() {
            cmd.arg(format!("--since={}", s.trim()));
        }
    }

    let out = cmd
        .output()
        .map_err(|e| format!("Failed to run git log: {e}"))?;

    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        // An initialized repository with zero commits fails with "does not have any commits yet".
        if stderr.contains("does not have any commits") {
            return Ok(Vec::new());
        }
        return Err(format!("git log failed: {stderr}"));
    }

    let text = String::from_utf8_lossy(&out.stdout);
    Ok(parse_git_log(&text))
}

/// Parse the output of `git log --numstat` with our custom record separator.
pub fn parse_git_log(raw: &str) -> Vec<Commit> {
    let mut commits = Vec::new();
    for chunk in raw.split(COMMIT_MARKER) {
        let trimmed = chunk.trim_start_matches(['\r', '\n']);
        if trimmed.is_empty() {
            continue;
        }
        let mut lines = trimmed.lines();
        let Some(header) = lines.next() else {
            continue;
        };
        let fields: Vec<&str> = header.split('\x1f').collect();
        if fields.len() < 6 {
            continue;
        }

        let hash = fields[0].to_string();
        let short_hash = fields[1].to_string();
        let author_name = fields[2].trim().to_string();
        let author_email = fields[3].trim().to_string();
        let timestamp = fields[4].trim().parse::<i64>().unwrap_or(0);
        let subject = fields[5..].join(" ").trim().to_string();

        let mut files = Vec::new();
        for line in lines {
            if let Some(fc) = parse_numstat_line(line) {
                files.push(fc);
            }
        }

        commits.push(Commit {
            hash,
            short_hash,
            author_name,
            author_email,
            timestamp,
            subject,
            files,
        });
    }
    commits
}

/// Read changed files from the working tree (staged + unstaged) or a git diff range.
pub fn read_diff(root: &Path, range: Option<&str>) -> Result<(String, Vec<FileChange>), String> {
    let (label, args): (String, Vec<String>) = match range {
        Some(r) if !r.trim().is_empty() => (
            r.trim().to_string(),
            vec!["diff".into(), "--numstat".into(), r.trim().into()],
        ),
        _ => (
            "HEAD (working tree)".to_string(),
            vec!["diff".into(), "--numstat".into(), "HEAD".into()],
        ),
    };

    let out = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(&args)
        .output()
        .map_err(|e| format!("Failed to run git diff: {e}"))?;

    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(format!("git diff failed: {stderr}"));
    }

    let text = String::from_utf8_lossy(&out.stdout);
    let files = text.lines().filter_map(parse_numstat_line).collect();
    Ok((label, files))
}

/// Parse a single `--numstat` line into a `FileChange`.
pub fn parse_numstat_line(line: &str) -> Option<FileChange> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return None;
    }
    let mut parts = trimmed.splitn(3, '\t');
    let add_s = parts.next()?;
    let del_s = parts.next()?;
    let path_s = parts.next()?;
    if path_s.is_empty() {
        return None;
    }

    let is_binary = add_s == "-" || del_s == "-";
    let additions = if is_binary {
        0
    } else {
        add_s.parse::<u64>().ok()?
    };
    let deletions = if is_binary {
        0
    } else {
        del_s.parse::<u64>().ok()?
    };

    Some(FileChange {
        path: normalize_rename_path(path_s),
        additions,
        deletions,
        is_binary,
    })
}

/// Normalize git rename syntax such as:
/// - `src/{old.rs => new.rs}` -> `src/new.rs`
/// - `old/a.rs => new/b.rs` -> `new/b.rs`
pub fn normalize_rename_path(raw: &str) -> String {
    let s = raw.trim();
    if let (Some(open), Some(close)) = (s.find('{'), s.find('}')) {
        if open < close {
            let inner = &s[open + 1..close];
            if let Some(arrow) = inner.find(" => ") {
                let new_part = &inner[arrow + 4..];
                let mut combined = String::new();
                combined.push_str(&s[..open]);
                combined.push_str(new_part);
                combined.push_str(&s[close + 1..]);
                return combined.replace("//", "/");
            }
        }
    }
    if let Some(arrow) = s.find(" => ") {
        return s[arrow + 4..].trim().to_string();
    }
    s.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_rename_paths() {
        assert_eq!(
            normalize_rename_path("src/{old.rs => new.rs}"),
            "src/new.rs"
        );
        assert_eq!(
            normalize_rename_path("src/auth/{ => v2}/session.rs"),
            "src/auth/v2/session.rs"
        );
        assert_eq!(
            normalize_rename_path("legacy/handler.py => core/router.py"),
            "core/router.py"
        );
        assert_eq!(normalize_rename_path("src/main.rs"), "src/main.rs");
    }

    #[test]
    fn parses_git_log_and_binary_entries() {
        let sample = concat!(
            "\x1eGITSTRATA\x1fabc123def\x1fabc123\x1fAda Lovelace\x1fada@example.com\x1f1700000000\x1ffeat(auth): add token refresh\n",
            "42\t8\tsrc/auth/session.rs\n",
            "-\t-\tassets/logo.png\n",
            "\x1eGITSTRATA\x1fdef456abc\x1fdef456\x1fGrace Hopper\x1fgrace@example.com\x1f1700086400\x1ffix: handle rename\n",
            "12\t4\tsrc/{old.rs => new.rs}\n",
        );
        let commits = parse_git_log(sample);
        assert_eq!(commits.len(), 2);
        assert_eq!(commits[0].author_name, "Ada Lovelace");
        assert_eq!(commits[0].files.len(), 2);
        assert_eq!(commits[0].files[0].additions, 42);
        assert!(commits[0].files[1].is_binary);
        assert_eq!(commits[1].files[0].path, "src/new.rs");
    }
}
