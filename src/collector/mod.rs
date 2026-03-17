pub mod claude_code;
pub mod git;

use anyhow::Result;
use chrono::{DateTime, Utc};

use crate::model::Event;

pub trait Collector {
    fn name(&self) -> &str;
    fn detect(&self) -> bool;
    fn collect(&self, since: DateTime<Utc>) -> Result<Vec<Event>>;
}

pub fn collect_all(
    collectors: &[Box<dyn Collector>],
    since: DateTime<Utc>,
) -> Vec<(String, Vec<Event>)> {
    collectors
        .iter()
        .filter(|c| c.detect())
        .filter_map(|c| {
            match c.collect(since) {
                Ok(events) => Some((c.name().to_string(), events)),
                Err(e) => {
                    eprintln!("Warning: {} collector failed: {}", c.name(), e);
                    None
                }
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// T-020: Given 2 collectors with events → format_status → each name + count displayed
    #[test]
    fn t020_format_status_shows_collectors_and_counts() {
        let results = vec![
            ("git".to_string(), vec![mock_event(); 5]),
            ("claude-code".to_string(), vec![mock_event(); 10]),
        ];
        let output = format_status(&results);
        assert!(output.contains("git"));
        assert!(output.contains("5"));
        assert!(output.contains("claude-code"));
        assert!(output.contains("10"));
    }

    fn mock_event() -> Event {
        Event {
            timestamp: Utc::now(),
            cwd: std::path::PathBuf::from("/tmp"),
            source: "test".to_string(),
            event_type: crate::model::EventType::Commit,
            metadata: std::collections::HashMap::new(),
        }
    }
}

pub fn format_status(results: &[(String, Vec<Event>)]) -> String {
    let mut out = String::from("Detected collectors:\n");
    for (name, events) in results {
        out.push_str(&format!("  {} — {} events\n", name, events.len()));
    }
    out
}
