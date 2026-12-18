//! Core domain types shared across ingestion, analysis, rendering, and the HTTP server.

use std::collections::BTreeMap;

/// A single file change recorded in a commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileChange {
    pub path: String,
    pub additions: u64,
    pub deletions: u64,
    pub is_binary: bool,
}

impl FileChange {
    pub fn total_lines(&self) -> u64 {
        self.additions.saturating_add(self.deletions)
    }
}

/// A parsed commit with timestamp, author, subject, and changed files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Commit {
    pub hash: String,
    pub short_hash: String,
    pub author_name: String,
    pub author_email: String,
    pub timestamp: i64,
    pub subject: String,
    pub files: Vec<FileChange>,
}

/// File complexity metrics estimated from source text.
#[derive(Debug, Clone, Default)]
pub struct FileComplexity {
    pub total_lines: u64,
    #[cfg(test)]
    pub code_lines: u64,
    #[cfg(test)]
    pub comment_lines: u64,
    #[cfg(test)]
    pub blank_lines: u64,
    pub max_nesting: u64,
    pub branch_tokens: u64,
    pub complexity_score: f64,
}

/// Qualitative risk classification for hotspots and PR diffs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RiskTier {
    Low,
    Medium,
    High,
    Critical,
}

impl RiskTier {
    pub fn as_str(&self) -> &'static str {
        match self {
            RiskTier::Low => "low",
            RiskTier::Medium => "medium",
            RiskTier::High => "high",
            RiskTier::Critical => "critical",
        }
    }

    pub fn from_score(score: f64) -> Self {
        if score >= 75.0 {
            RiskTier::Critical
        } else if score >= 50.0 {
            RiskTier::High
        } else if score >= 25.0 {
            RiskTier::Medium
        } else {
            RiskTier::Low
        }
    }
}

/// Hotspot metrics for a single tracked file.
#[derive(Debug, Clone)]
pub struct HotspotEntry {
    pub path: String,
    pub directory: String,
    pub commits: u64,
    pub lines_added: u64,
    pub lines_deleted: u64,
    pub churn: u64,
    pub loc: u64,
    pub complexity: f64,
    pub max_nesting: u64,
    pub branch_tokens: u64,
    pub score: f64,
    pub tier: RiskTier,
    pub authors: u64,
    pub last_modified: i64,
    pub top_author: String,
}

/// Pairwise temporal coupling between two files that change together.
#[derive(Debug, Clone)]
pub struct CouplingEdge {
    pub file_a: String,
    pub file_b: String,
    pub shared_commits: u64,
    pub commits_a: u64,
    pub commits_b: u64,
    /// Jaccard similarity: shared / (a + b - shared)
    pub jaccard: f64,
    /// Directional confidence: shared / min(a, b)
    pub confidence: f64,
    /// Percentage of A's commits that also touched B
    pub a_to_b: f64,
    /// Percentage of B's commits that also touched A
    pub b_to_a: f64,
    pub cross_directory: bool,
}

/// Author share on a specific file.
#[derive(Debug, Clone)]
pub struct AuthorShare {
    pub author: String,
    pub commits: u64,
    pub churn: u64,
    pub share: f64,
    pub decayed_share: f64,
}

/// Ownership and bus-factor assessment for a single file.
#[derive(Debug, Clone)]
pub struct FileOwnership {
    pub path: String,
    pub directory: String,
    pub total_commits: u64,
    pub total_churn: u64,
    pub bus_factor_50: u64,
    pub bus_factor_80: u64,
    pub primary_owner: String,
    pub primary_share: f64,
    pub last_owner_active: i64,
    pub knowledge_risk: RiskTier,
    pub authors: Vec<AuthorShare>,
}

/// Aggregated ownership summary per top-level directory.
#[derive(Debug, Clone)]
pub struct DirectoryOwnership {
    pub directory: String,
    pub files: u64,
    pub total_churn: u64,
    pub bus_factor_1_files: u64,
    pub primary_owner: String,
    pub primary_share: f64,
    pub author_count: u64,
}

/// Daily bucket for the commit activity heatmap.
#[derive(Debug, Clone)]
pub struct DayBucket {
    pub date: String,
    pub timestamp: i64,
    pub commits: u64,
    pub churn: u64,
}

/// Weekly bucket for velocity & churn trends.
#[derive(Debug, Clone)]
pub struct WeekBucket {
    pub week_start: String,
    pub commits: u64,
    pub additions: u64,
    pub deletions: u64,
    pub active_authors: u64,
}

/// Author leaderboard entry.
#[derive(Debug, Clone)]
pub struct AuthorSummary {
    pub name: String,
    pub commits: u64,
    pub additions: u64,
    pub deletions: u64,
    pub files_touched: u64,
    pub share: f64,
    pub first_seen: i64,
    pub last_seen: i64,
}

/// Timeline & conventional-commit summary.
#[derive(Debug, Clone)]
pub struct TimelineSummary {
    pub daily: Vec<DayBucket>,
    pub weekly: Vec<WeekBucket>,
    pub commit_types: BTreeMap<String, u64>,
    pub authors: Vec<AuthorSummary>,
    pub active_days: u64,
    pub longest_streak_days: u64,
    pub avg_files_per_commit: f64,
}

/// Individual finding emitted by the diff / PR risk scorer.
#[derive(Debug, Clone)]
pub struct RiskFinding {
    pub kind: String,
    pub severity: RiskTier,
    pub path: String,
    pub related_path: Option<String>,
    pub message: String,
    pub points: f64,
}

/// Overall diff / PR risk report.
#[derive(Debug, Clone)]
pub struct RiskReport {
    pub target: String,
    pub files_changed: u64,
    pub additions: u64,
    pub deletions: u64,
    pub score: f64,
    pub tier: RiskTier,
    pub findings: Vec<RiskFinding>,
}

/// Analysis configuration parameters.
#[derive(Debug, Clone)]
pub struct AnalysisConfig {
    pub max_changeset: usize,
    pub min_shared_commits: u64,
    pub min_coupling_confidence: f64,
    pub half_life_days: f64,
    pub since: Option<String>,
}

impl Default for AnalysisConfig {
    fn default() -> Self {
        Self {
            max_changeset: 35,
            min_shared_commits: 2,
            min_coupling_confidence: 0.35,
            half_life_days: 90.0,
            since: None,
        }
    }
}

/// Summary KPIs at the top of a report.
#[derive(Debug, Clone)]
pub struct ReportSummary {
    pub repo_name: String,
    pub is_demo: bool,
    pub generated_at: i64,
    pub range_start: i64,
    pub range_end: i64,
    pub total_commits: u64,
    pub skipped_bulk_commits: u64,
    pub total_files: u64,
    pub total_authors: u64,
    pub total_loc: u64,
    pub total_churn: u64,
    pub critical_hotspots: u64,
    pub high_hotspots: u64,
    pub coupled_pairs: u64,
    pub bus_factor_1_files: u64,
    pub overall_health_score: f64,
}

/// Complete analysis artifact consumed by terminal, HTML, JSON, and server outputs.
#[derive(Debug, Clone)]
pub struct AnalysisReport {
    pub summary: ReportSummary,
    pub hotspots: Vec<HotspotEntry>,
    pub coupling: Vec<CouplingEdge>,
    pub ownership: Vec<FileOwnership>,
    pub directory_ownership: Vec<DirectoryOwnership>,
    pub timeline: TimelineSummary,
    pub risk: Option<RiskReport>,
}

/// Extract the directory portion of a POSIX-style relative repository path.
pub fn parent_dir(path: &str) -> String {
    match path.rfind('/') {
        Some(idx) => path[..idx].to_string(),
        None => ".".to_string(),
    }
}

/// Extract the first directory segment (for high-level ownership grouping).
pub fn top_level_dir(path: &str) -> String {
    match path.find('/') {
        Some(idx) => path[..idx].to_string(),
        None => "(root)".to_string(),
    }
}

/// Round a floating point value to 2 decimal places, guarding against NaN/Inf.
pub fn round2(v: f64) -> f64 {
    if !v.is_finite() {
        0.0
    } else {
        (v * 100.0).round() / 100.0
    }
}

/// Round a floating point value to 4 decimal places, guarding against NaN/Inf.
pub fn round4(v: f64) -> f64 {
    if !v.is_finite() {
        0.0
    } else {
        (v * 10000.0).round() / 10000.0
    }
}
