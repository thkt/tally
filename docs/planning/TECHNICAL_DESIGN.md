# tally — Technical Design

## Architecture

```
┌─────────── Collectors (plugins) ─────────────┐
│                                               │
│  git log         ← 全環境共通(必須)           │
│  Claude Code     ← ~/.claude/history.jsonl    │
│  Cursor          ← ~/.cursor/ 配下            │
│  Codex CLI       ← ~/.codex/ 配下             │
│  Copilot CLI     ← GitHub CLI拡張のログ       │
│  Gemini CLI      ← ~/.gemini/ 配下(推定)      │
│  Generic         ← パス+フォーマット指定      │
│                                               │
└────────────────┬──────────────────────────────┘
                 │
          ┌──────▼──────┐
          │ Unified Event │  timestamp + cwd + source + metadata
          └──────┬──────┘
                 │
          ┌──────▼──────┐
          │ Core Engine  │  cwd→projectマッチ(最長一致)
          │              │  セッション分割(gap threshold)
          │              │  cwd変更で按分
          │              │  Issue紐付け
          │              │  集計・丸め
          └──────┬──────┘
                 │
          ┌──────▼──────┐
          │   Outputs    │  CSV / JSON / terminal
          │  (Adapters)  │  freee / Stripe / QuickBooks [Pro]
          │              │  Google Sheets / PDF [Pro]
          └─────────────┘
```

## Core Data Model

### Event (Collector出力の共通型)

```rust
pub struct Event {
    pub timestamp: DateTime<Utc>,
    pub cwd: PathBuf,
    pub source: String,        // "git", "claude-code", "cursor", ...
    pub event_type: EventType, // Commit, AiChat, FileEdit, Command
    pub metadata: HashMap<String, String>,
}

pub enum EventType {
    Commit,   // git commit
    AiChat,   // AI tool interaction
    FileEdit, // editor heartbeat
    Command,  // shell command
    Manual,   // 手動補正
}
```

### Collector trait

```rust
pub trait Collector {
    fn name(&self) -> &str;
    fn detect(&self) -> bool;  // ログの存在を自動検出
    fn collect(&self, since: DateTime<Utc>) -> Result<Vec<Event>>;
}
```

`detect()` でインストール済みツールを自動検出。設定不要で動く。

### Session

```rust
pub struct Session {
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
    pub project: String,       // projects.toml のキー
    pub events: Vec<Event>,
    pub duration_minutes: u32, // 丸め後
}
```

### Project Config

```rust
pub struct Project {
    pub label: String,
    pub paths: Vec<PathBuf>,
    pub hourly_rate: Option<f64>,
    pub currency: String,       // "JPY", "USD"
    pub billable: bool,         // default: true
}
```

## Algorithm

### Session Detection

1. 全Collectorからイベント収集
2. タイムスタンプでソート
3. ギャップ閾値(default: 30min)でセッション分割
4. セッション内のcwd変更を検知→プロジェクト別にスプリット

```
Events:
  10:00 cwd=/work/client-a  (commit)
  10:15 cwd=/work/client-a  (ai_chat)
  10:20 cwd=/work/client-a  (commit)
  10:25 cwd=~/.claude        (ai_chat)  ← cwd変更検知
  10:30 cwd=/work/client-a  (ai_chat)  ← 戻った

Result:
  client-a: 10:00-10:20 + 10:30-10:30 = 25min
  .claude:  10:25-10:25 = 5min
```

### Project Matching

cwdをprojects.tomlのpathsと最長一致でマッチ。
マッチしない場合は "unassigned" に分類(月末に手動振り分け)。

### Rounding

- 設定可能: 15min / 30min / 1h
- default: 15min(受託の業界標準)
- session単位で切り上げ

### Issue Linking

commit message / branch名からIssue番号を抽出:

```
patterns:
  - '#(\d+)'                  # fix #123
  - '([A-Z]+-\d+)'            # PROJ-42
  - 'feature/(\d+)'           # feature/123-desc
```

## Config Files

### ~/.config/tally/config.toml

```toml
[session]
gap_minutes = 30
rounding = "15min"

[issue]
patterns = [
  '#(\d+)',
  '([A-Z]+-\d+)',
]

[collectors]
git = { enabled = true }
claude_code = { enabled = true }
cursor = { enabled = true }

# Custom collector
[collectors.custom]
path = "~/.some-tool/logs/*.jsonl"
format = "jsonl"
timestamp_field = "ts"
cwd_field = "working_dir"
```

### ~/.config/tally/projects.toml

```toml
[projects.client-a]
label = "Client A - EC Site Renewal"
hourly_rate = 5000
currency = "JPY"
paths = ["~/work/client-a/"]

[projects.client-b]
label = "Client B - Admin Panel"
hourly_rate = 80
currency = "USD"
paths = ["~/work/client-b/"]

[projects.oss]
label = "Personal OSS"
billable = false
paths = ["~/GitHub/"]
```

## CLI Interface

```bash
# 基本レポート
tally report                    # 今月の全プロジェクト
tally report --month 2026-02    # 指定月
tally report --project client-a # プロジェクト指定

# 日別詳細
tally log                       # 今日のアクティビティログ
tally log --date 2026-03-10     # 指定日

# 未分類の振り分け
tally assign                    # unassigned セッションの対話的振り分け

# エクスポート
tally export --csv              # CSV出力
tally export --json             # JSON出力
tally export --freee            # [Pro] freee API連携
tally export --stripe           # [Pro] Stripe Invoicing

# 請求書
tally invoice --project client-a --month 2026-02  # [Pro] PDF生成

# Collector状態
tally status                    # 検出されたCollector一覧とイベント数

# ライセンス
tally activate <key>            # Pro ライセンス有効化
```

## Tech Stack

| 層              | 選定                                       | 理由                                                         |
| --------------- | ------------------------------------------ | ------------------------------------------------------------ |
| CLI             | Rust                                       | 高速。シングルバイナリ配布。`brew install` / `cargo install` |
| git parse       | `gix` crate                                | libgit2よりRustネイティブ                                    |
| TOML parse      | `toml` crate                               | 標準的                                                       |
| GitHub API      | `octocrab`                                 | Rust GitHub API client                                       |
| Terminal output | `comfy-table` or `tabled`                  | テーブル表示                                                 |
| TUI (assign)    | `ratatui`                                  | 対話的UI                                                     |
| PDF             | `printpdf` or `typst`                      | 請求書生成 [Pro]                                             |
| License         | Ed25519 署名検証                           | オフラインでキー検証                                         |
| Distribution    | brew tap + cargo install + GitHub Releases | クロスプラットフォーム                                       |

## Output Example

```
$ tally report --month 2026-03

=== tally report: 2026-03 ===

■ Client A - EC Site Renewal (¥5,000/h)               billable
  03/10   3.25h   Issue #45 Product list page
  03/11   5.00h   Issue #48 Cart feature
  03/13   4.50h   Issue #48 Cart feature (cont.)
  ─────────────────────────────────────
  Subtotal: 12.75h → ¥63,750

■ Client B - Admin Panel ($80/h)                       billable
  03/12   0.50h   PR #12 Review fixes
  03/14   2.00h   Issue #8 Permission management
  ─────────────────────────────────────
  Subtotal: 2.50h → $200.00

■ Personal OSS                                     non-billable
  Total: 26.50h (guardrails 8h, formatter 6h, ...)

■ Unassigned (1 session, 0.25h)
  03/10  0.25h  cwd: ~/Downloads/sandbox
  → Run `tally assign` to categorize

─────────────────────────────────────
Billable total: 15.25h
```

## Collector Specifications

### git Collector

- Source: `git log --format="%H %aI %s" --all`
- 全projects.toml paths内のgitリポジトリを自動検出
- Event: timestamp=author date, cwd=repo root, type=Commit

### Claude Code Collector

- Source: `~/.claude/history.jsonl`
- Format: JSONL with `timestamp`(int, epoch ms), `sessionId`, `cwd`
- Event: timestamp=entry time, cwd=entry cwd, type=AiChat
- cwd変更を行ごとに追跡

### Cursor Collector [要調査]

- Source: `~/.cursor/` 配下(format未確認)
- Phase 1以降で調査・実装

### Generic Collector

- ユーザー定義のJSONL/CSVログを読み取り
- config.tomlでpath, format, field mappingを指定
