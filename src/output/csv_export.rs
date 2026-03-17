use anyhow::Result;
use crate::model::Session;

pub fn format_csv(sessions: &[Session]) -> Result<String> {
    let mut wtr = csv::Writer::from_writer(Vec::new());
    wtr.write_record(["date", "project", "start", "end", "duration_minutes"])?;

    for s in sessions {
        wtr.write_record([
            s.start.format("%Y-%m-%d").to_string(),
            s.project.clone(),
            s.start.to_rfc3339(),
            s.end.to_rfc3339(),
            s.duration_minutes.to_string(),
        ])?;
    }

    let bytes = wtr.into_inner()?;
    Ok(String::from_utf8(bytes)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{TimeZone, Utc};

    /// T-017: Session data → format_csv → header + data rows valid CSV
    #[test]
    fn t017_csv_export_valid() {
        let sessions = vec![Session {
            start: Utc.with_ymd_and_hms(2026, 3, 10, 10, 0, 0).unwrap(),
            end: Utc.with_ymd_and_hms(2026, 3, 10, 13, 0, 0).unwrap(),
            project: "client-a".to_string(),
            events: vec![],
            duration_minutes: 195,
        }];

        let csv_str = format_csv(&sessions).unwrap();
        let lines: Vec<&str> = csv_str.trim().lines().collect();
        assert_eq!(lines.len(), 2); // header + 1 data row
        assert!(lines[0].contains("date"));
        assert!(lines[0].contains("project"));
        assert!(lines[0].contains("duration_minutes"));
        assert!(lines[1].contains("client-a"));
        assert!(lines[1].contains("195"));
    }
}
