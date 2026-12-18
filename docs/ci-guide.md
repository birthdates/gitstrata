# CI Integration Guide

Use `gitstrata risk` as a fast, deterministic pull-request risk gate in GitHub Actions, GitLab CI, or local pre-push hooks.

## How the Risk Score Is Computed

Each changed file in the target diff is evaluated against repository history:

1. **Hotspot Touch** (up to `+28 pts` per file): Flags modifications to files whose composite churn × complexity score is `≥ 50`.
2. **Knowledge Silo / Bus Factor = 1** (`+11 pts` per file): Warns when a single author owns `≥ 70%` of churn on a frequently modified file, encouraging targeted code review.
3. **Large File Modification** (`+4..12 pts` per file): Flags single-file diffs of `≥ 150` changed lines.
4. **Missing Temporally Coupled Partner** (`+6..18 pts` per pair): Flags when file `A` is modified without its co-change partner `B` (confidence `≥ 55%`, shared across `≥ 3` commits, directional probability `≥ 45%`).

The final score is clamped to `0..100`. Passing `--fail-above <SCORE>` causes `gitstrata risk` to exit with status code `1` when the score exceeds your threshold.

## GitHub Actions Example

```yaml
name: PR Risk Gate

on:
  pull_request:

jobs:
  gitstrata:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
        with:
          fetch-depth: 0 # Full history required for hotspot & coupling analysis

      - uses: dtolnay/rust-toolchain@stable

      - name: Build gitstrata
        run: cargo build --release

      - name: Check PR diff risk
        run: |
          ./target/release/gitstrata risk \
            --repo . \
            --range origin/${{ github.base_ref }}..HEAD \
            --fail-above 70 \
            --no-color

      - name: Export interactive HTML report artifact
        if: always()
        run: |
          ./target/release/gitstrata export \
            --repo . \
            --range origin/${{ github.base_ref }}..HEAD \
            --output gitstrata-report.html

      - uses: actions/upload-artifact@v4
        if: always()
        with:
          name: gitstrata-report
          path: gitstrata-report.html
```
