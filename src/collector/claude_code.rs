use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use serde::Deserialize;
use std::path::{Path, PathBuf};

use crate::model::{Event, EventType};

use super::Collector;

pub struct ClaudeCodeCollector {
    pub base_path: PathBuf,
}

impl Default for ClaudeCodeCollector {
    fn default() -> Self {
        let home = std::env::var("HOME").unwrap_or_default();
        Self {
            base_path: PathBuf::from(home).join(".claude/projects"),
        }
    }
}

impl Collector for ClaudeCodeCollector {
    fn name(&self) -> &str {
        "claude-code"
    }

    fn detect(&self) -> bool {
        self.base_path.is_dir()
    }

    fn collect(&self, since: DateTime<Utc>) -> Result<Vec<Event>> {
        let mut all_events = Vec::new();
        let session_files = discover_session_files(&self.base_path)?;

        for path in session_files {
            let events = parse_session_file(&path, since)?;
            all_events.extend(events);
        }

        let deduped = dedup_subagents(all_events);
        let aggregated = aggregate_by_session(deduped);
        Ok(aggregated)
    }
}

#[derive(Deserialize)]
struct SessionEntry {
    timestamp: Option<String>,
    #[serde(rename = "type")]
    entry_type: Option<String>,
    cwd: Option<String>,
    #[serde(rename = "sessionId")]
    session_id: Option<String>,
}

fn discover_session_files(base: &Path) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    if !base.is_dir() {
        return Ok(files);
    }

    for project_dir in std::fs::read_dir(base)? {
        let project_dir = project_dir?.path();
        if !project_dir.is_dir() {
            continue;
        }
        for entry in std::fs::read_dir(&project_dir)? {
            let entry = entry?.path();
            if entry.extension().is_some_and(|e| e == "jsonl")
                && !entry.to_string_lossy().contains("subagents")
            {
                files.push(entry);
            }
        }
    }

    Ok(files)
}

pub fn parse_session_file(path: &Path, since: DateTime<Utc>) -> Result<Vec<Event>> {
    let content = std::fs::read_to_string(path)
        .with_context(|| format!("Failed to read {}", path.display()))?;
    parse_session(&content, since)
}

pub fn parse_session(content: &str, since: DateTime<Utc>) -> Result<Vec<Event>> {
    let mut events = Vec::new();

    for line in content.lines() {
        if line.trim().is_empty() {
            continue;
        }
        let entry: SessionEntry = match serde_json::from_str(line) {
            Ok(e) => e,
            Err(_) => continue,
        };

        let entry_type = entry.entry_type.as_deref().unwrap_or("");
        if entry_type == "file-history-snapshot" {
            continue;
        }
        if !matches!(entry_type, "user" | "assistant" | "progress") {
            continue;
        }

        let timestamp = match &entry.timestamp {
            Some(ts) => match ts.parse::<DateTime<Utc>>() {
                Ok(dt) => dt,
                Err(_) => continue,
            },
            None => continue,
        };

        if timestamp < since {
            continue;
        }

        let cwd = entry
            .cwd
            .map(PathBuf::from)
            .unwrap_or_default();

        events.push(Event {
            timestamp,
            cwd,
            source: "claude-code".to_string(),
            event_type: EventType::AiChat,
            metadata: entry
                .session_id
                .map(|id| {
                    let mut m = std::collections::HashMap::new();
                    m.insert("session_id".to_string(), id);
                    m
                })
                .unwrap_or_default(),
        });
    }

    Ok(events)
}

pub fn aggregate_by_session(events: Vec<Event>) -> Vec<Event> {
    use std::collections::BTreeMap;

    // Group events by session_id
    let mut groups: BTreeMap<String, Vec<Event>> = BTreeMap::new();
    let mut no_session: Vec<Event> = Vec::new();

    for event in events {
        let session_id = event
            .metadata
            .get("session_id")
            .cloned()
            .unwrap_or_default();
        if session_id.is_empty() {
            no_session.push(event);
        } else {
            groups.entry(session_id).or_default().push(event);
        }
    }

    let mut result = no_session;

    for (_session_id, mut session_events) in groups {
        session_events.sort_by_key(|e| e.timestamp);
        if session_events.is_empty() {
            continue;
        }

        // Emit boundary events: first, last, and at cwd change points
        if session_events.len() == 1 {
            result.push(session_events.into_iter().next().unwrap());
            continue;
        }

        let mut emitted = vec![session_events[0].clone()];
        let mut last_cwd = session_events[0].cwd.clone();

        for event in &session_events[1..session_events.len() - 1] {
            if event.cwd != last_cwd {
                emitted.push(event.clone());
                last_cwd = event.cwd.clone();
            }
        }

        emitted.push(session_events.last().unwrap().clone());

        result.extend(emitted);
    }

    result.sort_by_key(|e| e.timestamp);
    result
}

pub fn dedup_subagents(events: Vec<Event>) -> Vec<Event> {
    // Subagent files are already excluded in discover_session_files.
    // This function handles any remaining duplicates from overlapping
    // session data by deduplicating on (timestamp, cwd, source).
    let mut seen = std::collections::HashSet::new();
    events
        .into_iter()
        .filter(|e| {
            let key = (
                e.timestamp.timestamp_millis(),
                e.cwd.to_string_lossy().to_string(),
                e.source.clone(),
            );
            seen.insert(key)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// T-006: Claude Code session JSONL (user+assistant+progress) → 3 Events(AiChat)
    #[test]
    fn t006_parse_session_three_event_types() {
        let jsonl = r#"{"timestamp":"2026-03-10T10:00:00.000Z","type":"user","cwd":"/work/proj","sessionId":"s1"}
{"timestamp":"2026-03-10T10:01:00.000Z","type":"assistant","cwd":"/work/proj","sessionId":"s1"}
{"timestamp":"2026-03-10T10:02:00.000Z","type":"progress","cwd":"/work/proj","sessionId":"s1"}"#;

        let since = "2026-01-01T00:00:00Z".parse::<DateTime<Utc>>().unwrap();
        let events = parse_session(jsonl, since).unwrap();
        assert_eq!(events.len(), 3);
        for e in &events {
            assert!(matches!(e.event_type, EventType::AiChat));
            assert_eq!(e.source, "claude-code");
        }
    }

    /// T-007: file-history-snapshot entries → skipped, not in events
    #[test]
    fn t007_file_history_snapshot_skipped() {
        let jsonl = r#"{"timestamp":"2026-03-10T10:00:00.000Z","type":"user","cwd":"/work/proj","sessionId":"s1"}
{"timestamp":"2026-03-10T10:01:00.000Z","type":"file-history-snapshot","cwd":"/work/proj","sessionId":"s1"}
{"timestamp":"2026-03-10T10:02:00.000Z","type":"assistant","cwd":"/work/proj","sessionId":"s1"}"#;

        let since = "2026-01-01T00:00:00Z".parse::<DateTime<Utc>>().unwrap();
        let events = parse_session(jsonl, since).unwrap();
        assert_eq!(events.len(), 2);
    }

    /// T-023: 100 JSONL lines same sessionId → aggregate → boundary events only
    #[test]
    fn t023_aggregate_reduces_events_per_session() {
        let mut lines = Vec::new();
        // 50 events, 1 minute apart (10:00 - 10:49)
        for i in 0..50 {
            lines.push(format!(
                r#"{{"timestamp":"2026-03-10T10:{i:02}:00.000Z","type":"user","cwd":"/work/proj","sessionId":"s1"}}"#
            ));
        }
        let jsonl = lines.join("\n");

        let since = "2026-01-01T00:00:00Z".parse::<DateTime<Utc>>().unwrap();
        let raw = parse_session(&jsonl, since).unwrap();
        assert_eq!(raw.len(), 50);

        let aggregated = aggregate_by_session(raw);
        // Should emit only 2 events: start + end (same cwd throughout)
        assert_eq!(aggregated.len(), 2, "Expected 2 boundary events, got {}", aggregated.len());
        use chrono::Timelike;
        assert_eq!(aggregated[0].timestamp.minute(), 0);
        assert_eq!(aggregated[1].timestamp.minute(), 49);
    }

    /// T-008: Parent + subagent events with same timestamp → dedup removes duplicates
    #[test]
    fn t008_dedup_subagents() {
        let ts = "2026-03-10T10:00:00Z".parse::<DateTime<Utc>>().unwrap();
        let parent = Event {
            timestamp: ts,
            cwd: PathBuf::from("/work/proj"),
            source: "claude-code".to_string(),
            event_type: EventType::AiChat,
            metadata: std::collections::HashMap::new(),
        };
        let subagent = parent.clone();

        let events = dedup_subagents(vec![parent, subagent]);
        assert_eq!(events.len(), 1);
    }
}
