//! Crisp ANSI terminal reports with tables, bar charts, sparklines, and badges.

use crate::model::{AnalysisReport, RiskReport, RiskTier};
use std::fmt::Write;

pub struct Style {
    pub color: bool,
}

impl Style {
    pub fn new(color: bool) -> Self {
        Self { color }
    }

    fn wrap(&self, code: &str, text: &str) -> String {
        if self.color {
            format!("\x1b[{code}m{text}\x1b[0m")
        } else {
            text.to_string()
        }
    }

    fn bold(&self, s: &str) -> String {
        self.wrap("1", s)
    }

    fn dim(&self, s: &str) -> String {
        self.wrap("2", s)
    }

    fn cyan(&self, s: &str) -> String {
        self.wrap("36", s)
    }

    fn green(&self, s: &str) -> String {
        self.wrap("32", s)
    }

    fn yellow(&self, s: &str) -> String {
        self.wrap("33", s)
    }

    fn red(&self, s: &str) -> String {
        self.wrap("31", s)
    }

    fn magenta(&self, s: &str) -> String {
        self.wrap("35", s)
    }

    fn tier_badge(&self, tier: RiskTier) -> String {
        match tier {
            RiskTier::Critical => self.wrap("1;31", "CRIT"),
            RiskTier::High => self.wrap("1;33", "HIGH"),
            RiskTier::Medium => self.wrap("36", "MED "),
            RiskTier::Low => self.wrap("32", "LOW "),
        }
    }
}

pub fn render_summary(report: &AnalysisReport, top_n: usize, color: bool) -> String {
    let st = Style::new(color);
    let s = &report.summary;
    let mut out = String::new();

    let badge = if s.is_demo { " [DEMO]" } else { "" };
    let _ = writeln!(
        out,
        "{} {}{}",
        st.bold(&st.cyan("gitstrata")),
        st.bold(&s.repo_name),
        st.dim(badge)
    );
    let _ = writeln!(
        out,
        "{}",
        st.dim("──────────────────────────────────────────────────────────────────────────────")
    );
    let _ = writeln!(
        out,
        "  Health Score: {}   Commits: {}   Files: {}   Authors: {}   LOC: {}",
        color_health(&st, s.overall_health_score),
        st.bold(&s.total_commits.to_string()),
        st.bold(&s.total_files.to_string()),
        st.bold(&s.total_authors.to_string()),
        st.bold(&format_num(s.total_loc)),
    );
    let _ = writeln!(
        out,
        "  Churn: {} lines   Hotspots: {} crit / {} high   Coupled Pairs: {}   BF=1 Files: {}",
        st.bold(&format_num(s.total_churn)),
        st.red(&s.critical_hotspots.to_string()),
        st.yellow(&s.high_hotspots.to_string()),
        st.magenta(&s.coupled_pairs.to_string()),
        st.yellow(&s.bus_factor_1_files.to_string()),
    );
    let _ = writeln!(out);

    out.push_str(&render_hotspots_section(report, top_n.min(8), &st));
    out.push('\n');
    out.push_str(&render_coupling_section(report, top_n.min(6), &st));
    out.push('\n');
    out.push_str(&render_ownership_section(report, top_n.min(6), &st));

    if let Some(risk) = &report.risk {
        out.push('\n');
        out.push_str(&render_risk_section(risk, &st));
    }

    out.push('\n');
    out.push_str(&render_velocity_sparkline(report, &st));
    out
}

pub fn render_hotspots(report: &AnalysisReport, top_n: usize, color: bool) -> String {
    render_hotspots_section(report, top_n, &Style::new(color))
}

pub fn render_coupling(report: &AnalysisReport, top_n: usize, color: bool) -> String {
    render_coupling_section(report, top_n, &Style::new(color))
}

pub fn render_ownership(report: &AnalysisReport, top_n: usize, color: bool) -> String {
    render_ownership_section(report, top_n, &Style::new(color))
}

pub fn render_risk(risk: &RiskReport, color: bool) -> String {
    render_risk_section(risk, &Style::new(color))
}

fn render_hotspots_section(report: &AnalysisReport, top_n: usize, st: &Style) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "{}", st.bold("Top Hotspots (Churn × Complexity)"));
    let _ = writeln!(
        out,
        "{}",
        st.dim("  TIER  SCORE  BAR               CMTS  CHURN   CPLX  FILE")
    );
    for h in report.hotspots.iter().take(top_n) {
        let bar = render_bar(h.score, 100.0, 14);
        let colored_bar = match h.tier {
            RiskTier::Critical => st.red(&bar),
            RiskTier::High => st.yellow(&bar),
            RiskTier::Medium => st.cyan(&bar),
            RiskTier::Low => st.green(&bar),
        };
        let _ = writeln!(
            out,
            "  {}  {:5.1}  {}  {:>4}  {:>5}  {:>5.1}  {}",
            st.tier_badge(h.tier),
            h.score,
            colored_bar,
            h.commits,
            h.churn,
            h.complexity,
            truncate_left(&h.path, 38)
        );
    }
    if report.hotspots.is_empty() {
        let _ = writeln!(out, "  {}", st.dim("No tracked file changes found."));
    }
    out
}

fn render_coupling_section(report: &AnalysisReport, top_n: usize, st: &Style) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "{}",
        st.bold("Temporal Coupling (Hidden Co-Change Pairs)")
    );
    let _ = writeln!(
        out,
        "{}",
        st.dim("  CONF  SHARED  FILE A                         ↔ FILE B")
    );
    for c in report.coupling.iter().take(top_n) {
        let conf_str = format!("{:>4.0}%", c.confidence * 100.0);
        let colored_conf = if c.confidence >= 0.75 {
            st.red(&conf_str)
        } else if c.confidence >= 0.55 {
            st.yellow(&conf_str)
        } else {
            st.cyan(&conf_str)
        };
        let cross = if c.cross_directory {
            st.magenta(" [cross-dir]")
        } else {
            String::new()
        };
        let _ = writeln!(
            out,
            "  {}  {:>4}x   {:<30} ↔ {}{}",
            colored_conf,
            c.shared_commits,
            truncate_left(&c.file_a, 30),
            truncate_left(&c.file_b, 30),
            cross
        );
    }
    if report.coupling.is_empty() {
        let _ = writeln!(
            out,
            "  {}",
            st.dim("No strong temporal couplings detected.")
        );
    }
    out
}

fn render_ownership_section(report: &AnalysisReport, top_n: usize, st: &Style) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "{}",
        st.bold("Knowledge Ownership & Bus-Factor Alerts")
    );
    let _ = writeln!(
        out,
        "{}",
        st.dim("  RISK  BF  OWNER%  PRIMARY OWNER      FILE")
    );
    for o in report.ownership.iter().take(top_n) {
        let _ = writeln!(
            out,
            "  {}   {}  {:>5.0}%  {:<17}  {}",
            st.tier_badge(o.knowledge_risk),
            o.bus_factor_50,
            o.primary_share * 100.0,
            truncate_right(&o.primary_owner, 17),
            truncate_left(&o.path, 36)
        );
    }
    if report.ownership.is_empty() {
        let _ = writeln!(out, "  {}", st.dim("No ownership records found."));
    }
    out
}

fn render_risk_section(risk: &RiskReport, st: &Style) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "{} {} — Score: {} ({}) [{} files, +{}/-{}]",
        st.bold("Diff Risk Gate:"),
        st.cyan(&risk.target),
        st.bold(&format!("{:.1}/100", risk.score)),
        st.tier_badge(risk.tier),
        risk.files_changed,
        risk.additions,
        risk.deletions
    );
    if risk.findings.is_empty() {
        let _ = writeln!(
            out,
            "  {}",
            st.green("✓ Clean diff — no hotspot, silo, or missing-coupling warnings.")
        );
    } else {
        for f in &risk.findings {
            let _ = writeln!(
                out,
                "  {} [{:>5.1} pts] {} — {}",
                st.tier_badge(f.severity),
                f.points,
                st.bold(&f.path),
                f.message
            );
        }
    }
    out
}

fn render_velocity_sparkline(report: &AnalysisReport, st: &Style) -> String {
    let blocks = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
    let counts: Vec<u64> = report.timeline.weekly.iter().map(|w| w.commits).collect();
    let max_c = counts.iter().copied().max().unwrap_or(1).max(1);
    let spark: String = counts
        .iter()
        .map(|&v| {
            let idx = ((v as f64 / max_c as f64) * 7.0).round() as usize;
            blocks[idx.min(7)]
        })
        .collect();
    format!(
        "  {} {}  {}\n",
        st.dim("Weekly velocity:"),
        st.green(&spark),
        st.dim(&format!(
            "(streak: {}d, active: {}d, avg files/commit: {:.1})",
            report.timeline.longest_streak_days,
            report.timeline.active_days,
            report.timeline.avg_files_per_commit
        ))
    )
}

fn color_health(st: &Style, score: f64) -> String {
    let label = format!("{score:.1}/100");
    if score >= 75.0 {
        st.green(&label)
    } else if score >= 50.0 {
        st.yellow(&label)
    } else {
        st.red(&label)
    }
}

fn render_bar(value: f64, max: f64, width: usize) -> String {
    let filled = ((value / max.max(1.0)) * width as f64).round() as usize;
    let filled = filled.min(width);
    let empty = width - filled;
    format!("{}{}", "█".repeat(filled), "░".repeat(empty))
}

fn truncate_left(s: &str, max: usize) -> String {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() <= max {
        s.to_string()
    } else if max <= 1 {
        "…".to_string()
    } else {
        let start = chars.len() - (max - 1);
        format!("…{}", chars[start..].iter().collect::<String>())
    }
}

fn truncate_right(s: &str, max: usize) -> String {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() <= max {
        s.to_string()
    } else if max <= 1 {
        "…".to_string()
    } else {
        format!("{}…", chars[..max - 1].iter().collect::<String>())
    }
}

fn format_num(n: u64) -> String {
    let s = n.to_string();
    let bytes = s.as_bytes();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, &b) in bytes.iter().enumerate() {
        if i > 0 && (bytes.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(b as char);
    }
    out
}
