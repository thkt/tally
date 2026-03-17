# Collector Data Source Formats

Collector実装に必要な各ツールのログフォーマット仕様。

## Claude Code

2つのログソースがある。

### history.jsonl (セッション一覧)

場所: `~/.claude/history.jsonl`

フィールド:

| Field | Type | Description |
|-------|------|-------------|
| timestamp | int (epoch ms) | エントリ時刻 |
| project | string | プロジェクトパス |
| display | object | 表示情報 |

用途: セッション一覧の取得。cwdの詳細はない。

### Session JSONL (セッション詳細)

場所: `~/.claude/projects/{project-id}/{session-id}.jsonl`

project-idはcwdのパスをハイフン区切りに変換: `/Users/thkt/.claude` → `-Users-thkt--claude`

フィールド(全エントリ共通):

| Field | Type | Description |
|-------|------|-------------|
| timestamp | string (ISO 8601) | `2026-03-17T04:14:10.495Z` |
| sessionId | string (UUID) | セッションID |
| cwd | string | 作業ディレクトリ(フルパス) |
| type | string | エントリ種別 |
| uuid | string (UUID) | エントリID |
| version | string | Claude Code version |
| gitBranch | string | 現在のgitブランチ |

typeの種別:

| type | Description | tally での扱い |
|------|-------------|---------------|
| progress | Hook実行等のシステムイベント | ✅ timestampとcwdを使う |
| user | ユーザーメッセージ | ✅ アクティビティとして記録 |
| assistant | AI応答 | ✅ アクティビティとして記録 |
| file-history-snapshot | ファイル変更のスナップショット | ⏭️ スキップ可 |

tally Collectorでの使い方:
1. `~/.claude/projects/` 以下のディレクトリを列挙
2. 各 `*.jsonl` をパース
3. timestamp + cwdをEventとして抽出
4. cwdの変化を追跡(セッション内プロジェクト切り替え検知)

注意点:
- サブエージェントは `{session-id}/subagents/` 配下に別JSONLがある
- サブエージェントのcwdは親と同じ場合が多い→重複除去が必要
- timestampはISO 8601文字列(history.jsonlのepoch msとは異なる)

## git

```bash
git log --format="%H %aI %s" --all --after={since}
```

| Field | Source | Description |
|-------|--------|-------------|
| timestamp | %aI | Author date (ISO 8601) |
| cwd | repository root path | リポジトリのルートパス |
| metadata.hash | %H | Commit hash |
| metadata.message | %s | Commit message (Issue番号抽出用) |

projects.tomlのpaths内のディレクトリを走査して .gitを検出。

## Cursor [要調査]

推定場所: `~/.cursor/`
Phase 1以降で実機調査。

## Codex CLI [要調査]

推定場所: `~/.codex/`
Phase 1以降で実機調査。
