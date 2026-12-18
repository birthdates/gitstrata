//! Language-agnostic structural complexity estimator.
//!
//! Computes indentation depth, line breakdown, and control-flow branch density
//! without requiring a language-specific parser. Works across Rust, Python,
//! JavaScript/TypeScript, Go, C/C++, Java, Ruby, Shell, YAML, and more.

use crate::model::{round2, FileComplexity};
use std::fs;
use std::path::Path;

const BRANCH_KEYWORDS: &[&str] = &[
    "if", "else", "elif", "for", "while", "loop", "match", "switch", "case", "catch", "except",
    "try", "guard", "when", "until",
];

/// Analyze a file on disk if it exists and appears to be UTF-8 text.
pub fn analyze_file(repo_root: &Path, rel_path: &str) -> Option<FileComplexity> {
    let full = repo_root.join(rel_path);
    let metadata = fs::metadata(&full).ok()?;
    // Skip very large files (> 2 MiB) to keep scanning instantaneous.
    if !metadata.is_file() || metadata.len() > 2 * 1024 * 1024 {
        return None;
    }
    let bytes = fs::read(&full).ok()?;
    // Quick binary check: look for NUL byte in the first 4 KiB.
    let probe_len = bytes.len().min(4096);
    if bytes[..probe_len].contains(&0) {
        return None;
    }
    let text = String::from_utf8(bytes).ok()?;
    Some(analyze_source(rel_path, &text))
}

/// Analyze source text and produce structural complexity metrics.
pub fn analyze_source(path: &str, text: &str) -> FileComplexity {
    let mut total_lines = 0u64;
    let mut _blank_lines = 0u64;
    let mut _comment_lines = 0u64;
    let mut code_lines = 0u64;
    let mut indent_sum = 0u64;
    let mut max_nesting = 0u64;
    let mut branch_tokens = 0u64;
    let mut in_block_comment = false;

    for line in text.lines() {
        total_lines += 1;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            _blank_lines += 1;
            continue;
        }

        if in_block_comment {
            _comment_lines += 1;
            if trimmed.contains("*/") {
                in_block_comment = false;
            }
            continue;
        }

        if trimmed.starts_with("/*") {
            _comment_lines += 1;
            if !trimmed.contains("*/") {
                in_block_comment = true;
            }
            continue;
        }

        if is_single_line_comment(trimmed, path) {
            _comment_lines += 1;
            continue;
        }

        code_lines += 1;
        let spaces = leading_indent_width(line);
        indent_sum += spaces;
        let nesting = spaces / 4;
        if nesting > max_nesting {
            max_nesting = nesting;
        }

        branch_tokens += count_branch_tokens(trimmed);
    }

    let mean_indent = if code_lines > 0 {
        indent_sum as f64 / code_lines as f64
    } else {
        0.0
    };

    // Composite complexity score combining logical size, nesting, and branching.
    let size_factor = (code_lines as f64 + 1.0).ln() * 2.5;
    let indent_factor = mean_indent * 1.4;
    let branch_factor = (branch_tokens as f64 + 1.0).sqrt() * 2.2;
    let nesting_factor = max_nesting as f64 * 1.8;
    let raw_score = (size_factor + indent_factor + branch_factor + nesting_factor).max(0.0);

    FileComplexity {
        total_lines,
        #[cfg(test)]
        code_lines,
        #[cfg(test)]
        comment_lines: _comment_lines,
        #[cfg(test)]
        blank_lines: _blank_lines,
        max_nesting,
        branch_tokens,
        complexity_score: round2(raw_score),
    }
}

fn leading_indent_width(line: &str) -> u64 {
    let mut width = 0u64;
    for ch in line.chars() {
        match ch {
            ' ' => width += 1,
            '\t' => width += 4,
            _ => break,
        }
    }
    width
}

fn is_single_line_comment(trimmed: &str, path: &str) -> bool {
    if trimmed.starts_with("//") || trimmed.starts_with("///") || trimmed.starts_with("//! ") {
        return true;
    }
    if trimmed.starts_with('#') {
        let lower = path.to_ascii_lowercase();
        let is_c_like = lower.ends_with(".c")
            || lower.ends_with(".h")
            || lower.ends_with(".cpp")
            || lower.ends_with(".hpp")
            || lower.ends_with(".rs");
        // Ignore C preprocessor directives and Rust attributes.
        if !is_c_like || trimmed.starts_with("# ") {
            return true;
        }
    }
    trimmed.starts_with("--") && path.to_ascii_lowercase().ends_with(".sql")
}

fn count_branch_tokens(line: &str) -> u64 {
    let mut count = 0u64;
    // Count word-boundary control-flow keywords.
    for token in line.split(|c: char| !c.is_alphanumeric() && c != '_') {
        if BRANCH_KEYWORDS.contains(&token) {
            count += 1;
        }
    }
    // Count short-circuit logical operators and ternary operators.
    count += line.matches("&&").count() as u64;
    count += line.matches("||").count() as u64;
    count
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn analyzes_nested_code_higher_than_flat_code() {
        let flat = "fn add(a: i32, b: i32) -> i32 {\n    a + b\n}\n";
        let nested = r#"
// complex decision tree
fn classify(x: i32, y: i32) -> &'static str {
    if x > 0 {
        if y > 0 && x != y {
            match x {
                1..=10 => "small",
                _ => {
                    for i in 0..x {
                        if i % 2 == 0 || i == 3 {
                            return "even";
                        }
                    }
                    "large"
                }
            }
        } else {
            "mixed"
        }
    } else {
        "nonpos"
    }
}
"#;
        let c_flat = analyze_source("math.rs", flat);
        let c_nested = analyze_source("classify.rs", nested);
        assert!(c_nested.complexity_score > c_flat.complexity_score);
        assert!(c_nested.max_nesting > c_flat.max_nesting);
        assert!(c_nested.branch_tokens >= 5);
        assert_eq!(c_nested.comment_lines, 1);
    }

    #[test]
    fn handles_block_comments_and_blank_lines() {
        let src = "/* header\n * line 2\n */\n\nfn main() {}\n";
        let c = analyze_source("main.rs", src);
        assert_eq!(c.total_lines, 5);
        assert_eq!(c.comment_lines, 3);
        assert_eq!(c.blank_lines, 1);
        assert_eq!(c.code_lines, 1);
    }
}
