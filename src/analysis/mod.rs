//! Analysis pipeline orchestration and RFC 8259 JSON serialization.

pub mod coupling;
pub mod hotspots;
pub mod ownership;
pub mod risk;
pub mod timeline;

use crate::complexity;
use crate::demo;
use crate::git;
use crate::json::JsonWriter;
use crate::model::{
    round2, AnalysisConfig, AnalysisReport, Commit, FileChange, FileComplexity, ReportSummary,
};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

pub fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(1_766_000_000)
}

/// Analyze a real Git repository on disk.
pub fn analyze_repo(
    path: &Path,
    cfg: &AnalysisConfig,
    include_risk: bool,
    diff_range: Option<&str>,
) -> Result<AnalysisReport, String> {
    let root = git::repo_root(path)?;
    let name = git::repo_name(&root);
    let commits = git::read_history(&root, cfg.since.as_deref())?;

    let mut unique_paths: HashSet<String> = HashSet::new();
    for c in &commits {
        for f in &c.files {
            if !f.is_binary {
                unique_paths.insert(f.path.clone());
            }
        }
    }

    let mut complexities = HashMap::new();
    for rel in &unique_paths {
        if let Some(cx) = complexity::analyze_file(&root, rel) {
            complexities.insert(rel.clone(), cx);
        }
    }

    let risk_input = if include_risk {
        git::read_diff(&root, diff_range).ok()
    } else {
        None
    };

    Ok(build_report(
        &name,
        false,
        &commits,
        &complexities,
        cfg,
        risk_input
            .as_ref()
            .map(|(label, files)| (label.as_str(), files.as_slice())),
    ))
}

/// Build an analysis report from the built-in deterministic demo dataset.
pub fn analyze_demo(cfg: &AnalysisConfig) -> AnalysisReport {
    let ds = demo::generate_demo_dataset(now_unix());
    build_report(
        &ds.repo_name,
        true,
        &ds.commits,
        &ds.complexities,
        cfg,
        Some((&ds.diff_target, &ds.diff_files)),
    )
}

/// Core pure analysis function shared by real repos, demo mode, and unit tests.
pub fn build_report(
    repo_name: &str,
    is_demo: bool,
    commits: &[Commit],
    complexities: &HashMap<String, FileComplexity>,
    cfg: &AnalysisConfig,
    diff_input: Option<(&str, &[FileChange])>,
) -> AnalysisReport {
    let generated_at = now_unix();
    let range_end = commits
        .iter()
        .map(|c| c.timestamp)
        .max()
        .unwrap_or(generated_at);
    let range_start = commits
        .iter()
        .map(|c| c.timestamp)
        .min()
        .unwrap_or(range_end);

    let hotspots = hotspots::compute_hotspots(commits, complexities);
    let (coupling, skipped_bulk) = coupling::compute_coupling(
        commits,
        cfg.max_changeset,
        cfg.min_shared_commits,
        cfg.min_coupling_confidence,
    );
    let (ownership, directory_ownership) =
        ownership::compute_ownership(commits, range_end, cfg.half_life_days);
    let timeline = timeline::compute_timeline(commits);

    let risk = diff_input
        .map(|(label, files)| risk::score_diff(label, files, &hotspots, &coupling, &ownership));

    let total_loc: u64 = hotspots.iter().map(|h| h.loc).sum();
    let total_churn: u64 = hotspots.iter().map(|h| h.churn).sum();
    let critical_hotspots = hotspots.iter().filter(|h| h.score >= 75.0).count() as u64;
    let high_hotspots = hotspots
        .iter()
        .filter(|h| h.score >= 50.0 && h.score < 75.0)
        .count() as u64;
    let bus_factor_1_files = ownership.iter().filter(|o| o.bus_factor_50 <= 1).count() as u64;

    // Composite codebase health score (0..100, higher is healthier).
    let n_files = hotspots.len().max(1) as f64;
    let hotspot_penalty = ((critical_hotspots * 4 + high_hotspots * 2) as f64 / n_files) * 40.0;
    let silo_penalty = (bus_factor_1_files as f64 / n_files) * 28.0;
    let coupling_penalty = ((coupling.len() as f64) / n_files).min(1.0) * 18.0;
    let overall_health_score =
        round2((100.0 - hotspot_penalty - silo_penalty - coupling_penalty).clamp(10.0, 100.0));

    let summary = ReportSummary {
        repo_name: repo_name.to_string(),
        is_demo,
        generated_at,
        range_start,
        range_end,
        total_commits: commits.len() as u64,
        skipped_bulk_commits: skipped_bulk,
        total_files: hotspots.len() as u64,
        total_authors: timeline.authors.len() as u64,
        total_loc,
        total_churn,
        critical_hotspots,
        high_hotspots,
        coupled_pairs: coupling.len() as u64,
        bus_factor_1_files,
        overall_health_score,
    };

    AnalysisReport {
        summary,
        hotspots,
        coupling,
        ownership,
        directory_ownership,
        timeline,
        risk,
    }
}

/// Serialize an `AnalysisReport` to compact RFC 8259 JSON.
pub fn report_to_json(report: &AnalysisReport) -> String {
    let mut w = JsonWriter::new();
    w.obj(|w, f| {
        w.key("summary", f);
        w.obj(|w, f| {
            let s = &report.summary;
            w.key("repoName", f);
            w.str(&s.repo_name);
            w.key("isDemo", f);
            w.bool(s.is_demo);
            w.key("generatedAt", f);
            w.i64(s.generated_at);
            w.key("rangeStart", f);
            w.i64(s.range_start);
            w.key("rangeEnd", f);
            w.i64(s.range_end);
            w.key("totalCommits", f);
            w.u64(s.total_commits);
            w.key("skippedBulkCommits", f);
            w.u64(s.skipped_bulk_commits);
            w.key("totalFiles", f);
            w.u64(s.total_files);
            w.key("totalAuthors", f);
            w.u64(s.total_authors);
            w.key("totalLoc", f);
            w.u64(s.total_loc);
            w.key("totalChurn", f);
            w.u64(s.total_churn);
            w.key("criticalHotspots", f);
            w.u64(s.critical_hotspots);
            w.key("highHotspots", f);
            w.u64(s.high_hotspots);
            w.key("coupledPairs", f);
            w.u64(s.coupled_pairs);
            w.key("busFactor1Files", f);
            w.u64(s.bus_factor_1_files);
            w.key("overallHealthScore", f);
            w.f64(s.overall_health_score);
        });

        w.key("hotspots", f);
        w.arr(&report.hotspots, |w, h| {
            w.obj(|w, f| {
                w.key("path", f);
                w.str(&h.path);
                w.key("directory", f);
                w.str(&h.directory);
                w.key("commits", f);
                w.u64(h.commits);
                w.key("linesAdded", f);
                w.u64(h.lines_added);
                w.key("linesDeleted", f);
                w.u64(h.lines_deleted);
                w.key("churn", f);
                w.u64(h.churn);
                w.key("loc", f);
                w.u64(h.loc);
                w.key("complexity", f);
                w.f64(h.complexity);
                w.key("maxNesting", f);
                w.u64(h.max_nesting);
                w.key("branchTokens", f);
                w.u64(h.branch_tokens);
                w.key("score", f);
                w.f64(h.score);
                w.key("tier", f);
                w.str(h.tier.as_str());
                w.key("authors", f);
                w.u64(h.authors);
                w.key("lastModified", f);
                w.i64(h.last_modified);
                w.key("topAuthor", f);
                w.str(&h.top_author);
            });
        });

        w.key("coupling", f);
        w.arr(&report.coupling, |w, c| {
            w.obj(|w, f| {
                w.key("fileA", f);
                w.str(&c.file_a);
                w.key("fileB", f);
                w.str(&c.file_b);
                w.key("sharedCommits", f);
                w.u64(c.shared_commits);
                w.key("commitsA", f);
                w.u64(c.commits_a);
                w.key("commitsB", f);
                w.u64(c.commits_b);
                w.key("jaccard", f);
                w.f64(c.jaccard);
                w.key("confidence", f);
                w.f64(c.confidence);
                w.key("aToB", f);
                w.f64(c.a_to_b);
                w.key("bToA", f);
                w.f64(c.b_to_a);
                w.key("crossDirectory", f);
                w.bool(c.cross_directory);
            });
        });

        w.key("ownership", f);
        w.arr(&report.ownership, |w, o| {
            w.obj(|w, f| {
                w.key("path", f);
                w.str(&o.path);
                w.key("directory", f);
                w.str(&o.directory);
                w.key("totalCommits", f);
                w.u64(o.total_commits);
                w.key("totalChurn", f);
                w.u64(o.total_churn);
                w.key("busFactor50", f);
                w.u64(o.bus_factor_50);
                w.key("busFactor80", f);
                w.u64(o.bus_factor_80);
                w.key("primaryOwner", f);
                w.str(&o.primary_owner);
                w.key("primaryShare", f);
                w.f64(o.primary_share);
                w.key("lastOwnerActive", f);
                w.i64(o.last_owner_active);
                w.key("knowledgeRisk", f);
                w.str(o.knowledge_risk.as_str());
                w.key("authors", f);
                w.arr(&o.authors, |w, a| {
                    w.obj(|w, f| {
                        w.key("author", f);
                        w.str(&a.author);
                        w.key("commits", f);
                        w.u64(a.commits);
                        w.key("churn", f);
                        w.u64(a.churn);
                        w.key("share", f);
                        w.f64(a.share);
                        w.key("decayedShare", f);
                        w.f64(a.decayed_share);
                    });
                });
            });
        });

        w.key("directoryOwnership", f);
        w.arr(&report.directory_ownership, |w, d| {
            w.obj(|w, f| {
                w.key("directory", f);
                w.str(&d.directory);
                w.key("files", f);
                w.u64(d.files);
                w.key("totalChurn", f);
                w.u64(d.total_churn);
                w.key("busFactor1Files", f);
                w.u64(d.bus_factor_1_files);
                w.key("primaryOwner", f);
                w.str(&d.primary_owner);
                w.key("primaryShare", f);
                w.f64(d.primary_share);
                w.key("authorCount", f);
                w.u64(d.author_count);
            });
        });

        w.key("timeline", f);
        w.obj(|w, f| {
            let t = &report.timeline;
            w.key("activeDays", f);
            w.u64(t.active_days);
            w.key("longestStreakDays", f);
            w.u64(t.longest_streak_days);
            w.key("avgFilesPerCommit", f);
            w.f64(t.avg_files_per_commit);

            w.key("daily", f);
            w.arr(&t.daily, |w, d| {
                w.obj(|w, f| {
                    w.key("date", f);
                    w.str(&d.date);
                    w.key("timestamp", f);
                    w.i64(d.timestamp);
                    w.key("commits", f);
                    w.u64(d.commits);
                    w.key("churn", f);
                    w.u64(d.churn);
                });
            });

            w.key("weekly", f);
            w.arr(&t.weekly, |w, wk| {
                w.obj(|w, f| {
                    w.key("weekStart", f);
                    w.str(&wk.week_start);
                    w.key("commits", f);
                    w.u64(wk.commits);
                    w.key("additions", f);
                    w.u64(wk.additions);
                    w.key("deletions", f);
                    w.u64(wk.deletions);
                    w.key("activeAuthors", f);
                    w.u64(wk.active_authors);
                });
            });

            w.key("commitTypes", f);
            w.obj(|w, f| {
                for (k, v) in &t.commit_types {
                    w.key(k, f);
                    w.u64(*v);
                }
            });

            w.key("authors", f);
            w.arr(&t.authors, |w, a| {
                w.obj(|w, f| {
                    w.key("name", f);
                    w.str(&a.name);
                    w.key("commits", f);
                    w.u64(a.commits);
                    w.key("additions", f);
                    w.u64(a.additions);
                    w.key("deletions", f);
                    w.u64(a.deletions);
                    w.key("filesTouched", f);
                    w.u64(a.files_touched);
                    w.key("share", f);
                    w.f64(a.share);
                    w.key("firstSeen", f);
                    w.i64(a.first_seen);
                    w.key("lastSeen", f);
                    w.i64(a.last_seen);
                });
            });
        });

        w.key("risk", f);
        match &report.risk {
            Some(r) => w.obj(|w, f| {
                w.key("target", f);
                w.str(&r.target);
                w.key("filesChanged", f);
                w.u64(r.files_changed);
                w.key("additions", f);
                w.u64(r.additions);
                w.key("deletions", f);
                w.u64(r.deletions);
                w.key("score", f);
                w.f64(r.score);
                w.key("tier", f);
                w.str(r.tier.as_str());
                w.key("findings", f);
                w.arr(&r.findings, |w, item| {
                    w.obj(|w, f| {
                        w.key("kind", f);
                        w.str(&item.kind);
                        w.key("severity", f);
                        w.str(item.severity.as_str());
                        w.key("path", f);
                        w.str(&item.path);
                        w.key("relatedPath", f);
                        w.opt_str(item.related_path.as_deref());
                        w.key("message", f);
                        w.str(&item.message);
                        w.key("points", f);
                        w.f64(item.points);
                    });
                });
            }),
            None => w.raw("null"),
        }
    });
    w.finish()
}
