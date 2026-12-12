# 入出力・書き出し仕様

## プロジェクトファイル

### FR-PROJ-001 `.0vk` 形式
- Status: implemented
- Acceptance: プロジェクトは `.0vk` 拡張子で保存する。中身は UTF-8 JSON で、ドキュメント・オブジェクト・変形・パス・グループ・画像・エフェクト設定を含む。画像は PNG を base64 で埋め込み、単一ファイルで完結する。
- Implementation: `src/model.rs`, `src/project.rs`
- Tests: `project::tests::saves_and_loads_project`

### FR-PROJ-002 保存
- Status: implemented
- Acceptance: `Ctrl+S` またはファイルメニューで保存できる。パス未設定時は保存ダイアログを開き、拡張子がなければ `.0vk` を補う。保存成功で未保存マークを消す。
- Implementation: `src/app.rs`, `src/project.rs`, `src/filedialog.rs`
- Tests: `app::tests::save_dialog_writes_0vk_project`, `filedialog::tests::save_dialog_adds_project_extension`

### FR-PROJ-003 読み込み
- Status: implemented
- Acceptance: `.0vk` を読み込み、オブジェクト・変形・画像・グループを復元する。旧形式の `layers` キーと、グループ内の素の要素配列も読み込める。読み込み後は Undo 履歴をリセットし、アートボードにフィットする。
- Implementation: `src/app.rs`, `src/project.rs`, `src/model.rs`
- Tests: `project::tests::saves_and_loads_project`, `project::tests::loads_legacy_layer_format`, `project::tests::sample_project_loads`

### FR-PROJ-004 埋め込み画像
- Status: implemented
- Acceptance: 画像オブジェクトの PNG データを base64 で保存し、読み込み時に premultiplied RGBA を再構築する。
- Implementation: `src/model.rs`, `src/project.rs`
- Tests: `project::tests::saves_and_loads_embedded_image`

### FR-PROJ-005 自動保存
- Status: implemented
- Acceptance: 未保存の変更があり、前回保存から15秒以上経過したとき、カレントディレクトリの `.dragon-daughter-autosave.0vk` に保存する。自動保存は手動保存を置き換えない。
- Implementation: `src/app.rs`
- Tests: `app::tests::autosaves_dirty_document`

### FR-PROJ-006 自動保存からの復元
- Status: implemented
- Acceptance: 自動保存ファイルがあれば `ファイル > 自動保存から復元` で読み込める。復元後は未保存状態とし、プロジェクトパスは未設定にする。
- Implementation: `src/app.rs`
- Tests: `app::tests::autosave_restores_document`

## PNG / SVG 書き出し

### FR-EXPORT-001 PNG
- Status: implemented
- Acceptance: アートボードを PNG に書き出す。背景なしは透明。オブジェクトの色調補正・モノクロ・反転・ドロップシャドウを反映する。画面プレビューと同じ `render_document` を使う。
- Implementation: `src/render.rs`, `src/app.rs`, `src/effects.rs`
- Tests: `render::tests::renders_demo_png_and_svg`, `render::tests::color_effect_changes_rendered_pixels`, `render::tests::drop_shadow_renders_under_object`

### FR-EXPORT-002 SVG
- Status: implemented
- Acceptance: アートボードを SVG に書き出す。図形・パス・画像・グループを出力し、テキストはアウトライン、カラー絵文字は埋め込み PNG とする。色調補正・モノクロ・反転は変換後の色で、ドロップシャドウは背面の複製として出力する。
- Implementation: `src/svg.rs`, `src/app.rs`, `src/effects.rs`
- Tests: `render::tests::renders_demo_png_and_svg`, `render::tests::renders_and_exports_color_emoji`, `render::tests::drop_shadow_renders_under_object`

### FR-EXPORT-003 倍率と透明背景
- Status: implemented
- Acceptance: PNG は 1x / 2x / 4x で書き出せる。背景なしでは縁の alpha が 0 になる。
- Implementation: `src/app.rs`, `src/render.rs`
- Tests: `render::tests::export_scale_preserves_transparency`

### FR-EXPORT-004 画像の埋め込み
- Status: manual
- Acceptance: SVG 内の画像オブジェクトは `data:image/png;base64,...` として埋め込み、外部ファイル参照にしない。
- Implementation: `src/svg.rs`

## SVG インポート

### FR-SVG-001 単純図形のベクター取り込み
- Status: implemented
- Acceptance: テキスト・画像・クリップ・マスク・フィルタ・非単色塗りを含まない SVG は、図形を編集可能なパスオブジェクトとして取り込む。
- Implementation: `src/import.rs`
- Tests: `import::tests::imports_svg_shapes`, `import::tests::imported_svg_renders`

### FR-SVG-002 変換と viewBox
- Status: implemented
- Acceptance: SVG のグループ変換と viewBox を1回だけ適用し、アートボードの 80% 以内にフィットさせる。
- Implementation: `src/import.rs`
- Tests: `import::tests::applies_svg_transforms_once`, `import::tests::imported_svg_renders`

### FR-SVG-003 複雑なSVGのラスタライズ
- Status: implemented
- Acceptance: `<text>`、`<image>`、クリップパス、マスク、フィルタ、グラデーション、パターンを含む SVG は、resvg で高解像度に描画し、1つの画像オブジェクトとして取り込む（見た目を保持する）。
- Implementation: `src/import.rs`
- Tests: `import::tests::rasterizes_svg_with_gradients_clip_and_text`

### FR-SVG-004 インポートパスの編集
- Status: implemented
- Acceptance: インポートしたパスは移動・リサイズ・回転・塗り／線の変更ができ、PNG / SVG に同じ形状で出力される。
- Implementation: `src/model.rs`, `src/render.rs`, `src/svg.rs`, `src/app.rs`
- Tests: `render::tests::renders_imported_path`, `app::tests::path_hit_test_inside_and_outside`

### FR-SVG-005 未対応要素の可視化
- Status: partial
- Acceptance: 未対応要素を含む SVG も見た目は画像として保持される。ただし画像オブジェクトになるため、個別パスの編集はできない。
- Implementation: `src/import.rs`
- Tests: `import::tests::rasterizes_svg_with_gradients_clip_and_text`

### FR-SVG-006 SVG図形
- Status: implemented
- Acceptance: SVG ファイルを1つの図形オブジェクトとして配置できる。四角形などと同じく移動・拡大縮小・回転・変形ができ、元の SVG の色を保持する。PNG では表示サイズに応じてベクターからラスタライズし、SVG 書き出しでは元の SVG を埋め込む。
- Implementation: `src/model.rs`, `src/import.rs`, `src/render.rs`, `src/svg.rs`, `src/app.rs`
- Tests: `render::tests::renders_svg_shape`, `import::tests::imports_svg_as_shape`
