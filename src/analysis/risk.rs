//! Diff / PR Risk Scorer: evaluates a changeset against hotspots, coupling, and bus factor.

use crate::model::{
    round2, CouplingEdge, FileChange, FileOwnership, HotspotEntry, RiskFinding, RiskReport,
    RiskTier,
};
use std::collections::{HashMap, HashSet};

/// Score a set of changed files (e.g., working tree diff or PR branch range).
pub fn score_diff(
    target: &str,
    changed: &[FileChange],
    hotspots: &[HotspotEntry],
    coupling: &[CouplingEdge],
    ownership: &[FileOwnership],
) -> RiskReport {
    let changed_set: HashSet<&str> = changed.iter().map(|f| f.path.as_str()).collect();
    let hotspot_map: HashMap<&str, &HotspotEntry> =
        hotspots.iter().map(|h| (h.path.as_str(), h)).collect();
    let owner_map: HashMap<&str, &FileOwnership> =
        ownership.iter().map(|o| (o.path.as_str(), o)).collect();

    let mut additions = 0u64;
    let mut deletions = 0u64;
    let mut findings = Vec::new();
    let mut total_points = 0.0f64;

    for fc in changed {
        if fc.is_binary {
            continue;
        }
        additions += fc.additions;
        deletions += fc.deletions;

        // 1. Hotspot touch check.
        if let Some(h) = hotspot_map.get(fc.path.as_str()) {
            if h.score >= 50.0 {
                let pts = (h.score * 0.28).min(28.0);
                total_points += pts;
                findings.push(RiskFinding {
                    kind: "hotspot".to_string(),
                    severity: h.tier,
                    path: fc.path.clone(),
                    related_path: None,
                    message: format!(
                        "Modifies a {} hotspot (score {:.1}/100, {} commits, complexity {:.1})",
                        h.tier.as_str(),
                        h.score,
                        h.commits,
                        h.complexity
                    ),
                    points: round2(pts),
                });
            }
        }

        // 2. Bus-factor / knowledge silo check.
        if let Some(own) = owner_map.get(fc.path.as_str()) {
            if own.bus_factor_50 <= 1 && own.primary_share >= 0.70 && own.total_commits >= 3 {
                let pts = 11.0;
                total_points += pts;
                findings.push(RiskFinding {
                    kind: "bus_factor".to_string(),
                    severity: RiskTier::High,
                    path: fc.path.clone(),
                    related_path: None,
                    message: format!(
                        "Knowledge silo (bus factor = 1): {} owns {:.0}% of churn — request their review",
                        own.primary_owner,
                        own.primary_share * 100.0
                    ),
                    points: pts,
                });
            }
        }

        // 3. Large single-file diff check.
        let file_delta = fc.total_lines();
        if file_delta >= 150 {
            let pts = (file_delta as f64 / 50.0).clamp(4.0, 12.0);
            total_points += pts;
            findings.push(RiskFinding {
                kind: "large_diff".to_string(),
                severity: RiskTier::Medium,
                path: fc.path.clone(),
                related_path: None,
                message: format!(
                    "Large modification (+{} / -{} lines) increases review fatigue",
                    fc.additions, fc.deletions
                ),
                points: round2(pts),
            });
        }
    }

    // 4. Missing temporally coupled partner check.
    let mut warned_pairs: HashSet<(String, String)> = HashSet::new();
    for edge in coupling {
        if edge.confidence < 0.55 || edge.shared_commits < 3 {
            continue;
        }
        let a_in = changed_set.contains(edge.file_a.as_str());
        let b_in = changed_set.contains(edge.file_b.as_str());
        if a_in ^ b_in {
            let (modified, missing, pct) = if a_in {
                (&edge.file_a, &edge.file_b, edge.a_to_b * 100.0)
            } else {
                (&edge.file_b, &edge.file_a, edge.b_to_a * 100.0)
            };
            if pct < 45.0 {
                continue;
            }
            let key = (modified.clone(), missing.clone());
            if !warned_pairs.insert(key) {
                continue;
            }
            let pts = (pct / 6.0).clamp(6.0, 18.0);
            total_points += pts;
            findings.push(RiskFinding {
                kind: "missing_coupling".to_string(),
                severity: if pct >= 70.0 {
                    RiskTier::Critical
                } else {
                    RiskTier::High
                },
                path: modified.clone(),
                related_path: Some(missing.clone()),
                message: format!(
                    "Temporally coupled with {} ({:.0}% co-change across {} commits), which was NOT modified",
                    missing, pct, edge.shared_commits
                ),
                points: round2(pts),
            });
        }
    }

    findings.sort_by(|a, b| {
        b.points
            .partial_cmp(&a.points)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.path.cmp(&b.path))
    });

    let score = round2(total_points.min(100.0));
    RiskReport {
        target: target.to_string(),
        files_changed: changed.len() as u64,
        additions,
        deletions,
        score,
        tier: RiskTier::from_score(score),
        findings,
    }
}
