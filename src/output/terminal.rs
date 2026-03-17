use crate::config::Project;
use crate::model::Session;

pub fn format_report(sessions: &[Session], projects: &[Project], month: &str) -> String {
    let mut out = format!("=== tally report: {month} ===\n\n");

    let project_keys: Vec<String> = {
        let mut keys: Vec<String> = sessions.iter().map(|s| s.project.clone()).collect();
        keys.sort();
        keys.dedup();
        keys
    };

    for key in &project_keys {
        let proj_sessions: Vec<&Session> =
            sessions.iter().filter(|s| s.project == *key).collect();

        let total_minutes: u32 = proj_sessions.iter().map(|s| s.duration_minutes).sum();
        let total_hours = total_minutes as f64 / 60.0;

        let project_info = projects.iter().find(|p| p.key == *key);
        let label = project_info
            .map(|p| p.label.as_str())
            .unwrap_or(key.as_str());
        let rate_info = project_info
            .and_then(|p| p.hourly_rate.map(|r| format!(" ({}{}/h)", p.currency, r)));
        let billable = project_info
            .map(|p| if p.billable { "billable" } else { "non-billable" })
            .unwrap_or("unassigned");

        out.push_str(&format!(
            "■ {}{} {}\n",
            label,
            rate_info.unwrap_or_default(),
            billable
        ));

        for s in &proj_sessions {
            let date = s.start.format("%m/%d");
            let hours = s.duration_minutes as f64 / 60.0;
            out.push_str(&format!("  {} {:.2}h\n", date, hours));
        }

        out.push_str("  ─────────────────────────────────────\n");

        if let Some(p) = project_info {
            if let Some(rate) = p.hourly_rate {
                let amount = total_hours * rate;
                out.push_str(&format!(
                    "  Subtotal: {:.2}h → {}{:.0}\n\n",
                    total_hours, p.currency, amount
                ));
            } else {
                out.push_str(&format!("  Subtotal: {:.2}h\n\n", total_hours));
            }
        } else {
            out.push_str(&format!("  Total: {:.2}h\n\n", total_hours));
        }
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{TimeZone, Utc};
    use std::path::PathBuf;

    /// T-016: 2 projects of Session data → format_terminal_report → per-project summary + subtotal
    #[test]
    fn t016_format_report_two_projects() {
        let sessions = vec![
            Session {
                start: Utc.with_ymd_and_hms(2026, 3, 10, 10, 0, 0).unwrap(),
                end: Utc.with_ymd_and_hms(2026, 3, 10, 13, 0, 0).unwrap(),
                project: "client-a".to_string(),
                events: vec![],
                duration_minutes: 195, // 3.25h (rounded to 15min)
            },
            Session {
                start: Utc.with_ymd_and_hms(2026, 3, 12, 14, 0, 0).unwrap(),
                end: Utc.with_ymd_and_hms(2026, 3, 12, 14, 30, 0).unwrap(),
                project: "client-b".to_string(),
                events: vec![],
                duration_minutes: 30,
            },
        ];
        let projects = vec![
            Project {
                key: "client-a".to_string(),
                label: "Client A - EC Site".to_string(),
                paths: vec![PathBuf::from("/work/client-a/")],
                hourly_rate: Some(5000.0),
                currency: "JPY".to_string(),
                billable: true,
            },
            Project {
                key: "client-b".to_string(),
                label: "Client B - Admin".to_string(),
                paths: vec![PathBuf::from("/work/client-b/")],
                hourly_rate: Some(80.0),
                currency: "USD".to_string(),
                billable: true,
            },
        ];

        let output = format_report(&sessions, &projects, "2026-03");
        assert!(output.contains("Client A - EC Site"));
        assert!(output.contains("billable"));
        assert!(output.contains("Subtotal: 3.25h"));
        assert!(output.contains("JPY16250"));
        assert!(output.contains("Client B - Admin"));
        assert!(output.contains("Subtotal: 0.50h"));
        assert!(output.contains("USD40"));
    }
}
