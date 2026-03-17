use crate::config::{Config, Project, RoundingUnit};
use crate::model::{Event, Session};
use chrono::Utc;
use std::path::Path;

pub fn detect_sessions(events: &[Event], gap_minutes: u32) -> Vec<Session> {
    if events.is_empty() {
        return Vec::new();
    }

    let mut sorted: Vec<&Event> = events.iter().collect();
    sorted.sort_by_key(|e| e.timestamp);

    let gap = chrono::Duration::minutes(i64::from(gap_minutes));
    let mut sessions = Vec::new();
    let mut current_events: Vec<Event> = vec![sorted[0].clone()];

    for event in &sorted[1..] {
        let last_ts = current_events.last().unwrap().timestamp;
        if event.timestamp - last_ts > gap {
            sessions.push(build_session(current_events, "unassigned"));
            current_events = vec![(*event).clone()];
        } else {
            current_events.push((*event).clone());
        }
    }

    if !current_events.is_empty() {
        sessions.push(build_session(current_events, "unassigned"));
    }

    sessions
}

pub fn split_by_project(session: Session, projects: &[Project]) -> Vec<Session> {
    if session.events.len() <= 1 {
        let project = match_project(&session.events[0].cwd, projects);
        return vec![Session { project, ..session }];
    }

    let mut result = Vec::new();
    let mut current_events: Vec<Event> = vec![session.events[0].clone()];
    let mut current_project = match_project(&session.events[0].cwd, projects);

    for event in &session.events[1..] {
        let proj = match_project(&event.cwd, projects);
        if proj != current_project {
            result.push(build_session(current_events, &current_project));
            current_events = vec![event.clone()];
            current_project = proj;
        } else {
            current_events.push(event.clone());
        }
    }

    if !current_events.is_empty() {
        result.push(build_session(current_events, &current_project));
    }

    result
}

pub fn match_project(cwd: &Path, projects: &[Project]) -> String {
    projects
        .iter()
        .filter_map(|p| {
            p.paths
                .iter()
                .filter_map(|path| {
                    if cwd.starts_with(path) {
                        Some((p.key.clone(), path.components().count()))
                    } else {
                        None
                    }
                })
                .max_by_key(|(_, depth)| *depth)
        })
        .max_by_key(|(_, depth)| *depth)
        .map(|(key, _)| key)
        .unwrap_or_else(|| "unassigned".to_string())
}

pub fn round_duration(minutes: u32, rounding: &RoundingUnit) -> u32 {
    let unit = match rounding {
        RoundingUnit::Minutes15 => 15,
        RoundingUnit::Minutes30 => 30,
        RoundingUnit::Hour1 => 60,
    };
    if minutes == 0 {
        return unit;
    }
    ((minutes + unit - 1) / unit) * unit
}

pub fn merge_adjacent_sessions(sessions: Vec<Session>, gap_minutes: u32) -> Vec<Session> {
    if sessions.is_empty() {
        return Vec::new();
    }

    // Group by project, merge within each group, then recombine
    let mut by_project: std::collections::BTreeMap<String, Vec<Session>> =
        std::collections::BTreeMap::new();
    for session in sessions {
        by_project
            .entry(session.project.clone())
            .or_default()
            .push(session);
    }

    let gap = chrono::Duration::minutes(i64::from(gap_minutes));
    let mut result = Vec::new();

    for (_project, mut group) in by_project {
        group.sort_by_key(|s| s.start);
        let mut merged: Vec<Session> = vec![group.remove(0)];

        for session in group {
            let last = merged.last_mut().unwrap();
            if session.start - last.end <= gap {
                last.end = session.end;
                last.events.extend(session.events);
                last.duration_minutes =
                    (last.end - last.start).num_minutes().unsigned_abs() as u32;
            } else {
                merged.push(session);
            }
        }

        result.extend(merged);
    }

    result.sort_by_key(|s| s.start);
    result
}

pub fn process_events(
    events: Vec<Event>,
    config: &Config,
    projects: &[Project],
    until: Option<chrono::DateTime<Utc>>,
) -> Vec<Session> {
    let filtered: Vec<Event> = match until {
        Some(end) => events.into_iter().filter(|e| e.timestamp < end).collect(),
        None => events,
    };

    let raw_sessions = detect_sessions(&filtered, config.gap_minutes);

    let split: Vec<Session> = raw_sessions
        .into_iter()
        .flat_map(|s| split_by_project(s, projects))
        .collect();

    let merged = merge_adjacent_sessions(split, config.gap_minutes);

    merged
        .into_iter()
        .map(|mut s| {
            s.duration_minutes = round_duration(s.duration_minutes, &config.rounding);
            s
        })
        .collect()
}

fn build_session(events: Vec<Event>, project: &str) -> Session {
    let start = events.first().unwrap().timestamp;
    let end = events.last().unwrap().timestamp;
    let raw_minutes = (end - start).num_minutes().unsigned_abs() as u32;

    Session {
        start,
        end,
        project: project.to_string(),
        events,
        duration_minutes: raw_minutes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{DateTime, Utc};
    use crate::model::EventType;
    use std::collections::HashMap;
    use std::path::PathBuf;

    fn event_at(mins: i64, cwd: &str) -> Event {
        let base = "2026-03-10T10:00:00Z".parse::<DateTime<Utc>>().unwrap();
        Event {
            timestamp: base + chrono::Duration::minutes(mins),
            cwd: PathBuf::from(cwd),
            source: "test".to_string(),
            event_type: EventType::Commit,
            metadata: HashMap::new(),
        }
    }

    /// T-009: 5 events (3 consecutive + 45min gap + 2 consecutive) → 2 sessions
    #[test]
    fn t009_gap_splits_into_two_sessions() {
        let events = vec![
            event_at(0, "/work"),
            event_at(5, "/work"),
            event_at(10, "/work"),
            event_at(55, "/work"), // 45min gap from 10
            event_at(60, "/work"),
        ];
        let sessions = detect_sessions(&events, 30);
        assert_eq!(sessions.len(), 2);
        assert_eq!(sessions[0].events.len(), 3);
        assert_eq!(sessions[1].events.len(), 2);
    }

    /// T-010: 3 events all 10min apart → 1 session
    #[test]
    fn t010_no_gap_single_session() {
        let events = vec![
            event_at(0, "/work"),
            event_at(10, "/work"),
            event_at(20, "/work"),
        ];
        let sessions = detect_sessions(&events, 30);
        assert_eq!(sessions.len(), 1);
        assert_eq!(sessions[0].events.len(), 3);
    }

    /// T-011: cwd /a → /b → /a (10min intervals) → 3 sub-sessions
    #[test]
    fn t011_split_by_project_cwd_change() {
        let events = vec![
            event_at(0, "/work/client-a/src"),
            event_at(10, "/work/client-b/src"),
            event_at(20, "/work/client-a/src"),
        ];
        let projects = vec![
            Project {
                key: "client-a".to_string(),
                label: "A".to_string(),
                paths: vec![PathBuf::from("/work/client-a/")],
                hourly_rate: None,
                currency: "JPY".to_string(),
                billable: true,
            },
            Project {
                key: "client-b".to_string(),
                label: "B".to_string(),
                paths: vec![PathBuf::from("/work/client-b/")],
                hourly_rate: None,
                currency: "JPY".to_string(),
                billable: true,
            },
        ];
        let session = Session {
            start: events[0].timestamp,
            end: events[2].timestamp,
            project: "unassigned".to_string(),
            events,
            duration_minutes: 20,
        };
        let splits = split_by_project(session, &projects);
        assert_eq!(splits.len(), 3);
        assert_eq!(splits[0].project, "client-a");
        assert_eq!(splits[1].project, "client-b");
        assert_eq!(splits[2].project, "client-a");
    }

    /// T-012: cwd=/work/client-a/src, paths=[/work/client-a/] → "client-a"
    #[test]
    fn t012_match_project_longest_prefix() {
        let projects = vec![Project {
            key: "client-a".to_string(),
            label: "A".to_string(),
            paths: vec![PathBuf::from("/work/client-a/")],
            hourly_rate: None,
            currency: "JPY".to_string(),
            billable: true,
        }];
        assert_eq!(
            match_project(Path::new("/work/client-a/src"), &projects),
            "client-a"
        );
    }

    /// T-013: cwd=/tmp/random → None ("unassigned")
    #[test]
    fn t013_match_project_unassigned() {
        let projects = vec![Project {
            key: "client-a".to_string(),
            label: "A".to_string(),
            paths: vec![PathBuf::from("/work/client-a/")],
            hourly_rate: None,
            currency: "JPY".to_string(),
            billable: true,
        }];
        assert_eq!(
            match_project(Path::new("/tmp/random"), &projects),
            "unassigned"
        );
    }

    /// T-014: duration=22min, rounding=15min → 30min
    #[test]
    fn t014_round_up_to_next_15() {
        assert_eq!(round_duration(22, &RoundingUnit::Minutes15), 30);
    }

    /// T-015: duration=15min, rounding=15min → 15min (exact, no round up)
    #[test]
    fn t015_exact_boundary_no_round() {
        assert_eq!(round_duration(15, &RoundingUnit::Minutes15), 15);
    }

    /// T-024: process_events with until → sessions after cutoff excluded
    #[test]
    fn t024_process_events_filters_by_month_end() {
        // Events: Feb 28 and Mar 1
        let base_feb = "2026-02-28T10:00:00Z".parse::<DateTime<Utc>>().unwrap();
        let base_mar = "2026-03-01T10:00:00Z".parse::<DateTime<Utc>>().unwrap();
        let events = vec![
            Event {
                timestamp: base_feb,
                cwd: PathBuf::from("/work/proj"),
                source: "test".to_string(),
                event_type: crate::model::EventType::Commit,
                metadata: HashMap::new(),
            },
            Event {
                timestamp: base_mar,
                cwd: PathBuf::from("/work/proj"),
                source: "test".to_string(),
                event_type: crate::model::EventType::Commit,
                metadata: HashMap::new(),
            },
        ];
        let config = Config::default();
        let projects = vec![];
        let until = "2026-03-01T00:00:00Z".parse::<DateTime<Utc>>().unwrap();

        let sessions = process_events(events, &config, &projects, Some(until));
        // Only Feb event should remain
        assert_eq!(sessions.len(), 1);
        assert_eq!(sessions[0].start, base_feb);
    }

    /// T-025: 3 adjacent same-project sessions gap<30min → merge into 1
    #[test]
    fn t025_merge_adjacent_same_project_sessions() {
        // 3 sessions: 10:00-10:05, 10:10-10:15, 10:20-10:25 (all same project, gap=5min)
        let s1 = Session {
            start: "2026-03-10T10:00:00Z".parse().unwrap(),
            end: "2026-03-10T10:05:00Z".parse().unwrap(),
            project: "client-a".to_string(),
            events: vec![event_at(0, "/work/client-a")],
            duration_minutes: 5,
        };
        let s2 = Session {
            start: "2026-03-10T10:10:00Z".parse().unwrap(),
            end: "2026-03-10T10:15:00Z".parse().unwrap(),
            project: "client-a".to_string(),
            events: vec![event_at(10, "/work/client-a")],
            duration_minutes: 5,
        };
        let s3 = Session {
            start: "2026-03-10T10:20:00Z".parse().unwrap(),
            end: "2026-03-10T10:25:00Z".parse().unwrap(),
            project: "client-a".to_string(),
            events: vec![event_at(20, "/work/client-a")],
            duration_minutes: 5,
        };

        let merged = merge_adjacent_sessions(vec![s1, s2, s3], 30);
        assert_eq!(merged.len(), 1);
        // Duration spans from first start to last end: 25min
        assert_eq!(merged[0].duration_minutes, 25);
        assert_eq!(merged[0].events.len(), 3);
    }
}
