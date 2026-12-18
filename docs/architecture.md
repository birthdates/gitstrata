# gitstrata Architecture

`gitstrata` is engineered as a **zero-dependency Rust binary** with an embedded interactive web studio (`src/web/index.html`). All parsing, analytics, JSON encoding, ANSI rendering, HTML bundling, and HTTP serving use only the Rust standard library (`std`).

## Pipeline Overview

```text
git log --numstat / DemoDataset
              │
              ▼
   ┌────────────────────┐
   │  src/git.rs        │  Streams commit metadata, handles renames & binary files
   │  src/complexity.rs │  Language-agnostic nesting, indentation & branch estimator
   └─────────┬──────────┘
             ▼
   ┌────────────────────────────────────────────────────────────┐
   │                   src/analysis/                            │
   │  hotspots.rs   → churn × complexity risk ranking (0..100)  │
   │  coupling.rs   → pairwise co-change & Jaccard matrix       │
   │  ownership.rs  → exponentially time-decayed bus factor     │
   │  timeline.rs   → daily heatmap, weekly churn & commit type │
   │  risk.rs       → diff/PR risk scorer & CI gate findings    │
   └─────────┬──────────────────────────────────────────────────┘
             ▼
      AnalysisReport
       ├── src/render/terminal.rs  (ANSI tables, bars, sparklines)
       ├── src/analysis/mod.rs     (RFC 8259 JSON via src/json.rs)
       ├── src/render/report.rs    (self-contained HTML dashboard)
       └── src/server.rs           (multithreaded HTTP studio server)
```

## Key Engineering Decisions

### 1. Zero External Dependencies
- Builds cleanly in seconds on any platform with `rustc`/`cargo` (even in offline CI environments).
- Eliminates supply-chain and lockfile churn for a CLI tool intended to run inside CI pipelines.

### 2. Language-Agnostic Structural Complexity
`src/complexity.rs` measures:
- logical code vs. comment vs. blank line counts,
- leading indentation width & maximum nesting depth,
- control-flow branch keywords and short-circuit boolean operators (`&&`, `||`).

This avoids shipping heavy AST grammars while preserving strong correlation with real defect density across Rust, TypeScript, Python, Go, C/C++, Java, SQL, and shell scripts.

### 3. Noise-Resistant Temporal Coupling
Commits touching more than `--max-changeset` files (default: `35`) are excluded from pairwise co-change matrices so automated formatting passes or monorepo-wide renames do not create spurious coupling edges.

### 4. Time-Decayed Knowledge Ownership
Ownership weights each commit's line churn by an exponential decay factor:

$$w(t) = 2^{-\Delta t / h}$$

where $\Delta t$ is the age of the commit in days and $h$ is `--half-life` (default: `90` days). This reflects actual *current* team expertise rather than historical authors who moved on years ago.

### 5. Self-Contained Interactive Studio
`src/web/index.html` is compiled directly into the binary via `include_str!`. When running `gitstrata export`, the JSON payload is safely escaped (`</` → `<\/`) and embedded inline so the resulting HTML file works completely offline with zero CDN dependencies.
