# Spec: Phase 0 — Dogfood

Updated: 2026-03-17
SOW: .claude/workspace/planning/2026-03-17-phase0-dogfood/sow.md

## Functional Requirements

| ID     | Description                                      | Input                     | Output                      | Implements |
| ------ | ------------------------------------------------ | ------------------------- | --------------------------- | ---------- |
| FR-001 | config.toml をパースしセッション設定を取得する   | TOML file path            | Config struct               | AC-1       |
| FR-002 | projects.toml をパースしプロジェクト一覧を取得   | TOML file path            | Vec\<Project\>              | AC-1       |
| FR-003 | projects paths 内の git リポジトリを検出する     | Vec\<PathBuf\>            | Vec\<PathBuf\> (repo roots) | AC-1       |
| FR-004 | git log から commit イベントを収集する           | repo path, since date     | Vec\<Event\>                | AC-2       |
| FR-005 | Claude Code session JSONL からイベントを収集する | ~/.claude/projects/ path  | Vec\<Event\>                | AC-2       |
| FR-006 | サブエージェントの重複エントリを除去する         | Vec\<Event\>              | Vec\<Event\> (deduped)      | AC-2       |
| FR-007 | gap threshold でイベントをセッション分割する     | Vec\<Event\>, gap minutes | Vec\<Session\>              | AC-3       |
| FR-008 | cwd 変更でセッション内プロジェクトをスプリット   | Session                   | Vec\<Session\>              | AC-3       |
| FR-009 | cwd を最長パス一致でプロジェクトに照合する       | cwd, Vec\<Project\>       | Option\<String\>            | AC-3       |
| FR-010 | セッション duration を rounding 単位で切り上げ   | duration, rounding unit   | rounded duration            | AC-3       |
| FR-011 | 月次プロジェクト別サマリをターミナル表示する     | Vec\<Session\>, month     | formatted terminal output   | AC-4       |
| FR-012 | セッション一覧を CSV 出力する                    | Vec\<Session\>            | CSV string                  | AC-4       |
| FR-013 | 検出 collector とイベント数を表示する            | collector registry        | formatted status output     | AC-1       |
| FR-014 | CLI コマンドをルーティングする                   | CLI args                  | subcommand dispatch         | AC-4       |

Validation:

| FR     | Rule                                     | Error                                            |
| ------ | ---------------------------------------- | ------------------------------------------------ |
| FR-001 | config.toml が存在しない場合デフォルト値 | Warning 出力、デフォルト Config で続行           |
| FR-002 | projects.toml が存在しない場合           | Error: "projects.toml not found. Run tally init" |
| FR-004 | git コマンドが見つからない場合           | Warning: "git not found, skipping git collector" |
| FR-005 | ~/.claude/projects/ が存在しない場合     | Warning: "Claude Code logs not found, skipping"  |
| FR-010 | rounding が 0 以下                       | Error: "rounding must be positive"               |

## Domain Model

### Data Model

```rust
pub struct Event {
    pub timestamp: DateTime<Utc>,       // FR-004, FR-005
    pub cwd: PathBuf,                   // FR-005, FR-008, FR-009
    pub source: String,                 // FR-004, FR-005 ("git", "claude-code")
    pub event_type: EventType,          // FR-004, FR-005
    pub metadata: HashMap<String, String>, // FR-004 (hash, message)
}

pub enum EventType {
    Commit,   // FR-004
    AiChat,   // FR-005
}

pub struct Session {
    pub start: DateTime<Utc>,           // FR-007
    pub end: DateTime<Utc>,             // FR-007
    pub project: String,                // FR-009
    pub events: Vec<Event>,             // FR-007
    pub duration_minutes: u32,          // FR-010 (rounded)
}

pub struct Project {
    pub key: String,                    // FR-002
    pub label: String,                  // FR-002
    pub paths: Vec<PathBuf>,            // FR-002, FR-003
    pub hourly_rate: Option<f64>,       // FR-002
    pub currency: String,               // FR-002
    pub billable: bool,                 // FR-002
}

pub struct Config {
    pub gap_minutes: u32,               // FR-001, FR-007
    pub rounding: RoundingUnit,         // FR-001, FR-010
}

pub enum RoundingUnit {
    Minutes15,  // default
    Minutes30,
    Hour1,
}
```

| Model   | Fields                                             | Used By                |
| ------- | -------------------------------------------------- | ---------------------- |
| Event   | timestamp, cwd, source, event_type, metadata       | FR-004,005,007,008     |
| Session | start, end, project, events, duration_minutes      | FR-007,008,010,011,012 |
| Project | key, label, paths, hourly_rate, currency, billable | FR-002,003,009         |
| Config  | gap_minutes, rounding                              | FR-001,007,010         |

### Entities

| Entity  | Attributes                   | Invariants                     | FR         |
| ------- | ---------------------------- | ------------------------------ | ---------- |
| Event   | timestamp, cwd, source, type | timestamp is required          | FR-004,005 |
| Session | start, end, project, events  | start ≤ end, events.len() ≥ 1  | FR-007,008 |
| Project | key, label, paths            | paths.len() ≥ 1, key is unique | FR-002     |

### Business Rules

| ID     | Rule                 | Description                                          | Enforced By      | FR         |
| ------ | -------------------- | ---------------------------------------------------- | ---------------- | ---------- |
| BR-001 | Gap session split    | Events with gap ≥ threshold start a new session      | engine.rs        | FR-007     |
| BR-002 | CWD project match    | cwd matched to project by longest path prefix        | engine.rs        | FR-009     |
| BR-003 | Session rounding     | Duration rounded up to rounding unit                 | engine.rs        | FR-010     |
| BR-004 | Subagent dedup       | Subagent entries overlapping parent session excluded | claude_code.rs   | FR-006     |
| BR-005 | Graceful degradation | Missing collector → warn and continue with others    | collector/mod.rs | FR-004,005 |

## Implementation

| Phase | FRs                | Files                                                     | Note                          |
| ----- | ------------------ | --------------------------------------------------------- | ----------------------------- |
| 1     | FR-001,002         | model.rs, config.rs, lib.rs                               |                               |
| 2     | FR-003,004,013,014 | collector/mod.rs, collector/git.rs, main.rs               | FR-014: status subcommand     |
| 3     | FR-005,006         | collector/claude_code.rs, collector/mod.rs                |                               |
| 4     | FR-007,008,009,010 | engine.rs                                                 |                               |
| 5     | FR-011,012,014     | output/mod.rs, output/terminal.rs, output/csv.rs, main.rs | FR-014: report,log,export追加 |

## Test Scenarios

| ID    | Type        | FR     | Given                                                  | When                               | Then                                                                         |
| ----- | ----------- | ------ | ------------------------------------------------------ | ---------------------------------- | ---------------------------------------------------------------------------- |
| T-001 | unit        | FR-001 | 有効な config.toml 文字列                              | Config::from_str を呼ぶ            | gap_minutes=30, rounding=15min がパースされる                                |
| T-002 | unit        | FR-001 | config.toml が存在しない                               | Config::load を呼ぶ                | デフォルト Config が返る                                                     |
| T-003 | unit        | FR-002 | 有効な projects.toml 文字列 (2プロジェクト)            | Projects::from_str を呼ぶ          | 2つの Project がまさしくパースされる                                         |
| T-004 | unit        | FR-004 | git log 出力文字列 (3 commits)                         | GitCollector::parse_log を呼ぶ     | 3つの Event(type=Commit) が返る                                              |
| T-005 | unit        | FR-004 | ISO 8601 タイムスタンプ付き git log                    | GitCollector::parse_log を呼ぶ     | timestamp が UTC に正規化される                                              |
| T-006 | unit        | FR-005 | Claude Code session JSONL (user+assistant+progress)    | ClaudeCodeCollector::parse_session | 3つの Event(type=AiChat) が返る                                              |
| T-007 | unit        | FR-005 | file-history-snapshot type のエントリ                  | ClaudeCodeCollector::parse_session | スキップされ Event に含まれない                                              |
| T-008 | unit        | FR-006 | 親セッションとサブエージェントのイベント               | dedup_subagents を呼ぶ             | サブエージェント重複が除去される                                             |
| T-009 | unit        | FR-007 | 5イベント (3つ連続 + 45min gap + 2つ連続)              | detect_sessions(gap=30) を呼ぶ     | 2つの Session が返る                                                         |
| T-010 | unit        | FR-007 | 3イベント全て10min間隔                                 | detect_sessions(gap=30) を呼ぶ     | 1つの Session が返る                                                         |
| T-011 | unit        | FR-008 | 1セッション内で cwd が /a → /b → /a と変化 (10min間隔) | split_by_project を呼ぶ            | 3 sub-sessions: project-a(0-10min), project-b(10-20min), project-a(20-30min) |
| T-012 | unit        | FR-009 | cwd=/work/client-a/src, paths=[/work/client-a/]        | match_project を呼ぶ               | "client-a" が返る                                                            |
| T-013 | unit        | FR-009 | cwd=/tmp/random                                        | match_project を呼ぶ               | None ("unassigned") が返る                                                   |
| T-014 | unit        | FR-010 | duration=22min, rounding=15min                         | round_duration を呼ぶ              | 30min が返る                                                                 |
| T-015 | unit        | FR-010 | duration=15min, rounding=15min                         | round_duration を呼ぶ              | 15min が返る (ちょうどは切り上げなし)                                        |
| T-016 | unit        | FR-011 | 2プロジェクト分の Session データ                       | format_terminal_report を呼ぶ      | プロジェクト別サマリ + subtotal が含まれる                                   |
| T-017 | unit        | FR-012 | Session データ                                         | format_csv を呼ぶ                  | ヘッダ行 + データ行の有効 CSV が返る                                         |
| T-018 | integration | AC-1-5 | 実 ~/.claude/ + git repos                              | `tally report --month 2026-02`     | 出力が体感と一致 (manual verification)                                       |
| T-019 | unit        | FR-003 | git repo 2つ + 非git dir 1つを含む paths               | scan_repos を呼ぶ                  | .git を持つ2ディレクトリのみ返る                                             |
| T-020 | unit        | FR-013 | 2つの collector (git: 5件, claude-code: 10件)          | format_status を呼ぶ               | 各 collector 名とイベント数が表示される                                      |
| T-021 | unit        | FR-014 | CLI args "report --month 2026-02"                      | parse_args を呼ぶ                  | Report { month: 2026-02 } が返る                                             |
| T-022 | unit        | FR-003 | 親ディレクトリ paths 内にサブディレクトリ git repo     | scan_repos を呼ぶ                  | サブディレクトリ内の .git を持つ repo が返る                                 |
| T-023 | unit        | FR-005 | CC session JSONL 100行同一sessionId                    | parse_session → aggregate          | sessionId毎に境界イベントのみ返る                                            |
| T-024 | unit        | FR-007 | process_events に month_end 指定                       | sessions filtered                  | 指定月以降のセッションが除外される                                           |
| T-025 | unit        | FR-007 | 同一project隣接3セッション gap<30min                   | merge_adjacent_sessions            | 1セッションにマージされ duration が合算される                                |

## Non-Functional Requirements

| ID      | Category    | Requirement                           | Target            | Validates |
| ------- | ----------- | ------------------------------------- | ----------------- | --------- |
| NFR-001 | performance | 1ヶ月分のイベント処理                 | < 5 sec           | AC-4      |
| NFR-002 | resilience  | collector 失敗時も他 collector で続行 | warn + continue   | AC-1      |
| NFR-003 | usability   | config なしでもデフォルトで動作       | zero-config start | AC-1      |
| NFR-004 | correctness | タイムゾーン正規化                    | UTC 統一          | AC-2      |

## Dependencies

| Type     | Name        | Purpose                       | Used By            |
| -------- | ----------- | ----------------------------- | ------------------ |
| external | clap        | CLI argument parsing          | FR-014             |
| external | serde       | serialization/deserialization | FR-001,002,005     |
| external | toml        | TOML config parsing           | FR-001,002         |
| external | serde_json  | JSONL parsing                 | FR-005             |
| external | chrono      | timestamp handling            | FR-004,005,007,010 |
| external | anyhow      | application error handling    | all                |
| external | thiserror   | library error types           | all                |
| external | comfy-table | terminal table formatting     | FR-011,013         |
| external | csv         | CSV writing                   | FR-012             |

## Implementation Checklist

- [ ] Phase 1: Core Models + Config (FR-001, FR-002)
- [ ] Phase 2: Collector Framework + Git Collector + CLI (FR-003, FR-004, FR-013, FR-014)
- [ ] Phase 3: Claude Code Collector (FR-005, FR-006)
- [ ] Phase 4: Core Engine (FR-007, FR-008, FR-009, FR-010)
- [ ] Phase 5: Output + Full CLI (FR-011, FR-012, FR-014)
- [ ] Phase 6: Self-validation with real data (AC-5)

## Traceability Matrix

| AC   | FR                 | Test                          | NFR         |
| ---- | ------------------ | ----------------------------- | ----------- |
| AC-1 | FR-001,002,003,013 | T-001,002,003,019,020         | NFR-002,003 |
| AC-2 | FR-004,005,006     | T-004,005,006,007,008         | NFR-004     |
| AC-3 | FR-007,008,009,010 | T-009,010,011,012,013,014,015 | —           |
| AC-4 | FR-011,012,014     | T-016,017,021                 | NFR-001     |
| AC-5 | —                  | T-018                         | —           |
