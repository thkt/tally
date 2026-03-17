# tally

AI時代のエンジニア工数自動記録CLI (Rust)。

## Docs

事業計画・技術設計・フェーズ計画は `docs/planning/` を参照。

## Commands

```bash
cargo build
cargo test
cargo run
```

## Conventions

- Rust 2024 edition
- Config: TOML (`~/.config/tally/`)
- Error handling: anyhow (application) / thiserror (library)
- CLI args: clap derive
