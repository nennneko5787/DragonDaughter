# AGENTS

このリポジトリでは **仕様駆動開発** を採用しています。作業を始める前に必ず `specs/README.md` と関連する要件を読んでください。

## 必須ルール

1. **仕様が唯一の正**
   - 振る舞いを追加・変更する前に `specs/` の要件を更新する
   - 要件ID（`FR-*` / `NFR-*`）なしで実装を追加しない
2. **テストと紐付ける**
   - `Status: implemented` には実在するテスト名を `Tests` に書く
   - 新しい `#[test]` は必ずいずれかの要件から参照する
3. **検証**
   - `cargo test --test spec_health -- --nocapture`
   - `cargo test`
   - `cargo clippy --all-targets -- -D warnings`
   - `cargo fmt --check`
   - まとめて `make check`
4. **UI**
   - アイコンは `assets/` の Material Symbols を使う。手描きアイコンを増やさない
   - 主要な UI 導線は `egui_kittest` でテストする
5. **互換性**
   - `.0vk` の形式、ショートカット、出力形式を変える場合は仕様と README を同時に更新する
   - 画像は PNG を base64 で埋め込む現行方式を維持する
6. **ファイル操作はハーネスのツールを使う**
   - ファイルの読み取り・書き込み・検索・置換には `read` / `write` / `edit` / `grep` / `glob` を使う
   - Python、`cat`、`sed`、`perl`、シェルのリダイレクトなどでファイルを読み書きしない
   - shell はビルド・テスト・フォーマットなど、コマンド実行が必要な場合に限定する

## 実装の置き場所

| 領域 | ファイル |
|---|---|
| データモデル・幾何 | `src/model.rs` |
| テキスト | `src/text.rs` |
| ラスタライズ | `src/render.rs` |
| SVG 出力 | `src/svg.rs` |
| SVG / 画像入力 | `src/import.rs` |
| `.0vk` | `src/project.rs` |
| ファイルダイアログ | `src/filedialog.rs` |
| UI・操作・Undo | `src/app.rs` |
| 仕様 | `specs/` |
| UI テスト | `src/app.rs` の `#[cfg(test)]` / `tests/` |

## 完了条件

`docs/spec-driven-development.md` の Definition of Done を満たしてください。仕様と実装が食い違う場合は、実装ではなく仕様を先に直します。
