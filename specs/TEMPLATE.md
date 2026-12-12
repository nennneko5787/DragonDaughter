# 要件テンプレート

新しい要件を追加するときは、この形式をコピーしてください。

```md
### FR-AREA-000 要件名
- Status: planned
- Acceptance: 何を入力すると、何がどうなるか。測れる条件で書く
- Implementation: `src/app.rs`
- Tests: `module::tests::test_name`
```

- `Status: implemented` にする前に、`Tests` に実在するテスト名を書いてください。
- `manual` の場合は `Tests` を省略できます。
- `planned` の場合は `Tests` を省略し、`06-roadmap.md` に理由と優先度を書いてください。
