//! Temporal coupling analysis: finds pairs of files that repeatedly change together.

use crate::model::{parent_dir, round4, Commit, CouplingEdge};
use std::collections::{BTreeSet, HashMap};

/// Compute pairwise temporal coupling across commit history.
///
/// Commits touching more than `max_changeset` files are skipped to avoid noisy
/// bulk formatting or rename commits polluting the coupling graph.
/// Returns `(edges, skipped_bulk_commits)`.
pub fn compute_coupling(
    commits: &[Commit],
    max_changeset: usize,
    min_shared: u64,
    min_confidence: f64,
) -> (Vec<CouplingEdge>, u64) {
    let mut file_commits: HashMap<String, u64> = HashMap::new();
    let mut pair_counts: HashMap<(String, String), u64> = HashMap::new();
    let mut skipped_bulk = 0u64;

    for c in commits {
        let unique: Vec<String> = c
            .files
            .iter()
            .filter(|f| !f.is_binary)
            .map(|f| f.path.clone())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();

        if unique.len() > max_changeset {
            skipped_bulk += 1;
            continue;
        }

        for path in &unique {
            *file_commits.entry(path.clone()).or_insert(0) += 1;
        }

        for i in 0..unique.len() {
            for j in (i + 1)..unique.len() {
                let key = (unique[i].clone(), unique[j].clone());
                *pair_counts.entry(key).or_insert(0) += 1;
            }
        }
    }

    let mut edges = Vec::new();
    for ((a, b), shared) in pair_counts {
        if shared < min_shared {
            continue;
        }
        let ca = *file_commits.get(&a).unwrap_or(&shared);
        let cb = *file_commits.get(&b).unwrap_or(&shared);
        let union = ca + cb - shared;
        if union == 0 {
            continue;
        }

        let jaccard = shared as f64 / union as f64;
        let min_c = ca.min(cb).max(1) as f64;
        let confidence = shared as f64 / min_c;

        if confidence < min_confidence {
            continue;
        }

        let cross_directory = parent_dir(&a) != parent_dir(&b);
        edges.push(CouplingEdge {
            file_a: a,
            file_b: b,
            shared_commits: shared,
            commits_a: ca,
            commits_b: cb,
            jaccard: round4(jaccard),
            confidence: round4(confidence),
            a_to_b: round4(shared as f64 / ca.max(1) as f64),
            b_to_a: round4(shared as f64 / cb.max(1) as f64),
            cross_directory,
        });
    }

    edges.sort_by(|x, y| {
        y.confidence
            .partial_cmp(&x.confidence)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| y.shared_commits.cmp(&x.shared_commits))
            .then_with(|| {
                y.jaccard
                    .partial_cmp(&x.jaccard)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .then_with(|| x.file_a.cmp(&y.file_a))
    });

    (edges, skipped_bulk)
}
