# SOW: Phase 0 — Dogfood

## Status

draft

## Overview

| Field     | Value                                                            |
| --------- | ---------------------------------------------------------------- |
| Purpose   | 自分の先月の工数を正確に自動計測し、体感と一致させる             |
| Target    | src/ 全体 (新規プロジェクト)                                     |
| Approach  | Layer-First + Vertical Slice hybrid: 型先行定義 + Phase毎CLI統合 |
| Reference | docs/planning/TECHNICAL_DESIGN.md, COLLECTOR_FORMATS.md          |

## Background

受託フリーランスエンジニアの工数記録は手動で2-4h/月の事務負担。
git log単体では実作業の36%しか捕捉できず、AI対話が60%を占める現実がある（2026年3月実データ検証済み）。

Phase 0は自分自身の先月データで精度を検証するdogfoodフェーズ。
プロダクトとしてのリリースはPhase 1以降。

## Scope

### In Scope

| Target                | Change                                   | Files |
| --------------------- | ---------------------------------------- | ----- |
| Core models           | Event, EventType, Session 型定義         | 2     |
| Config                | config.toml + projects.toml パース       | 1     |
| Collector trait       | Collector trait + registry               | 1     |
| Git collector         | git log コマンド実行 → Event 変換        | 1     |
| Claude Code collector | Session JSONL パース → Event 変換        | 1     |
| Core engine           | セッション検出 + プロジェクト照合 + 丸め | 1     |
| Terminal report       | 月次プロジェクト別サマリ表示             | 1     |
| CSV export            | セッション一覧 CSV 出力                  | 1     |
| CLI                   | clap derive: status, report, log, export | 1     |

### Out of Scope

- `tally assign` (TUI振り分け → Phase 2)
- `tally invoice` (PDF生成 → Phase 3)
- Output Adapter (freee, Stripe → Phase 3)
- gix crate (Phase 1で移行)
- Cursor / Codex CLI collector (Phase 2)
- ライセンス管理

### YAGNI Checklist

- [ ] Complex permission management
- [ ] Analytics/monitoring dashboards
- [ ] Caching layers
- [ ] Multi-tenant / API versioning
- [ ] Real-time notifications
- [ ] Batch processing / scheduled jobs

## Acceptance Criteria

### AC-1: Collector auto-detection

- [ ] projects.tomlのpaths内のgitリポジトリを自動検出する
- [ ] ~/.claude/projects/ 内のClaude Codeセッションログを自動検出する
- [ ] `tally status` が検出されたcollectorとイベント数を表示する

### AC-2: Accurate time capture

- [ ] git commitのauthor dateが正しいタイムスタンプでEventに変換される
- [ ] Claude CodeセッションJSONLのtimestamp + cwdがまさしくEventに変換される
- [ ] サブエージェントの重複エントリが除去される

### AC-3: Session detection and project classification

- [ ] gap threshold (default 30min) でイベントがセッション分割される
- [ ] cwd変更でセッション内プロジェクトがスプリットされる
- [ ] cwd → Projectは最長パス一致で照合される
- [ ] マッチしないcwdは "unassigned" に分類される
- [ ] セッションdurationがrounding単位 (default 15min) で切り上げられる

### AC-4: Report output

- [ ] `tally report` が今月の全プロジェクト月次サマリを表示する
- [ ] `tally report --month 2026-02` が指定月で動作する
- [ ] `tally report --project <name>` がプロジェクト指定で動作する
- [ ] `tally export --csv` が有効なCSVを出力する

### AC-5: Self-validation (Phase 0 gate)

- [ ] 自分の2026-02月の工数が出力される
- [ ] 2026-02月の手動工数記録をベースラインとし、±20%以内に収まる

## Implementation Plan

### Phase 1: Core Models + Config (3 files)

| Step | Action                                | Files |
| ---- | ------------------------------------- | ----- |
| 1    | Event, EventType, Session 型定義      | 1     |
| 2    | Config, Project struct + TOML parsing | 1     |
| 3    | lib.rs module宣言                     | 1     |

Files: 3 (model.rs, config.rs, lib.rs)

### Phase 2: Collector Framework + Git Collector + CLI (3 files)

| Step | Action                               | Files |
| ---- | ------------------------------------ | ----- |
| 1    | Collector trait + collector registry | 1     |
| 2    | Git collector (git log → Events)     | 1     |
| 3    | main.rs: clap CLI + `tally status`   | 1     |

Files: 3 (collector/mod.rs, collector/git.rs, main.rs)

### Phase 3: Claude Code Collector (2 files)

| Step | Action                            | Files |
| ---- | --------------------------------- | ----- |
| 1    | Session JSONL discovery + parsing | 1     |
| 2    | collector registry に追加         | 1     |

Files: 2 (collector/claude_code.rs, collector/mod.rs modify)

### Phase 4: Core Engine (1 file)

| Step | Action                                        | Files |
| ---- | --------------------------------------------- | ----- |
| 1    | Session detection (gap threshold + cwd split) | 1     |
| 2    | Project matching (longest prefix)             | 1     |
| 3    | Duration calculation + rounding               | 1     |

Files: 1 (engine.rs)

### Phase 5: Output + Full CLI (4 files)

| Step | Action                                    | Files |
| ---- | ----------------------------------------- | ----- |
| 1    | Output format dispatch                    | 1     |
| 2    | Terminal report formatter                 | 1     |
| 3    | CSV export                                | 1     |
| 4    | main.rs: report, log, export コマンド追加 | 1     |

Files: 4 (output/mod.rs, output/terminal.rs, output/csv.rs, main.rs modify)

## Test Plan

| Test | AC   | Target              | Verification                                      |
| ---- | ---- | ------------------- | ------------------------------------------------- |
| T-1  | AC-1 | Config parsing      | config.toml + projects.toml をまさしくパースする  |
| T-2  | AC-1 | Git detection       | paths 内の .git ディレクトリを検出する            |
| T-3  | AC-2 | Git collector       | git log 出力を Event に正しく変換する             |
| T-4  | AC-2 | CC collector        | Session JSONL を Event に正しく変換する           |
| T-5  | AC-2 | CC subagent dedup   | サブエージェントの重複を除去する                  |
| T-6  | AC-3 | Session split (gap) | 30min 超ギャップでセッション分割する              |
| T-7  | AC-3 | Session split (cwd) | cwd 変更でセッション内スプリットする              |
| T-8  | AC-3 | Project matching    | 最長パス一致でプロジェクト照合する                |
| T-9  | AC-3 | Unassigned          | マッチしない cwd を unassigned に分類する         |
| T-10 | AC-3 | Rounding            | 15min 単位で切り上げする                          |
| T-11 | AC-4 | Terminal report     | 月次サマリのフォーマットが仕様通りである          |
| T-12 | AC-4 | CSV export          | 有効な CSV が出力される                           |
| T-13 | AC-1 | Repo scanning       | paths 内の git/非git ディレクトリを正しく判別する |
| T-14 | AC-1 | Status display      | collector 名とイベント数を正しく表示する          |
| T-15 | AC-4 | CLI routing         | サブコマンドがまさしくディスパッチされる            |

## Risks

| Risk                             | Impact | Mitigation                                        |
| -------------------------------- | ------ | ------------------------------------------------- |
| Claude Code ログフォーマット変更 | HIGH   | COLLECTOR_FORMATS.md と実データで都度検証         |
| git log の timezone 問題         | MED    | author date (ISO 8601) を使い UTC 正規化          |
| セッション検出の精度不足         | HIGH   | 自分の体感と比較し gap threshold を調整可能にする |
| 大量ログでのパフォーマンス劣化   | LOW    | Phase 0 は1人分。問題化したら Phase 1 で対応      |
