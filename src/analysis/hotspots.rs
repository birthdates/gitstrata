//! Hotspot analysis: ranks files by normalized (churn × structural complexity).

use crate::model::{parent_dir, round2, Commit, FileComplexity, HotspotEntry, RiskTier};
use std::collections::{HashMap, HashSet};

#[derive(Default)]
struct FileStats {
    commits: u64,
    additions: u64,
    deletions: u64,
    authors: HashSet<String>,
    author_churn: HashMap<String, u64>,
    last_modified: i64,
}

/// Compute ranked hotspot entries across all non-binary file changes.
pub fn compute_hotspots(
    commits: &[Commit],
    complexities: &HashMap<String, FileComplexity>,
) -> Vec<HotspotEntry> {
    let mut stats: HashMap<String, FileStats> = HashMap::new();

    for c in commits {
        for fc in &c.files {
            if fc.is_binary {
                continue;
            }
            let entry = stats.entry(fc.path.clone()).or_default();
            entry.commits += 1;
            entry.additions += fc.additions;
            entry.deletions += fc.deletions;
            entry.authors.insert(c.author_name.clone());
            *entry.author_churn.entry(c.author_name.clone()).or_insert(0) +=
                fc.total_lines().max(1);
            if c.timestamp > entry.last_modified {
                entry.last_modified = c.timestamp;
            }
        }
    }

    let mut raw_entries: Vec<(HotspotEntry, f64)> = Vec::with_capacity(stats.len());
    let mut max_raw = 0.0f64;

    for (path, st) in stats {
        let churn = st.additions + st.deletions;
        let cx = complexities.get(&path);
        let loc = cx.map(|c| c.total_lines).unwrap_or(0);
        let complexity = cx.map(|c| c.complexity_score).unwrap_or_else(|| {
            // Fallback heuristic when a file was deleted or not on disk.
            ((churn as f64 / st.commits.max(1) as f64) + 1.0).ln() * 3.0
        });
        let max_nesting = cx.map(|c| c.max_nesting).unwrap_or(0);
        let branch_tokens = cx.map(|c| c.branch_tokens).unwrap_or(0);

        let top_author = st
            .author_churn
            .into_iter()
            .max_by_key(|(_, v)| *v)
            .map(|(k, _)| k)
            .unwrap_or_default();

        // Combine commit frequency, line churn, and complexity into a raw hotspot metric.
        let frequency_weight = (st.commits as f64).powf(0.85);
        let churn_weight = (churn as f64 + 1.0).ln();
        let raw_score = frequency_weight * churn_weight * complexity.max(1.0);
        if raw_score > max_raw {
            max_raw = raw_score;
        }

        let directory = parent_dir(&path);
        raw_entries.push((
            HotspotEntry {
                path,
                directory,
                commits: st.commits,
                lines_added: st.additions,
                lines_deleted: st.deletions,
                churn,
                loc,
                complexity: round2(complexity),
                max_nesting,
                branch_tokens,
                score: 0.0,
                tier: RiskTier::Low,
                authors: st.authors.len() as u64,
                last_modified: st.last_modified,
                top_author,
            },
            raw_score,
        ));
    }

    let mut result: Vec<HotspotEntry> = raw_entries
        .into_iter()
        .map(|(mut entry, raw)| {
            let norm = if max_raw > 0.0 {
                (raw / max_raw) * 100.0
            } else {
                0.0
            };
            entry.score = round2(norm);
            entry.tier = RiskTier::from_score(entry.score);
            entry
        })
        .collect();

    result.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| b.commits.cmp(&a.commits))
            .then_with(|| a.path.cmp(&b.path))
    });
    result
}
