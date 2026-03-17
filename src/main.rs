use anyhow::{Context, Result};
use chrono::{Datelike, Utc};
use clap::{Parser, Subcommand};
use std::path::PathBuf;

use tally::collector::claude_code::ClaudeCodeCollector;
use tally::collector::git::{GitCollector, scan_repos};
use tally::collector::{Collector, collect_all, format_status};
use tally::config::{Config, Project};
use tally::engine::process_events;
use tally::output::csv_export::format_csv;
use tally::output::terminal::format_report;

#[derive(Parser)]
#[command(name = "tally", about = "Automatic time tracking for developers")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand, Debug, PartialEq)]
pub enum Commands {
    /// Show detected collectors and event counts
    Status,
    /// Show monthly report
    Report {
        /// Month to report (YYYY-MM)
        #[arg(long)]
        month: Option<String>,
        /// Filter by project
        #[arg(long)]
        project: Option<String>,
    },
    /// Show daily activity log
    Log {
        /// Date to show (YYYY-MM-DD)
        #[arg(long)]
        date: Option<String>,
    },
    /// Export data
    Export {
        /// Export as CSV
        #[arg(long)]
        csv: bool,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    let config_path = expand_home("~/.config/tally/config.toml");
    let projects_path = expand_home("~/.config/tally/projects.toml");

    let config = Config::load_from(&config_path.to_string_lossy())?;
    let projects_str = std::fs::read_to_string(&projects_path)
        .context("projects.toml not found. Create ~/.config/tally/projects.toml")?;
    let projects = Project::load_all_from_str(&projects_str)?;

    match &cli.command {
        Commands::Status => {
            let collectors = build_collectors(&projects);
            let since = month_start(None)?;
            let results = collect_all(&collectors, since);
            print!("{}", format_status(&results));
        }
        Commands::Report { month, project } => {
            let since = month_start(month.as_deref())?;
            let until = month_end(month.as_deref())?;
            let collectors = build_collectors(&projects);
            let results = collect_all(&collectors, since);
            let all_events: Vec<_> = results.into_iter().flat_map(|(_, e)| e).collect();
            let mut sessions = process_events(all_events, &config, &projects, Some(until));

            if let Some(proj) = project {
                sessions.retain(|s| s.project == *proj);
            }

            let default_month = current_month();
            let month_str = month.as_deref().unwrap_or(&default_month);
            print!("{}", format_report(&sessions, &projects, month_str));
        }
        Commands::Log { date: _ } => {
            println!("tally log: (not yet implemented for Phase 0)");
        }
        Commands::Export { csv } => {
            if *csv {
                let since = month_start(None)?;
                let collectors = build_collectors(&projects);
                let results = collect_all(&collectors, since);
                let all_events: Vec<_> = results.into_iter().flat_map(|(_, e)| e).collect();
                let sessions = process_events(all_events, &config, &projects, None);
                print!("{}", format_csv(&sessions)?);
            }
        }
    }

    Ok(())
}

fn build_collectors(projects: &[Project]) -> Vec<Box<dyn Collector>> {
    let all_paths: Vec<PathBuf> = projects.iter().flat_map(|p| p.paths.clone()).collect();
    let repo_paths = scan_repos(&all_paths);

    let mut collectors: Vec<Box<dyn Collector>> = Vec::new();
    collectors.push(Box::new(GitCollector { repo_paths }));
    collectors.push(Box::new(ClaudeCodeCollector::default()));
    collectors
}

fn month_start(month: Option<&str>) -> Result<chrono::DateTime<Utc>> {
    match month {
        Some(m) => {
            let date_str = format!("{m}-01T00:00:00Z");
            date_str
                .parse()
                .with_context(|| format!("Invalid month format: {m}. Use YYYY-MM"))
        }
        None => {
            let now = Utc::now();
            Ok(now
                .with_day(1)
                .unwrap()
                .date_naive()
                .and_hms_opt(0, 0, 0)
                .unwrap()
                .and_utc())
        }
    }
}

fn month_end(month: Option<&str>) -> Result<chrono::DateTime<Utc>> {
    let start = month_start(month)?;
    let next = if start.month() == 12 {
        start
            .with_year(start.year() + 1)
            .unwrap()
            .with_month(1)
            .unwrap()
    } else {
        start.with_month(start.month() + 1).unwrap()
    };
    Ok(next)
}

fn current_month() -> String {
    Utc::now().format("%Y-%m").to_string()
}

fn expand_home(path: &str) -> PathBuf {
    if let Some(rest) = path.strip_prefix("~/") {
        if let Ok(home) = std::env::var("HOME") {
            return PathBuf::from(home).join(rest);
        }
    }
    PathBuf::from(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    /// T-021: CLI args "report --month 2026-02" → parse → Report { month: 2026-02 }
    #[test]
    fn t021_cli_routing_report_with_month() {
        let cli = Cli::parse_from(["tally", "report", "--month", "2026-02"]);
        match cli.command {
            Commands::Report { month, project } => {
                assert_eq!(month.as_deref(), Some("2026-02"));
                assert!(project.is_none());
            }
            other => panic!("Expected Report, got {other:?}"),
        }
    }
}
