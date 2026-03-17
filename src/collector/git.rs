use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::model::{Event, EventType};

use super::Collector;

pub struct GitCollector {
    pub repo_paths: Vec<PathBuf>,
}

impl Collector for GitCollector {
    fn name(&self) -> &str {
        "git"
    }

    fn detect(&self) -> bool {
        !self.repo_paths.is_empty()
    }

    fn collect(&self, since: DateTime<Utc>) -> Result<Vec<Event>> {
        let mut all_events = Vec::new();
        for repo in &self.repo_paths {
            match collect_from_repo(repo, since) {
                Ok(events) => all_events.extend(events),
                Err(e) => eprintln!("Warning: skipping {}: {e}", repo.display()),
            }
        }
        all_events.sort_by_key(|e| e.timestamp);
        Ok(all_events)
    }
}

fn collect_from_repo(repo: &Path, since: DateTime<Utc>) -> Result<Vec<Event>> {
    let since_str = since.format("%Y-%m-%dT%H:%M:%S").to_string();
    let output = Command::new("git")
        .args([
            "-C",
            &repo.to_string_lossy(),
            "log",
            "--format=%H %aI %s",
            "--all",
            &format!("--after={since_str}"),
        ])
        .output()
        .context("Failed to run git log")?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        eprintln!("Warning: git log failed for {}: {stderr}", repo.display());
        return Ok(vec![]);
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    parse_log(&stdout, repo)
}

pub fn parse_log(log_output: &str, repo_path: &Path) -> Result<Vec<Event>> {
    log_output
        .lines()
        .filter(|line| !line.is_empty())
        .map(|line| parse_log_line(line, repo_path))
        .collect()
}

fn parse_log_line(line: &str, repo_path: &Path) -> Result<Event> {
    let parts: Vec<&str> = line.splitn(3, ' ').collect();
    if parts.len() < 3 {
        anyhow::bail!("Invalid git log line: {line}");
    }

    let hash = parts[0];
    let timestamp: DateTime<Utc> = parts[1]
        .parse::<DateTime<chrono::FixedOffset>>()
        .with_context(|| format!("Invalid timestamp: {}", parts[1]))?
        .with_timezone(&Utc);
    let message = parts[2];

    let mut metadata = std::collections::HashMap::new();
    metadata.insert("hash".to_string(), hash.to_string());
    metadata.insert("message".to_string(), message.to_string());

    Ok(Event {
        timestamp,
        cwd: repo_path.to_path_buf(),
        source: "git".to_string(),
        event_type: EventType::Commit,
        metadata,
    })
}

pub fn scan_repos(paths: &[PathBuf]) -> Vec<PathBuf> {
    let mut repos = Vec::new();
    for p in paths {
        let expanded = expand_tilde(p);
        if expanded.join(".git").is_dir() {
            repos.push(expanded);
        } else if expanded.is_dir() {
            // Scan one level of subdirectories
            if let Ok(entries) = std::fs::read_dir(&expanded) {
                for entry in entries.flatten() {
                    let child = entry.path();
                    if child.is_dir() && child.join(".git").is_dir() {
                        repos.push(child);
                    }
                }
            }
        }
    }
    repos.sort();
    repos
}

fn expand_tilde(path: &Path) -> PathBuf {
    crate::config::normalize_path(&path.to_string_lossy())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// T-004: git log output (3 commits) → parse_log → 3 Events(type=Commit)
    #[test]
    fn t004_parse_log_three_commits() {
        let log = "\
abc1234 2026-03-10T10:00:00+09:00 fix: login bug
def5678 2026-03-10T11:30:00+09:00 feat: add cart
ghi9012 2026-03-10T14:00:00+09:00 docs: update README";

        let events = parse_log(log, Path::new("/work/repo")).unwrap();
        assert_eq!(events.len(), 3);
        for e in &events {
            assert!(matches!(e.event_type, EventType::Commit));
            assert_eq!(e.source, "git");
            assert_eq!(e.cwd, PathBuf::from("/work/repo"));
        }
    }

    /// T-005: ISO 8601 timestamps → parse_log → UTC normalized
    #[test]
    fn t005_timestamps_normalized_to_utc() {
        let log = "abc1234 2026-03-10T10:00:00+09:00 some commit";
        let events = parse_log(log, Path::new("/work/repo")).unwrap();
        use chrono::Timelike;
        let ts = events[0].timestamp;
        // +09:00 → UTC = 01:00
        assert_eq!(ts.hour(), 1);
    }

    /// T-019: paths with git/non-git dirs → scan_repos → only .git dirs returned
    #[test]
    fn t019_scan_repos_filters_git_dirs() {
        let tmp = std::env::temp_dir().join("tally-test-scan");
        let git_repo = tmp.join("has-git");
        let no_git = tmp.join("no-git");

        // Setup
        std::fs::create_dir_all(git_repo.join(".git")).ok();
        std::fs::create_dir_all(&no_git).ok();

        let repos = scan_repos(&[git_repo.clone(), no_git.clone()]);
        assert_eq!(repos.len(), 1);
        assert_eq!(repos[0], git_repo);

        // Cleanup
        std::fs::remove_dir_all(&tmp).ok();
    }

    /// T-022: Parent dir path with child git repos → scan_repos → child repos returned
    #[test]
    fn t022_scan_repos_discovers_child_repos() {
        let tmp = std::env::temp_dir().join("tally-test-scan-children");
        let child_a = tmp.join("repo-a");
        let child_b = tmp.join("repo-b");
        let child_no_git = tmp.join("not-a-repo");

        // Setup
        std::fs::create_dir_all(child_a.join(".git")).ok();
        std::fs::create_dir_all(child_b.join(".git")).ok();
        std::fs::create_dir_all(&child_no_git).ok();

        let repos = scan_repos(&[tmp.clone()]);
        assert_eq!(repos.len(), 2);
        assert!(repos.contains(&child_a));
        assert!(repos.contains(&child_b));

        // Cleanup
        std::fs::remove_dir_all(&tmp).ok();
    }
}
