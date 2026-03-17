use chrono::{DateTime, Utc};
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Clone)]
pub struct Event {
    pub timestamp: DateTime<Utc>,
    pub cwd: PathBuf,
    pub source: String,
    pub event_type: EventType,
    pub metadata: HashMap<String, String>,
}

#[derive(Clone)]
pub enum EventType {
    Commit,
    AiChat,
}

pub struct Session {
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
    pub project: String,
    pub events: Vec<Event>,
    pub duration_minutes: u32,
}
