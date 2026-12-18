# gitstrata

**Interactive Git repository archeology, hotspot detection, temporal coupling, ownership/bus-factor analysis, and PR diff risk gating — packaged as a single zero-dependency Rust binary with a built-in web studio.**

[![CI](https://github.com/birthdates/gitstrata/actions/workflows/ci.yml/badge.svg)](https://github.com/birthdates/gitstrata/actions/workflows/ci.yml)
[![License: GPL-3.0](https://img.shields.io/badge/License-GPL--3.0-blue.svg)](LICENSE)
![Zero Dependencies](https://img.shields.io/badge/dependencies-zero%20(pure%20std)-34d399)
![Rust](https://img.shields.io/badge/Rust-2021%20edition-orange)

---

## Why `gitstrata`?

Most codebases accumulate risk unevenly: a small fraction of files absorb most of the bugs, churn, and hidden coupling. `gitstrata` excavates your Git history to surface those layers before they cause outages:

- **Change Hotspots (`churn × complexity`)** — Pinpoints volatile, deeply nested files where refactoring pays off most.
- **Temporal Coupling** — Detects files that repeatedly change together across commits *even when they don't import each other* (e.g. `router.rs ↔ config/routes.yaml`).
- **Ownership & Bus-Factor Alerts** — Uses exponential time decay so recent contributors carry higher weight, surfacing knowledge silos (`BF = 1`).
- **Diff / PR Risk Gate** — Scores working tree or commit-range diffs against history, warning when you modify a hotspot, touch a single-owner file, or forget a temporally coupled partner. Supports `--fail-above <SCORE>` for CI gating.
- **Built-in Interactive Web Studio** — Launch `gitstrata serve` or export a **self-contained offline HTML report** (`gitstrata export`) featuring a hotspot treemap, draggable force-directed coupling graph, commit heatmap, weekly churn velocity chart, and ownership matrix — with zero CDN dependencies.

---

## Visual Previews

### Interactive Studio — Overview & Diff Risk Gate
![gitstrata Overview Dashboard Preview](assets/dashboard-preview.svg)

### Hotspot Treemap & Temporal Coupling Network
![gitstrata Hotspot Treemap and Temporal Coupling Graph](assets/hotspots-coupling-preview.svg)

### Terminal Output Example (`gitstrata demo --no-color`)

```text
gitstrata acme/ledger-platform [DEMO]
──────────────────────────────────────────────────────────────────────────────
  Health Score: 68.7/100   Commits: 353   Files: 24   Authors: 6   LOC: 10,170
  Churn: 33,932 lines   Hotspots: 1 crit / 2 high   Coupled Pairs: 10   BF=1 Files: 9

Top Hotspots (Churn × Complexity)
  TIER  SCORE  BAR               CMTS  CHURN   CPLX  FILE
  CRIT  100.0  ██████████████    58   3128   34.8  src/billing/invoice_engine.rs
  HIGH   53.4  ███████░░░░░░░    38   2158   27.9  web/src/checkout/PaymentForm.tsx
  HIGH   53.4  ███████░░░░░░░    40   2494   26.2  src/billing/tax_rules.rs
  MED    48.1  ███████░░░░░░░    33   1636   29.4  src/auth/session_manager.rs
  MED    42.0  ██████░░░░░░░░    40   2312   20.8  src/storage/ledger_repo.rs

Temporal Coupling (Hidden Co-Change Pairs)
  CONF  SHARED  FILE A                         ↔ FILE B
    90%    36x   src/billing/invoice_engine.rs  ↔ src/billing/tax_rules.rs
    86%    31x   src/billing/invoice_engine.rs  ↔ tests/billing_integration.rs [cross-dir]
    82%    27x   src/auth/middleware.rs         ↔ src/auth/session_manager.rs
    78%    28x   …/src/checkout/PaymentForm.tsx ↔ …/src/checkout/useCartState.ts
    77%    20x   config/routes.yaml             ↔ src/api/router.rs [cross-dir]

Diff Risk Gate: origin/main...HEAD (demo PR #418) — Score: 90.5/100 (CRIT) [3 files, +113/-42]
  CRIT [ 28.0 pts] src/billing/invoice_engine.rs — Modifies a critical hotspot (score 100.0/100, 58 commits, complexity 34.8)
  CRIT [ 13.6 pts] src/auth/session_manager.rs — Temporally coupled with src/auth/middleware.rs (82% co-change across 27 commits), which was NOT modified
  HIGH [ 11.0 pts] scripts/deploy.sh — Knowledge silo (bus factor = 1): Jonas Lind owns 72% of churn — request their review

  Weekly velocity: ▄▆▇▆▅▇▇█▅▅▇▅▆▇▆▄▇▇▅▅▇▆▅▇▇▆  (streak: 19d, active: 147d, avg files/commit: 1.8)
```

---

## Quick Start

### Build from source

Requires only Rust (no external crates downloaded — compiles in seconds):

```bash
git clone https://github.com/birthdates/gitstrata.git
cd gitstrata
cargo build --release
```

### Explore instantly with demo mode

```bash
# Rich terminal report on a deterministic 180-day multi-team repository
./target/release/gitstrata demo

# Launch the interactive web studio on http://127.0.0.1:7878
./target/release/gitstrata serve --demo

# Export a standalone offline HTML dashboard
./target/release/gitstrata export --demo --output report.html
```

### Analyze any Git repository

```bash
# Full summary of the current repository
./target/release/gitstrata analyze --repo /path/to/repo

# Limit history window and output RFC 8259 JSON
./target/release/gitstrata analyze --repo . --since "6 months ago" --json

# Focused views
./target/release/gitstrata hotspots --repo . --top 20
./target/release/gitstrata coupling --repo . --min-confidence 0.50
./target/release/gitstrata ownership --repo . --half-life 60

# Score a PR branch diff and fail CI if risk score > 70
./target/release/gitstrata risk --repo . --range origin/main..HEAD --fail-above 70

# Launch live interactive studio against your repo
./target/release/gitstrata serve --repo . --port 7878
```

---

## CLI Reference

| Command | Description |
| :--- | :--- |
| `analyze` | Full report (health score, hotspots, coupling, ownership, diff risk, velocity) |
| `hotspots` | Ranked files by normalized `churn × structural complexity` |
| `coupling` | Pairwise temporal co-change dependencies with Jaccard & directional confidence |
| `ownership` | Directory ownership matrix and time-decayed bus-factor alerts |
| `risk` | Working-tree or revision-range diff scorer with `--fail-above` CI gate |
| `export` | Write a self-contained HTML or JSON report artifact |
| `serve` | Built-in multithreaded HTTP studio (`/`, `/api/report`, `/api/refresh`, `/api/health`) |
| `demo` | Run full analysis on the built-in synthetic repository (`acme/ledger-platform`) |

Common flags: `--repo`, `--demo`, `--json`, `--no-color`, `--top`, `--since`, `--range`, `--output`, `--host`, `--port`, `--fail-above`, `--max-changeset`, `--min-shared`, `--min-confidence`, `--half-life`.

---

## Architecture & Documentation

- [Architecture Overview](docs/architecture.md) — Data pipeline, zero-dependency design, complexity heuristic, coupling noise filtering, and time-decayed ownership math.
- [CI Integration Guide](docs/ci-guide.md) — Drop-in GitHub Actions PR risk gate workflow and report artifact upload.

### Project Layout

```text
gitstrata/
├── .github/workflows/ci.yml   # Multi-OS CI (fmt, clippy, tests, release build, smoke tests)
├── assets/                    # README visual previews generated from real demo JSON
├── docs/                      # Architecture & CI integration documentation
├── src/
│   ├── main.rs                # CLI argument parsing & command dispatch
│   ├── model.rs               # Core domain types & report structures
│   ├── git.rs                 # Git history/diff ingestion & rename normalization
│   ├── complexity.rs          # Language-agnostic nesting & branch estimator
│   ├── demo.rs                # Deterministic synthetic repository generator
│   ├── json.rs                # Minimal RFC 8259 JSON encoder
│   ├── server.rs              # Built-in HTTP server for `gitstrata serve`
│   ├── analysis/              # hotspots, coupling, ownership, timeline, risk pipeline
│   ├── render/                # ANSI terminal renderer & standalone HTML bundler
│   └── web/index.html         # Embedded interactive studio (zero CDN dependencies)
├── tests/integration.rs       # End-to-end tests using real temporary Git repositories
├── Cargo.toml
└── LICENSE                    # GNU General Public License v3.0
```

---

## Testing & Verification

```bash
cargo fmt -- --check
cargo clippy --all-targets -- -D warnings
cargo test
```

The test suite covers unit tests for Git log/rename parsing, structural complexity scoring, JSON escaping, conventional-commit classification, and HTML embedding, plus end-to-end integration tests that create isolated Git repositories to verify hotspot ranking, 100% co-change coupling detection, empty-repo handling, HTML export, and CI risk gate exit codes.

---

## License

This project is licensed under the **GNU General Public License v3.0 (GPL-3.0)** — see the [LICENSE](LICENSE) file for the full license text.
