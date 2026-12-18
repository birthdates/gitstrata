//! Knowledge ownership & bus-factor analysis with exponential time decay.

use crate::model::{
    parent_dir, round4, top_level_dir, AuthorShare, Commit, DirectoryOwnership, FileOwnership,
    RiskTier,
};
use std::collections::{HashMap, HashSet};

#[derive(Default)]
struct AuthorAccum {
    commits: u64,
    churn: u64,
    decayed: f64,
    last_active: i64,
}

/// Compute per-file and per-directory ownership metrics.
pub fn compute_ownership(
    commits: &[Commit],
    reference_ts: i64,
    half_life_days: f64,
) -> (Vec<FileOwnership>, Vec<DirectoryOwnership>) {
    let decay_lambda = if half_life_days > 0.0 {
        std::f64::consts::LN_2 / half_life_days
    } else {
        0.0
    };

    let mut per_file: HashMap<String, HashMap<String, AuthorAccum>> = HashMap::new();
    let mut dir_churn: HashMap<String, HashMap<String, u64>> = HashMap::new();
    let mut dir_authors: HashMap<String, HashSet<String>> = HashMap::new();

    for c in commits {
        let age_days = ((reference_ts - c.timestamp).max(0) as f64) / 86_400.0;
        let weight = (-decay_lambda * age_days).exp().max(0.01);

        for fc in &c.files {
            if fc.is_binary {
                continue;
            }
            let lines = fc.total_lines().max(1);
            let file_map = per_file.entry(fc.path.clone()).or_default();
            let acc = file_map.entry(c.author_name.clone()).or_default();
            acc.commits += 1;
            acc.churn += lines;
            acc.decayed += lines as f64 * weight;
            if c.timestamp > acc.last_active {
                acc.last_active = c.timestamp;
            }

            let tdir = top_level_dir(&fc.path);
            *dir_churn
                .entry(tdir.clone())
                .or_default()
                .entry(c.author_name.clone())
                .or_insert(0) += lines;
            dir_authors
                .entry(tdir)
                .or_default()
                .insert(c.author_name.clone());
        }
    }

    let mut files = Vec::with_capacity(per_file.len());
    let mut dir_bf1_counts: HashMap<String, u64> = HashMap::new();
    let mut dir_file_counts: HashMap<String, u64> = HashMap::new();

    for (path, author_map) in per_file {
        let total_commits: u64 = author_map.values().map(|a| a.commits).sum();
        let total_churn: u64 = author_map.values().map(|a| a.churn).sum();
        let total_decayed: f64 = author_map.values().map(|a| a.decayed).sum();
        let last_owner_active = author_map
            .values()
            .map(|a| a.last_active)
            .max()
            .unwrap_or(0);

        let mut shares: Vec<AuthorShare> = author_map
            .into_iter()
            .map(|(author, acc)| AuthorShare {
                author,
                commits: acc.commits,
                churn: acc.churn,
                share: round4(acc.churn as f64 / total_churn.max(1) as f64),
                decayed_share: round4(acc.decayed / total_decayed.max(0.0001)),
            })
            .collect();

        shares.sort_by(|a, b| {
            b.decayed_share
                .partial_cmp(&a.decayed_share)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| b.churn.cmp(&a.churn))
        });

        let bus_factor_50 = bus_factor(&shares, 0.50);
        let bus_factor_80 = bus_factor(&shares, 0.80);
        let primary_owner = shares.first().map(|s| s.author.clone()).unwrap_or_default();
        let primary_share = shares.first().map(|s| s.share).unwrap_or(0.0);

        let knowledge_risk = if bus_factor_50 <= 1 && primary_share >= 0.75 && total_commits >= 3 {
            RiskTier::Critical
        } else if bus_factor_50 <= 1 && total_commits >= 2 {
            RiskTier::High
        } else if bus_factor_80 <= 1 {
            RiskTier::Medium
        } else {
            RiskTier::Low
        };

        let tdir = top_level_dir(&path);
        *dir_file_counts.entry(tdir.clone()).or_insert(0) += 1;
        if bus_factor_50 <= 1 {
            *dir_bf1_counts.entry(tdir).or_insert(0) += 1;
        }

        // Keep top 6 authors per file to bound report payload size on large monorepos.
        shares.truncate(6);

        files.push(FileOwnership {
            directory: parent_dir(&path),
            path,
            total_commits,
            total_churn,
            bus_factor_50,
            bus_factor_80,
            primary_owner,
            primary_share,
            last_owner_active,
            knowledge_risk,
            authors: shares,
        });
    }

    files.sort_by(|a, b| {
        b.knowledge_risk
            .cmp(&a.knowledge_risk)
            .then_with(|| {
                b.primary_share
                    .partial_cmp(&a.primary_share)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .then_with(|| b.total_commits.cmp(&a.total_commits))
            .then_with(|| a.path.cmp(&b.path))
    });

    let mut dirs = Vec::with_capacity(dir_churn.len());
    for (directory, map) in dir_churn {
        let total: u64 = map.values().sum();
        let (primary_owner, primary_val) =
            map.into_iter().max_by_key(|(_, v)| *v).unwrap_or_default();
        dirs.push(DirectoryOwnership {
            files: *dir_file_counts.get(&directory).unwrap_or(&0),
            total_churn: total,
            bus_factor_1_files: *dir_bf1_counts.get(&directory).unwrap_or(&0),
            primary_owner,
            primary_share: round4(primary_val as f64 / total.max(1) as f64),
            author_count: dir_authors
                .get(&directory)
                .map(|s| s.len() as u64)
                .unwrap_or(0),
            directory,
        });
    }

    dirs.sort_by(|a, b| {
        b.bus_factor_1_files
            .cmp(&a.bus_factor_1_files)
            .then_with(|| b.total_churn.cmp(&a.total_churn))
            .then_with(|| a.directory.cmp(&b.directory))
    });

    (files, dirs)
}

fn bus_factor(sorted_shares: &[AuthorShare], threshold: f64) -> u64 {
    let mut acc = 0.0;
    let mut count = 0u64;
    for s in sorted_shares {
        acc += s.share;
        count += 1;
        if acc >= threshold {
            break;
        }
    }
    count
}
