# 非機能仕様

### NFR-001 描画パフォーマンス
- Status: manual
- Acceptance: キャンバスのテクスチャはドキュメント・ズーム・DPI が変化したときだけ再生成する。ドラッグ中も操作が破綻しない程度のフレーム時間を維持する。
- Implementation: `src/app.rs`, `src/render.rs`

### NFR-002 出力の一致
- Status: manual
- Acceptance: 画面プレビュー、PNG 1x、SVG の形状・色・配置が一致する。回転・傾斜・画像・グループ・テキストアウトラインを含む。
- Implementation: `src/render.rs`, `src/svg.rs`

### NFR-003 対応プラットフォーム
- Status: manual
- Acceptance: Linux の X11 / Wayland、Windows、macOS で起動する。デスクトップは glow（OpenGL）、Android / iOS は wgpu を使う。日本語 UI には Noto Sans CJK 等のシステムフォントをフォールバックとして使う。
- Implementation: `src/lib.rs`, `src/app.rs`, `Cargo.toml`

### NFR-004 日本語表示
- Status: implemented
- Acceptance: 日本語の UI ラベルとキャンバステキストが表示でき、文字化けしない。フォントが見つからない場合でも起動は継続する。
- Implementation: `src/app.rs`, `src/text.rs`
- Tests: `render::tests::renders_japanese_text`

### NFR-005 仕様トレーサビリティ
- Status: implemented
- Acceptance: すべての要件IDが一意で、`implemented` には実在するテストがあり、すべての `#[test]` が要件から参照されている。`cargo test --test spec_health` で検証できる。
- Implementation: `specs/`, `tests/spec_health.rs`
- Tests: `specs_are_consistent_and_traceable`

### NFR-006 保存の堅牢性
- Status: manual
- Acceptance: `.0vk` は一時ファイルへ書いてから rename する。保存中に失敗しても既存ファイルを壊さない。
- Implementation: `src/project.rs`

### NFR-007 テスト容易性
- Status: manual
- Acceptance: コアロジックは UI から分離され、`cargo test` でヘッドレス検証できる。UI の重要導線は egui_kittest で検証する。
- Implementation: `src/model.rs`, `src/render.rs`, `src/import.rs`, `src/project.rs`, `src/app.rs`

### NFR-008 クロスプラットフォームビルド
- Status: manual
- Acceptance: GitHub Actions の `Build` ワークフローが master への push・`v*` タグ・手動実行で、Linux (x86_64) の tar.gz、Windows (x86_64) の zip、macOS (universal) の .app zip、Android の APK、iOS の `Payload/DragonDaughter.app` を zip した .ipa を生成する。表示名は DragonDaughter、Android のパッケージ名と iOS の bundle identifier は net.nennneko5787.dragondaughter。アイコンは設定しない。master への push ではビルドごとに `preview-<run>-<attempt>` タグのプレリリースを新規作成して成果物を添付し、既存のプレリリースは上書きしない。`v*` タグでは通常の GitHub Release に成果物を添付する。
- Implementation: `.github/workflows/build.yml`, `Cargo.toml`, `src/lib.rs`, `mobile/ios/project.yml`, `packaging/macos/Info.plist`, `android/app/build.gradle.kts`, `android/app/src/main/AndroidManifest.xml`
