# tally

AI時代のエンジニア工数を、コードを書くだけで正確に記録するCLI。

## Why

受託フリーランスは毎月「工数記録→集計→請求」に2-4時間費やしている。
既存ツール(Toggl, WakaTime)はAI対話時間を捕捉できない。

実データ検証(2026-03-10〜16):

| ソース | 計測結果 | 捕捉率 |
|--------|---------|--------|
| git commit のみ | 15.0h | 36% |
| git + AIツールログ | 41.6h | 体感一致 |

git単体では実作業の1/3。AI対話が作業時間の約60%を占める。

## Product

| 項目 | 内容 |
|------|------|
| Positioning | 「コードを書くだけで、工数記録と請求準備が終わってる」 |
| Target | 受託フリーランス(グローバル800万人+、日本20-30万人) |
| Differentiator | git + AIツールログ統合。既存ツールにないAI時代の工数捕捉 |
| 空白ポジション | git activity→AIログ統合→会計ツール連携は競合ゼロ |

## Revenue

| Tier | Price | Content |
|------|-------|---------|
| Free (MIT) | $0 | 全Collector + CSV/JSON/terminal report |
| Pro | $12/mo | Output Adapter(freee, Stripe, PDF) + `tally invoice` |
| Team | $8/user/mo | Webダッシュボード + API (需要確認後) |

「見る」は無料、「出す」は有料。Pro実装はWaitlist 100人超えてから。

## Go-to-Market

悲鳴SEO戦略。SNSバズではなく痛みの検索を複利で拾う。
Phase 1のOSS公開と同時に痛み記事3本(英語2 + 日本語1)。

## Architecture

```
Collectors (plugin)  →  Unified Event  →  Core Engine  →  Output Adapters
git log                  timestamp         cwd→project     CSV / JSON
Claude Code              cwd               session分割     terminal
Cursor                   source            cwd按分         freee [Pro]
Codex / Copilot          event_type        Issue紐付け     Stripe [Pro]
Generic                  metadata          集計・丸め      PDF [Pro]
```

## Tech Stack

| Layer | Choice | Reason |
|-------|--------|--------|
| CLI | Rust | 高速、シングルバイナリ、brew/cargo配布 |
| git parse | gix | Rustネイティブ |
| Config | TOML | ~/.config/tally/{config,projects}.toml |
| Terminal | comfy-table or tabled | テーブル表示 |
| TUI | ratatui | tally assign の対話UI |
| License | Ed25519署名 | オフラインキー検証 |

## Key Design Decisions

- Collector traitでツール非依存。detect()で自動検出、設定不要
- cwd(作業ディレクトリ)でプロジェクト属性を分ける(最長一致)
- セッション内のcwd変更を検知→プロジェクト別に按分
- セッション分割: 30分ギャップ、15分単位丸め
- AI Collectorも無料で開放(全員にコアの価値を体験させる)
- CS窓口なし。Stripe Customer Portalで全自動

## Current Phase

Phase 0: Dogfood (自分用CLIプロトタイプ)

Done条件: 自分の先月の工数が正確に出る。体感と一致する。

## Phase Plan

| Phase | Goal | Done条件 |
|-------|------|---------|
| 0 Dogfood | 自分の痛みを消す | 工数が体感一致 |
| 1 OSS Release | 「すごい」を全員に体験 | star 100+, waitlist開始 |
| 2 Validate | Proに金払うか検証 | waitlist 100+ |
| 3 Pro Launch | 初めての$1 | 有料10人, MRR $120+ |
| 4 Growth | PMF + スケール | 継続 |

Go/Pivot/Kill基準: `docs/planning/PHASES.md`

## Docs

- `docs/planning/BUSINESS_PLAN.md` — 事業計画(競合・収益・マーケ)
- `docs/planning/TECHNICAL_DESIGN.md` — 技術設計(データモデル・CLI・Collector仕様)
- `docs/planning/PHASES.md` — フェーズ計画 + 判断基準

## Commands

```bash
cargo build
cargo test
cargo run -- report              # (実装後)
```
