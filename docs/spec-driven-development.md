# 仕様駆動開発（Spec-Driven Development）

DragonDaughter は「仕様が唯一の正」というルールで開発します。コード・テスト・README は仕様に従い、仕様にない挙動は追加しません。

## 基本原則

1. **仕様が先**: 変更・新機能は `specs/` の要件を先に更新する
2. **IDで追跡**: すべての要件に `FR-*` / `NFR-*` のIDを付ける
3. **受入基準がテストになる**: Acceptance は検証可能な文章で書く
4. **実装とテストを紐付ける**: 要件に実装ファイルとテスト名を書く
5. **機械検証**: `cargo test --test spec_health` が仕様の整合性を検査する

## 開発フロー

```
変更要求
  ↓
specs/ に要件を追加・更新（Status: planned / partial）
  ↓
Acceptance を確定
  ↓
失敗するテストを追加（可能なら先に）
  ↓
実装
  ↓
Status: implemented へ更新、Tests を記入
  ↓
make check（fmt / clippy / spec_health / test）
  ↓
README・スクリーンショット・サンプルを必要に応じて更新
```

### 1. 要件を書く

`specs/NN-*.md` に追記します。雛形は [specs/TEMPLATE.md](../specs/TEMPLATE.md)。

```md
### FR-AREA-001 要件名
- Status: planned
- Acceptance: 入力 X に対して Y が Z になる
- Implementation: `src/app.rs`
- Tests: `app::tests::example_test`
```

- 既存要件の意味を変える場合は、IDを変えずに Acceptance を更新し、影響するテストを直す
- 破壊的変更（`.0vk` 形式、ショートカット、出力形式）はロードマップとREADMEに影響を書く

### 2. 受入テストを書く

- テスト名は `module::tests::name` 形式で `Tests` に書く
- 1つのテストが複数要件を支えてよい
- UI の目視確認しかできない項目は `Status: manual` とし、`Tests` を省略できる
- 未実装は `Status: planned`、一部実装は `Status: partial`

### 3. 実装する

- 仕様にないオプションや隠し機能を追加しない
- 既存の設計（`model` / `render` / `svg` / `import` / `project` / `app`）に合わせる
- アイコンは Material Symbols（`assets/`）を使い、手描きアイコンを増やさない

### 4. 検証する

```bash
cargo test --test spec_health -- --nocapture
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
# まとめて
make check
```

`spec_health` の検査内容:

- 要件IDの重複
- Status の値
- Acceptance の有無
- `implemented` に対する Tests の有無
- Tests に書かれたテストの実在
- Implementation に書かれたファイルの実在
- すべての `#[test]` がいずれかの要件から参照されていること

### 5. 仕上げ

- 要件の Status / Tests / Implementation を最新化
- `specs/06-roadmap.md` の partial/planned を更新
- 必要なら `README.md`、`docs/screenshot.png`、`samples/` を更新
- `Cargo.lock` と `assets/` の変更を確認

## Status の定義

| Status | 意味 | Tests |
|---|---|---|
| `implemented` | 受入基準を満たし、自動テストがある | 必須 |
| `manual` | 実装済み。主に目視・操作で確認 | 任意 |
| `partial` | 一部実装。未達内容を受入基準に明記 | 任意 |
| `planned` | 未実装 | 不要 |

## UI 変更のルール

- 主要導線（メニュー、ファイルダイアログ、ツール切り替え、複数選択、グループ化）は `egui_kittest` でテストする
- 見た目の微調整は `Status: manual` とし、スクリーンショットを更新する
- アイコンフォントのライセンス表記（`assets/LICENSE-MaterialSymbols.txt`）を維持する

## 定義完了（Definition of Done）

- [ ] 要件IDがある
- [ ] Acceptance が検証可能
- [ ] テストがある、または `manual` の理由が明確
- [ ] `spec_health` が通る
- [ ] `cargo test` が通る
- [ ] `cargo clippy --all-targets -- -D warnings` が通る
- [ ] `cargo fmt --check` が通る
- [ ] 必要なドキュメント・サンプルを更新した
