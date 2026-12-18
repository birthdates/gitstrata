//! Deterministic synthetic repository generator for `gitstrata demo` and CI previews.
//!
//! Produces a realistic 180-day multi-team microservices repository with real
//! architectural hotspots, hidden temporal couplings, bus-factor-1 bottlenecks,
//! conventional commits, and a sample PR diff risk report.

use crate::model::{Commit, FileChange, FileComplexity};
use std::collections::HashMap;

/// Deterministic LCG pseudo-random generator so demo output is reproducible.
struct Rng(u64);

impl Rng {
    fn next_u64(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0
    }

    fn range(&mut self, max: u64) -> u64 {
        if max == 0 {
            0
        } else {
            self.next_u64() % max
        }
    }

    fn chance(&mut self, pct: u64) -> bool {
        self.range(100) < pct
    }
}

pub struct DemoDataset {
    pub repo_name: String,
    pub commits: Vec<Commit>,
    pub complexities: HashMap<String, FileComplexity>,
    pub diff_target: String,
    pub diff_files: Vec<FileChange>,
}

/// Generate a rich synthetic repository dataset anchored near `now_ts`.
pub fn generate_demo_dataset(now_ts: i64) -> DemoDataset {
    let mut rng = Rng(0x57A7_A617_2026_1218);

    struct FileSpec {
        path: &'static str,
        loc: u64,
        complexity: f64,
        nesting: u64,
        branches: u64,
        weight: u64,
    }

    let specs: &[FileSpec] = &[
        FileSpec {
            path: "src/billing/invoice_engine.rs",
            loc: 842,
            complexity: 34.8,
            nesting: 7,
            branches: 68,
            weight: 18,
        },
        FileSpec {
            path: "src/billing/tax_rules.rs",
            loc: 490,
            complexity: 26.2,
            nesting: 5,
            branches: 44,
            weight: 14,
        },
        FileSpec {
            path: "src/auth/session_manager.rs",
            loc: 615,
            complexity: 29.4,
            nesting: 6,
            branches: 52,
            weight: 16,
        },
        FileSpec {
            path: "src/auth/middleware.rs",
            loc: 318,
            complexity: 18.6,
            nesting: 4,
            branches: 24,
            weight: 14,
        },
        FileSpec {
            path: "src/auth/oauth_provider.rs",
            loc: 442,
            complexity: 22.1,
            nesting: 5,
            branches: 33,
            weight: 10,
        },
        FileSpec {
            path: "src/api/router.rs",
            loc: 526,
            complexity: 23.7,
            nesting: 4,
            branches: 38,
            weight: 15,
        },
        FileSpec {
            path: "src/api/webhooks.rs",
            loc: 378,
            complexity: 19.5,
            nesting: 4,
            branches: 27,
            weight: 11,
        },
        FileSpec {
            path: "src/storage/migrations.rs",
            loc: 685,
            complexity: 24.3,
            nesting: 4,
            branches: 31,
            weight: 12,
        },
        FileSpec {
            path: "src/storage/ledger_repo.rs",
            loc: 540,
            complexity: 20.8,
            nesting: 4,
            branches: 29,
            weight: 13,
        },
        FileSpec {
            path: "src/storage/cache.rs",
            loc: 295,
            complexity: 16.4,
            nesting: 3,
            branches: 19,
            weight: 8,
        },
        FileSpec {
            path: "src/workers/settlement_job.rs",
            loc: 468,
            complexity: 25.1,
            nesting: 6,
            branches: 41,
            weight: 11,
        },
        FileSpec {
            path: "src/workers/notifier.rs",
            loc: 260,
            complexity: 13.8,
            nesting: 3,
            branches: 14,
            weight: 7,
        },
        FileSpec {
            path: "web/src/checkout/PaymentForm.tsx",
            loc: 580,
            complexity: 27.9,
            nesting: 5,
            branches: 47,
            weight: 15,
        },
        FileSpec {
            path: "web/src/checkout/useCartState.ts",
            loc: 344,
            complexity: 19.2,
            nesting: 4,
            branches: 22,
            weight: 13,
        },
        FileSpec {
            path: "web/src/dashboard/MetricsGrid.tsx",
            loc: 412,
            complexity: 17.5,
            nesting: 3,
            branches: 18,
            weight: 9,
        },
        FileSpec {
            path: "web/src/components/DataTable.tsx",
            loc: 495,
            complexity: 21.4,
            nesting: 4,
            branches: 26,
            weight: 10,
        },
        FileSpec {
            path: "config/routes.yaml",
            loc: 215,
            complexity: 8.2,
            nesting: 3,
            branches: 2,
            weight: 9,
        },
        FileSpec {
            path: "config/feature_flags.yaml",
            loc: 148,
            complexity: 6.1,
            nesting: 2,
            branches: 1,
            weight: 8,
        },
        FileSpec {
            path: "tests/billing_integration.rs",
            loc: 610,
            complexity: 15.2,
            nesting: 3,
            branches: 16,
            weight: 11,
        },
        FileSpec {
            path: "tests/auth_flow.rs",
            loc: 430,
            complexity: 13.4,
            nesting: 3,
            branches: 12,
            weight: 9,
        },
        FileSpec {
            path: "docs/api-reference.md",
            loc: 390,
            complexity: 4.5,
            nesting: 1,
            branches: 0,
            weight: 6,
        },
        FileSpec {
            path: "docs/runbook.md",
            loc: 275,
            complexity: 4.0,
            nesting: 1,
            branches: 0,
            weight: 4,
        },
        FileSpec {
            path: "scripts/deploy.sh",
            loc: 184,
            complexity: 14.9,
            nesting: 4,
            branches: 18,
            weight: 6,
        },
        FileSpec {
            path: "src/config.rs",
            loc: 228,
            complexity: 12.6,
            nesting: 3,
            branches: 14,
            weight: 7,
        },
    ];

    let authors = [
        ("Elena Vance", "elena@acme.dev"),
        ("Marcus Chen", "marcus@acme.dev"),
        ("Priya Nair", "priya@acme.dev"),
        ("Jonas Lind", "jonas@acme.dev"),
        ("Sofia Ortiz", "sofia@acme.dev"),
        ("Devon Brooks", "devon@acme.dev"),
    ];

    // Hidden temporal coupling pairs (changes that co-occur frequently).
    let coupling_pairs: &[(&str, &str, u64)] = &[
        ("src/auth/session_manager.rs", "src/auth/middleware.rs", 82),
        (
            "src/billing/invoice_engine.rs",
            "src/billing/tax_rules.rs",
            78,
        ),
        ("src/api/router.rs", "config/routes.yaml", 76),
        (
            "web/src/checkout/PaymentForm.tsx",
            "web/src/checkout/useCartState.ts",
            84,
        ),
        (
            "src/storage/migrations.rs",
            "src/storage/ledger_repo.rs",
            70,
        ),
        (
            "src/billing/invoice_engine.rs",
            "tests/billing_integration.rs",
            65,
        ),
        ("src/auth/session_manager.rs", "tests/auth_flow.rs", 62),
        ("src/api/webhooks.rs", "src/workers/settlement_job.rs", 58),
    ];

    let prefixes = [
        ("feat", 32),
        ("fix", 28),
        ("refactor", 15),
        ("test", 10),
        ("docs", 6),
        ("perf", 5),
        ("chore", 4),
    ];

    let messages = [
        "tighten retry backoff on transient errors",
        "reconcile tax rounding edge case for EU regions",
        "support sliding refresh tokens with revocation check",
        "streamline webhook signature validation path",
        "add idempotency guard for settlement ledger writes",
        "cache tenant permission lookups for hot routes",
        "align checkout validation with updated server schema",
        "stabilize flaky integration assertions",
        "reduce lock contention in session store",
        "update operational runbook for failover drills",
        "optimize batch invoice aggregation query",
        "prevent duplicate notifications on replay",
    ];

    let mut complexities = HashMap::new();
    for s in specs {
        let _code = (s.loc as f64 * 0.78) as u64;
        let _comments = (s.loc as f64 * 0.10) as u64;
        let _blanks = s.loc.saturating_sub(_code + _comments);
        complexities.insert(
            s.path.to_string(),
            FileComplexity {
                total_lines: s.loc,
                #[cfg(test)]
                code_lines: _code,
                #[cfg(test)]
                comment_lines: _comments,
                #[cfg(test)]
                blank_lines: _blanks,
                max_nesting: s.nesting,
                branch_tokens: s.branches,
                complexity_score: s.complexity,
            },
        );
    }

    let total_weight: u64 = specs.iter().map(|s| s.weight).sum();
    let day_secs = 86_400i64;
    let start_ts = now_ts - 179 * day_secs;
    let mut commits = Vec::new();
    let mut commit_idx = 0u64;

    for day in 0..180i64 {
        let day_ts = start_ts + day * day_secs;
        let weekday = (day_ts / day_secs + 4).rem_euclid(7);
        // Lighter weekend activity for realistic heatmap rhythm.
        let count = if weekday == 0 || weekday == 6 {
            if rng.chance(32) {
                1 + rng.range(2)
            } else {
                0
            }
        } else {
            1 + rng.range(4)
        };

        for _ in 0..count {
            commit_idx += 1;
            let pick = rng.range(total_weight);
            let mut acc = 0u64;
            let mut chosen = &specs[0];
            for s in specs {
                acc += s.weight;
                if pick < acc {
                    chosen = s;
                    break;
                }
            }

            // Create realistic bus-factor concentration on billing/auth/deploy files.
            let author = if chosen.path.starts_with("src/billing/") {
                if rng.chance(82) {
                    authors[0]
                } else {
                    authors[1]
                }
            } else if chosen.path == "scripts/deploy.sh" {
                if rng.chance(92) {
                    authors[3]
                } else {
                    authors[2]
                }
            } else if chosen.path.starts_with("src/auth/") {
                if rng.chance(68) {
                    authors[1]
                } else {
                    authors[2]
                }
            } else if chosen.path.starts_with("web/") {
                if rng.chance(55) {
                    authors[4]
                } else {
                    authors[5]
                }
            } else {
                authors[rng.range(authors.len() as u64) as usize]
            };

            let mut touched: Vec<String> = vec![chosen.path.to_string()];
            for (a, b, prob) in coupling_pairs {
                if chosen.path == *a && rng.chance(*prob) && !touched.contains(&b.to_string()) {
                    touched.push((*b).to_string());
                } else if chosen.path == *b
                    && rng.chance(*prob)
                    && !touched.contains(&a.to_string())
                {
                    touched.push((*a).to_string());
                }
            }

            // Occasional third co-change in the same directory or config.
            if rng.chance(22) {
                let extra = specs[rng.range(specs.len() as u64) as usize]
                    .path
                    .to_string();
                if !touched.contains(&extra) {
                    touched.push(extra);
                }
            }

            let files: Vec<FileChange> = touched
                .into_iter()
                .map(|path| FileChange {
                    path,
                    additions: 4 + rng.range(64),
                    deletions: 1 + rng.range(36),
                    is_binary: false,
                })
                .collect();

            // Select conventional commit prefix.
            let p_roll = rng.range(100);
            let mut p_acc = 0u64;
            let mut kind = "chore";
            for (k, w) in prefixes {
                p_acc += w;
                if p_roll < p_acc {
                    kind = k;
                    break;
                }
            }

            let scope = chosen
                .path
                .split('/')
                .nth(1)
                .unwrap_or("core")
                .trim_end_matches(".rs")
                .trim_end_matches(".tsx");
            let msg = messages[rng.range(messages.len() as u64) as usize];
            let hash = format!("{:040x}", commit_idx.wrapping_mul(0x9e3779b97f4a7c15));
            let short_hash = hash[..7].to_string();
            let ts = day_ts + 9 * 3600 + rng.range(9 * 3600) as i64;

            commits.push(Commit {
                hash,
                short_hash,
                author_name: author.0.to_string(),
                author_email: author.1.to_string(),
                timestamp: ts,
                subject: format!("{kind}({scope}): {msg}"),
                files,
            });
        }
    }

    // Newest commits first to mirror `git log`.
    commits.sort_by_key(|a| std::cmp::Reverse(a.timestamp));

    let diff_files = vec![
        FileChange {
            path: "src/billing/invoice_engine.rs".to_string(),
            additions: 68,
            deletions: 24,
            is_binary: false,
        },
        FileChange {
            path: "src/auth/session_manager.rs".to_string(),
            additions: 31,
            deletions: 12,
            is_binary: false,
        },
        FileChange {
            path: "scripts/deploy.sh".to_string(),
            additions: 14,
            deletions: 6,
            is_binary: false,
        },
    ];

    DemoDataset {
        repo_name: "acme/ledger-platform".to_string(),
        commits,
        complexities,
        diff_target: "origin/main...HEAD (demo PR #418)".to_string(),
        diff_files,
    }
}
