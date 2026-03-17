# tally — Phase Plan

## Phase 0: Dogfood (1-2 weeks)

Goal: 自分の痛みを消す。プロダクト以前の検証。

| 成果物        | 内容                                         |
| ------------- | -------------------------------------------- |
| CLI prototype | git log + Claude Code logs → terminal report |
| projects.toml | 自分のリポジトリをプロジェクト別に設定       |
| CSV export    | 月次レポートをCSVで出力                      |

Done条件: 自分の先月の工数が正確に出る。体感と一致する。

## Phase 1: OSS Release (2-4 weeks)

Goal:「これすごいやん」を全員に体験させる。

| 成果物         | 内容                                   |
| -------------- | -------------------------------------- |
| `tally` v0.1.0 | git + Claude Code collector            |
| GitHub repo    | MIT license, English README            |
| `brew install` | Homebrew tap                           |
| 痛み記事 3本   | 英語2本(dev.to) + 日本語1本(Zenn)      |
| Waitlist       | README内 + 記事内にPro版waitlistリンク |

Done条件: GitHub star 100+, waitlist登録開始。

## Phase 2: Validate Demand (2-4 weeks)

Goal:「Proに金払うか」の検証。

| 成果物             | 内容                                  |
| ------------------ | ------------------------------------- |
| 追加Collector      | Cursor, Codex CLI (需要あるものから)  |
| `tally assign`     | 未分類セッションの対話的振り分け(TUI) |
| 痛み記事 追加      | 実データ入りの説得力ある記事          |
| ユーザーヒアリング | waitlist登録者にDM                    |

Done条件: waitlist 100人突破。「freee連携あったら金払う」の声が複数。

## Phase 3: Pro Launch (4-6 weeks)

Goal: 初めての$1を稼ぐ。

| 成果物             | 内容                                      |
| ------------------ | ----------------------------------------- |
| Stripe integration | Subscription + ライセンスキー発行         |
| Output Adapter #1  | CSV(無料), freee or Stripe Invoicing(Pro) |
| `tally invoice`    | 請求書PDF生成                             |
| LP                 | ランディングページ(pricing, demo)         |

Done条件: 有料ユーザー10人。MRR $120+。

## Phase 4: Growth (ongoing)

Goal: PMF確認 + スケール。

| 成果物               | 内容                            |
| -------------------- | ------------------------------- |
| 追加Output Adapter   | QuickBooks, Xero, Money Forward |
| Google Sheets export | 無料ユーザーにも価値            |
| Team plan            | Webダッシュボード(需要確認後)   |
| SEO継続              | 月1本ペースで痛み記事           |

## 判断基準

| チェックポイント | Go                 | Pivot                           | Kill                     |
| ---------------- | ------------------ | ------------------------------- | ------------------------ |
| Phase 1後        | star 100+, DL 500+ | 記事が刺さらない→切り口変更     | 反応ゼロ                 |
| Phase 2後        | waitlist 100+      | waitlist伸びない→ターゲット変更 | 「無料で十分」の声ばかり |
| Phase 3後        | 有料10人+          | 転換率1%以下→価格/機能見直し    | 3ヶ月有料ゼロ            |
