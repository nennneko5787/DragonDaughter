# DragonDaughter 仕様

このディレクトリを **仕様の唯一の正（Single Source of Truth）** とします。実装・テスト・README はここに書かれた要件に従います。

## 仕様一覧

| ファイル | 内容 |
|---|---|
| [01-product.md](01-product.md) | ビジョン、対象ユーザー、スコープ、用語 |
| [02-editor-core.md](02-editor-core.md) | ドキュメント、オブジェクトツリー、図形、テキスト、画像、変形、選択、グループ、パス演算、Undo |
| [03-io-export.md](03-io-export.md) | `.0vk`、自動保存、PNG / SVG、SVG インポート |
| [04-ui-ux.md](04-ui-ux.md) | レイアウト、ツール、メニュー、ダイアログ、ショートカット、アイコン |
| [05-nonfunctional.md](05-nonfunctional.md) | 性能、再現性、対応環境、日本語、仕様トレーサビリティ |
| [06-roadmap.md](06-roadmap.md) | 未実装・部分実装のロードマップ |
| [07-mobile.md](07-mobile.md) | Android / iOS の保存領域、ファイル入出力、フォント、モバイル UI |

## 要件の書き方

`specs/NN-*.md` に、次の形式で要件を追加します。

```md
### FR-AREA-001 要件名
- Status: implemented
- Acceptance: 検証可能な受入基準
- Implementation: `src/app.rs`
- Tests: `app::tests::example_test`
```

- **ID**: `FR-<AREA>-<3桁>` または `NFR-<AREA>-<3桁>`。原則として変更しない。レイヤー→オブジェクトのような領域名の変更時のみ、要件本文・実装・テスト参照を同時に移行する。
- **Status**: `implemented` / `manual` / `partial` / `planned`
  - `implemented`: 自動テストで検証済み。`Tests` が必須
  - `manual`: 実装済みだが、主に目視・操作で確認する項目
  - `partial`: 一部実装。受入基準の未達内容を明記
  - `planned`: 未実装
- **Acceptance**: 受入基準。動作・入力・出力を具体的に書く
- **Implementation**: 主な実装ファイル
- **Tests**: Rust のテスト名（`module::tests::name`）。複数可

## 検証

```bash
cargo test --test spec_health
make check
```

`spec_health` は次を検証します。

- 要件IDの重複がない
- Status と Tests の整合性（`implemented` には実在するテストが必要）
- `Implementation` に書かれたファイルが存在する
- すべての `#[test]` が少なくとも1つの要件から参照されている

仕様を変えるときは、**仕様 → 受入テスト → 実装** の順で更新してください。詳細な運用は [docs/spec-driven-development.md](../docs/spec-driven-development.md) を参照してください。

## 更新履歴

仕様の変更は Git の履歴で管理します。破壊的な仕様変更（ファイル形式、ショートカット、出力形式）は、影響範囲を `06-roadmap.md` または該当要件の Acceptance に明記してください。
