//! Commit timeline, activity heatmap, weekly velocity, and author leaderboard.

use crate::model::{round2, round4, AuthorSummary, Commit, DayBucket, TimelineSummary, WeekBucket};
use std::collections::{BTreeMap, HashMap, HashSet};

/// Compute timeline buckets, conventional-commit breakdown, and author stats.
pub fn compute_timeline(commits: &[Commit]) -> TimelineSummary {
    let mut daily_map: BTreeMap<i64, (u64, u64)> = BTreeMap::new();
    let mut weekly_map: BTreeMap<i64, (u64, u64, u64, HashSet<String>)> = BTreeMap::new();
    let mut commit_types: BTreeMap<String, u64> = BTreeMap::new();

    struct AuthorAcc {
        commits: u64,
        additions: u64,
        deletions: u64,
        files: HashSet<String>,
        first_seen: i64,
        last_seen: i64,
    }
    let mut author_map: HashMap<String, AuthorAcc> = HashMap::new();
    let mut total_files_touched = 0u64;

    for c in commits {
        let day_idx = c.timestamp.div_euclid(86_400);
        // Align weekly buckets to Monday (Unix epoch 1970-01-01 was Thursday = 3).
        let week_day_idx = day_idx - (day_idx + 3).rem_euclid(7);

        let mut add = 0u64;
        let mut del = 0u64;
        for f in &c.files {
            if !f.is_binary {
                add += f.additions;
                del += f.deletions;
            }
        }
        let churn = add + del;
        total_files_touched += c.files.len() as u64;

        let d_entry = daily_map.entry(day_idx).or_insert((0, 0));
        d_entry.0 += 1;
        d_entry.1 += churn;

        let w_entry = weekly_map
            .entry(week_day_idx)
            .or_insert_with(|| (0, 0, 0, HashSet::new()));
        w_entry.0 += 1;
        w_entry.1 += add;
        w_entry.2 += del;
        w_entry.3.insert(c.author_name.clone());

        let kind = classify_commit(&c.subject);
        *commit_types.entry(kind.to_string()).or_insert(0) += 1;

        let a_entry = author_map
            .entry(c.author_name.clone())
            .or_insert_with(|| AuthorAcc {
                commits: 0,
                additions: 0,
                deletions: 0,
                files: HashSet::new(),
                first_seen: c.timestamp,
                last_seen: c.timestamp,
            });
        a_entry.commits += 1;
        a_entry.additions += add;
        a_entry.deletions += del;
        for f in &c.files {
            a_entry.files.insert(f.path.clone());
        }
        if c.timestamp < a_entry.first_seen {
            a_entry.first_seen = c.timestamp;
        }
        if c.timestamp > a_entry.last_seen {
            a_entry.last_seen = c.timestamp;
        }
    }

    let daily: Vec<DayBucket> = daily_map
        .iter()
        .map(|(&day_idx, &(count, churn))| {
            let ts = day_idx * 86_400;
            DayBucket {
                date: format_unix_date(ts),
                timestamp: ts,
                commits: count,
                churn,
            }
        })
        .collect();

    let active_days = daily.len() as u64;
    let longest_streak_days = compute_longest_streak(&daily_map);

    let weekly: Vec<WeekBucket> = weekly_map
        .into_iter()
        .map(
            |(week_day_idx, (count, additions, deletions, authors))| WeekBucket {
                week_start: format_unix_date(week_day_idx * 86_400),
                commits: count,
                additions,
                deletions,
                active_authors: authors.len() as u64,
            },
        )
        .collect();

    let total_commits = commits.len() as u64;
    let mut authors: Vec<AuthorSummary> = author_map
        .into_iter()
        .map(|(name, acc)| AuthorSummary {
            name,
            commits: acc.commits,
            additions: acc.additions,
            deletions: acc.deletions,
            files_touched: acc.files.len() as u64,
            share: round4(acc.commits as f64 / total_commits.max(1) as f64),
            first_seen: acc.first_seen,
            last_seen: acc.last_seen,
        })
        .collect();

    authors.sort_by(|a, b| b.commits.cmp(&a.commits).then_with(|| a.name.cmp(&b.name)));

    let avg_files_per_commit = if total_commits > 0 {
        round2(total_files_touched as f64 / total_commits as f64)
    } else {
        0.0
    };

    TimelineSummary {
        daily,
        weekly,
        commit_types,
        authors,
        active_days,
        longest_streak_days,
        avg_files_per_commit,
    }
}

/// Classify a commit subject using Conventional Commit prefixes with sensible fallbacks.
pub fn classify_commit(subject: &str) -> &'static str {
    let lower = subject.trim().to_ascii_lowercase();
    let prefix = lower.split(['(', ':', '!']).next().unwrap_or("").trim();

    match prefix {
        "feat" | "feature" | "add" => "feat",
        "fix" | "bugfix" | "hotfix" => "fix",
        "refactor" | "cleanup" | "restructure" => "refactor",
        "test" | "tests" => "test",
        "docs" | "doc" => "docs",
        "perf" | "optimize" => "perf",
        "chore" | "build" | "ci" | "deps" | "style" | "revert" => "chore",
        _ => {
            if lower.contains("fix") || lower.contains("bug") {
                "fix"
            } else if lower.contains("test") {
                "test"
            } else if lower.contains("doc") || lower.contains("readme") {
                "docs"
            } else if lower.contains("refactor") {
                "refactor"
            } else {
                "other"
            }
        }
    }
}

fn compute_longest_streak(daily_map: &BTreeMap<i64, (u64, u64)>) -> u64 {
    let mut longest = 0u64;
    let mut current = 0u64;
    let mut prev: Option<i64> = None;

    for &day_idx in daily_map.keys() {
        if let Some(p) = prev {
            if day_idx == p + 1 {
                current += 1;
            } else {
                current = 1;
            }
        } else {
            current = 1;
        }
        if current > longest {
            longest = current;
        }
        prev = Some(day_idx);
    }
    longest
}

/// Convert a Unix timestamp (seconds) into `YYYY-MM-DD` (UTC) using Howard Hinnant's algorithm.
pub fn format_unix_date(ts: i64) -> String {
    let z = ts.div_euclid(86_400) + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    format!("{year:04}-{m:02}-{d:02}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_known_dates() {
        assert_eq!(format_unix_date(0), "1970-01-01");
        assert_eq!(format_unix_date(1_700_000_000), "2023-11-14");
    }

    #[test]
    fn classifies_conventional_commits() {
        assert_eq!(classify_commit("feat(auth): add oauth"), "feat");
        assert_eq!(classify_commit("fix!: prevent panic"), "fix");
        assert_eq!(classify_commit("refactor: simplify parser"), "refactor");
        assert_eq!(classify_commit("docs: update README"), "docs");
        assert_eq!(classify_commit("ci: cache cargo target"), "chore");
    }
}
