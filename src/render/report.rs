//! Self-contained interactive HTML report builder.

use crate::analysis::report_to_json;
use crate::model::AnalysisReport;

const TEMPLATE: &str = include_str!("../web/index.html");
const DATA_PLACEHOLDER: &str = "/*__GITSTRATA_DATA__*/null";

/// Render a standalone HTML dashboard with the report JSON embedded inline.
pub fn render_html_report(report: &AnalysisReport) -> String {
    // Prevent premature `</script>` termination if a file path or author name contains it.
    let safe_json = report_to_json(report).replace("</", "<\\/");
    TEMPLATE.replace(DATA_PLACEHOLDER, &safe_json)
}

/// Return the raw web UI template (fetches live JSON from `/api/report`).
pub fn web_app_shell() -> &'static str {
    TEMPLATE
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::analyze_demo;
    use crate::model::AnalysisConfig;

    #[test]
    fn embeds_json_safely_in_html() {
        let report = analyze_demo(&AnalysisConfig::default());
        let html = render_html_report(&report);
        assert!(html.contains("acme/ledger-platform"));
        assert!(!html.contains(DATA_PLACEHOLDER));
        assert!(html.starts_with("<!DOCTYPE html>"));
    }
}
