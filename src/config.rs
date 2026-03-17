use anyhow::{Context, Result};
use serde::Deserialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub fn normalize_path(path: &str) -> PathBuf {
    if let Some(rest) = path.strip_prefix("~/") {
        if let Ok(home) = std::env::var("HOME") {
            return PathBuf::from(home).join(rest);
        }
    }
    PathBuf::from(path)
}

#[derive(Debug)]
pub struct Config {
    pub gap_minutes: u32,
    pub rounding: RoundingUnit,
}

#[derive(Debug)]
pub enum RoundingUnit {
    Minutes15,
    Minutes30,
    Hour1,
}

#[derive(Debug)]
pub struct Project {
    pub key: String,
    pub label: String,
    pub paths: Vec<PathBuf>,
    pub hourly_rate: Option<f64>,
    pub currency: String,
    pub billable: bool,
}

// --- TOML deserialization intermediates ---

#[derive(Deserialize)]
struct ConfigFile {
    session: Option<SessionSection>,
}

#[derive(Deserialize)]
struct SessionSection {
    gap_minutes: Option<u32>,
    rounding: Option<String>,
}

#[derive(Deserialize)]
struct ProjectsFile {
    projects: Option<HashMap<String, ProjectEntry>>,
}

#[derive(Deserialize)]
struct ProjectEntry {
    label: String,
    hourly_rate: Option<f64>,
    currency: Option<String>,
    paths: Vec<String>,
    billable: Option<bool>,
}

// --- Implementations ---

impl Default for Config {
    fn default() -> Self {
        Self {
            gap_minutes: 30,
            rounding: RoundingUnit::Minutes15,
        }
    }
}

impl Config {
    pub fn from_str(s: &str) -> Result<Self> {
        let file: ConfigFile = toml::from_str(s).context("Failed to parse config.toml")?;
        let session = file.session.unwrap_or(SessionSection {
            gap_minutes: None,
            rounding: None,
        });

        Ok(Self {
            gap_minutes: session.gap_minutes.unwrap_or(30),
            rounding: session
                .rounding
                .as_deref()
                .map(RoundingUnit::parse)
                .unwrap_or(Ok(RoundingUnit::Minutes15))?,
        })
    }

    pub fn load_from(path: &str) -> Result<Self> {
        let p = Path::new(path);
        if !p.exists() {
            return Ok(Self::default());
        }
        let content = std::fs::read_to_string(p)
            .with_context(|| format!("Failed to read {}", path))?;
        Self::from_str(&content)
    }
}

impl RoundingUnit {
    fn parse(s: &str) -> Result<Self> {
        match s {
            "15min" => Ok(Self::Minutes15),
            "30min" => Ok(Self::Minutes30),
            "1h" => Ok(Self::Hour1),
            other => anyhow::bail!("Unknown rounding unit: {other}"),
        }
    }
}

impl Project {
    pub fn load_all_from_str(s: &str) -> Result<Vec<Self>> {
        let file: ProjectsFile =
            toml::from_str(s).context("Failed to parse projects.toml")?;

        let projects = file.projects.unwrap_or_default();
        let mut result: Vec<Self> = projects
            .into_iter()
            .map(|(key, entry)| Self {
                key,
                label: entry.label,
                paths: entry.paths.into_iter().map(|p| normalize_path(&p)).collect(),
                hourly_rate: entry.hourly_rate,
                currency: entry.currency.unwrap_or_else(|| "JPY".to_string()),
                billable: entry.billable.unwrap_or(true),
            })
            .collect();

        result.sort_by(|a, b| a.key.cmp(&b.key));
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// T-001: Valid config.toml string → Config::from_str → gap_minutes=30, rounding=15min
    #[test]
    fn t001_parse_valid_config_toml() {
        let toml_str = r#"
[session]
gap_minutes = 30
rounding = "15min"
"#;
        let config = Config::from_str(toml_str).unwrap();
        assert_eq!(config.gap_minutes, 30);
        assert!(matches!(config.rounding, RoundingUnit::Minutes15));
    }

    /// T-002: config.toml doesn't exist → Config::load → default Config
    #[test]
    fn t002_load_missing_config_returns_default() {
        let config = Config::load_from("/nonexistent/path/config.toml").unwrap();
        assert_eq!(config.gap_minutes, 30);
        assert!(matches!(config.rounding, RoundingUnit::Minutes15));
    }

    /// T-003: Valid projects.toml with 2 projects → 2 Projects parsed
    #[test]
    fn t003_parse_valid_projects_toml() {
        let toml_str = r#"
[projects.client-a]
label = "Client A - EC Site"
hourly_rate = 5000
currency = "JPY"
paths = ["~/work/client-a/"]

[projects.client-b]
label = "Client B - Admin"
hourly_rate = 80
currency = "USD"
paths = ["~/work/client-b/"]
"#;
        let projects = Project::load_all_from_str(toml_str).unwrap();
        assert_eq!(projects.len(), 2);

        let a = projects.iter().find(|p| p.key == "client-a").unwrap();
        assert_eq!(a.label, "Client A - EC Site");
        assert_eq!(a.hourly_rate, Some(5000.0));
        assert_eq!(a.currency, "JPY");
        assert!(a.billable);

        let b = projects.iter().find(|p| p.key == "client-b").unwrap();
        assert_eq!(b.label, "Client B - Admin");
        assert_eq!(b.hourly_rate, Some(80.0));
        assert_eq!(b.currency, "USD");
    }
}
